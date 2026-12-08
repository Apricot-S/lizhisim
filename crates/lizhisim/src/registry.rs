// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};

use lizhisim_core::player_count::PlayerCount;

use super::Agent;

/// Identifies one agent in the registry that issued the handle.
pub struct AgentHandle<P: PlayerCount> {
    registry_id: usize,
    index: usize,
    players: PhantomData<fn() -> P>,
}

impl<P: PlayerCount> Copy for AgentHandle<P> {}

impl<P: PlayerCount> Clone for AgentHandle<P> {
    fn clone(&self) -> Self {
        *self
    }
}

/// Borrows the agent instances used by one execution.
pub struct AgentRegistry<'a, P: PlayerCount> {
    id: usize,
    agents: Vec<&'a mut dyn Agent<P>>,
}

impl<'a, P: PlayerCount> AgentRegistry<'a, P> {
    pub fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT_ID
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("agent registry IDs exhausted");
        Self {
            id,
            agents: Vec::new(),
        }
    }

    pub fn register(&mut self, agent: &'a mut dyn Agent<P>) -> AgentHandle<P> {
        let index = self.agents.len();
        self.agents.push(agent);
        AgentHandle {
            registry_id: self.id,
            index,
            players: PhantomData,
        }
    }

    pub(crate) fn contains(&self, handle: AgentHandle<P>) -> bool {
        handle.registry_id == self.id
    }

    /// Returns None for a handle issued by a different registry.
    pub fn get_mut(&mut self, handle: AgentHandle<P>) -> Option<&mut (dyn Agent<P> + 'a)> {
        if !self.contains(handle) {
            return None;
        }
        self.agents.get_mut(handle.index).map(|agent| &mut **agent)
    }
}

impl<P: PlayerCount> Default for AgentRegistry<'_, P> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use lizhisim_core::player_count::FourPlayer;

    use super::*;
    use crate::{AgentFuture, DecisionBatch, DecisionReplies};

    #[derive(Default)]
    struct Counter(usize);

    impl Agent<FourPlayer> for Counter {
        fn decide(
            &mut self,
            _: DecisionBatch<FourPlayer>,
        ) -> AgentFuture<DecisionReplies<FourPlayer>> {
            self.0 += 1;
            Box::pin(std::future::ready(Ok(Vec::new())))
        }
    }

    #[test]
    fn handles_route_to_the_registered_instance_only() {
        let mut learner = Counter::default();
        let mut baseline = Counter::default();
        let mut other = Counter::default();
        let mut registry = AgentRegistry::new();
        let a = registry.register(&mut learner);
        let b = registry.register(&mut baseline);
        let mut separate = AgentRegistry::new();
        let foreign = separate.register(&mut other);

        assert!(registry.get_mut(foreign).is_none());
        for slot in [a, b, a, a] {
            drop(registry.get_mut(slot).unwrap().decide(Vec::new()));
        }
        assert_eq!(learner.0, 3);
        assert_eq!(baseline.0, 1);
    }
}
