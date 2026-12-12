// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

mod normal;
mod registry;

use std::error::Error;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub use lizhisim_core::*;
pub use lizhisim_core::{
    action::{Action, Chi, Dapai, FuluError, Peng},
    bingpai::{Bingpai, BingpaiError},
    bipai::{Bipai, BipaiError, SequentialBipai},
    fulu::Fulu,
    he::Sipai,
    player_count::{FourPlayer, PlayerCount, ThreePlayer},
    seat::Seat,
    tile::{TileCounts, TileKind, TileSuit},
    tile_inventory::{TileInventory, TileInventoryError},
};
pub use lizhisim_engine::{
    event,
    player::{self, Player, PlayerError},
    round,
    round::RoundError,
};
pub use lizhisim_rules as rules;

pub use crate::normal::{run_normal_4p, run_round_4p};
pub use crate::registry::{AgentHandle, AgentRegistry};

/// Completion of an accepted operation, independent of the borrow of the agent.
pub type AgentFuture<T> =
    Pin<Box<dyn Future<Output = Result<T, Box<dyn Error + Send + Sync>>> + Send + 'static>>;

/// The game and observing seat for a single delivery.
pub struct AgentContext<P: PlayerCount> {
    pub game_id: u64,
    seat: Seat<P>,
}

impl<P: PlayerCount> AgentContext<P> {
    pub fn seat_index(&self) -> u8 {
        self.seat.index()
    }

    pub fn seat(&self) -> Seat<P> {
        self.seat
    }
}

/// A snapshot of the information visible to one seat at delivery.
pub struct Observation<P: PlayerCount> {
    remaining: usize,
    baopai_indicators: Vec<TileKind>,
    hand: Vec<TileKind>,
    rivers: [Vec<TileKind>; 4],
    players: PhantomData<fn() -> P>,
}

impl<P: PlayerCount> Observation<P> {
    /// The number of tiles remaining in the live wall at this observation.
    pub fn remaining(&self) -> usize {
        self.remaining
    }

    /// Publicly revealed baopai indicators in reveal order.
    pub fn baopai_indicators(&self) -> &[TileKind] {
        &self.baopai_indicators
    }

    pub fn river(&self, seat: Seat<P>) -> &[TileKind] {
        &self.rivers[usize::from(seat.index())]
    }

    /// Private tiles held by the observing seat.
    pub fn hand(&self) -> &[TileKind] {
        &self.hand
    }
}

/// A choice requested from one observing seat.
pub struct DecisionRequest<P: PlayerCount> {
    pub context: AgentContext<P>,
    observation: Observation<P>,
    request_id: u64,
    legal_actions: Vec<Action<P>>,
}

impl<P: PlayerCount> DecisionRequest<P> {
    pub fn observation(&self) -> &Observation<P> {
        &self.observation
    }

    pub fn legal_actions(&self) -> &[Action<P>] {
        &self.legal_actions
    }

    pub fn reply(&self, action: Action<P>) -> DecisionReply<P> {
        DecisionReply {
            request_id: self.request_id,
            action,
            players: PhantomData,
        }
    }
}

pub struct DecisionReply<P: PlayerCount> {
    pub request_id: u64,
    pub action: Action<P>,
    players: PhantomData<fn() -> P>,
}

pub type DecisionBatch<P> = Vec<DecisionRequest<P>>;
pub type DecisionReplies<P> = Vec<DecisionReply<P>>;

/// Receives notifications per seat and decisions in batches, including singleton batches.
pub trait Agent<P: PlayerCount>: Send {
    fn decide(&mut self, batch: DecisionBatch<P>) -> AgentFuture<DecisionReplies<P>>;

    fn start_game(&mut self, _context: AgentContext<P>) -> AgentFuture<()> {
        Box::pin(std::future::ready(Ok(())))
    }

    fn start_round(&mut self, _context: AgentContext<P>, _obs: Observation<P>) -> AgentFuture<()> {
        Box::pin(std::future::ready(Ok(())))
    }

    fn end_round(&mut self, _context: AgentContext<P>, _obs: Observation<P>) -> AgentFuture<()> {
        Box::pin(std::future::ready(Ok(())))
    }

    fn end_game(&mut self, _context: AgentContext<P>, _obs: Observation<P>) -> AgentFuture<()> {
        Box::pin(std::future::ready(Ok(())))
    }

    fn abort_game(&mut self, _context: AgentContext<P>) -> AgentFuture<()> {
        Box::pin(std::future::ready(Ok(())))
    }
}

/// Logical participants or groups, before their assignment to seats.
pub enum Agents4 {
    Independent([AgentHandle<FourPlayer>; 4]),
    OneVsThree {
        one: AgentHandle<FourPlayer>,
        three: AgentHandle<FourPlayer>,
    },
    TwoVsTwo {
        first: AgentHandle<FourPlayer>,
        second: AgentHandle<FourPlayer>,
    },
}

/// Settings for a normal run.
#[derive(Default)]
pub struct Settings {}

impl Settings {
    pub fn new() -> Self {
        Self {}
    }
}

/// Receives one game record and reports completion of its processing.
pub trait RecordSink<R>: Send {
    fn write(&mut self, record: R) -> AgentFuture<()>;
}

/// A one-way stop request shared by the caller and the run.
#[derive(Clone, Default)]
pub struct StopHandle {
    requested: Arc<AtomicBool>,
}

impl StopHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request(&self) {
        self.requested.store(true, Ordering::Relaxed);
    }

    pub fn is_requested(&self) -> bool {
        self.requested.load(Ordering::Relaxed)
    }
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RunError {
    #[error("the run was stopped by the user")]
    UserStop,
    #[error("the agent handle belongs to another registry")]
    ForeignAgentHandle,
    #[error("the agent decision failed")]
    Decision(#[source] Box<dyn Error + Send + Sync>),
    #[error("the agent returned an invalid decision")]
    InvalidDecision,
    #[error("the start notification failed")]
    StartNotification(#[source] Box<dyn Error + Send + Sync>),
    #[error("the end notification failed")]
    EndNotification(#[source] Box<dyn Error + Send + Sync>),
    #[error("the tile inventory is invalid")]
    TileInventory(#[from] TileInventoryError),
    #[error("the wall operation failed")]
    Bipai(#[from] BipaiError),
    #[error("the round operation failed")]
    Round(#[from] RoundError),
    #[error("the operation is not implemented")]
    NotImplemented,
}

impl RunError {
    pub fn is_user_stop(&self) -> bool {
        matches!(self, Self::UserStop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_request_is_shared_only_with_clones() {
        let stop = StopHandle::new();
        let runner = stop.clone();
        let separate = StopHandle::new();
        assert!(!runner.is_requested());
        std::thread::spawn(move || stop.request()).join().unwrap();
        assert!(runner.is_requested());
        assert!(!separate.is_requested());
    }
}
