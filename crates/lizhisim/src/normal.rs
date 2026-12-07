// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use std::hash::{BuildHasher, RandomState};
use std::marker::PhantomData;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread;
use std::time::Duration;

use crate::{
    Action, AgentContext, AgentRegistry, Agents4, Dapai, DecisionRequest, FourPlayer, Observation,
    RecordSink, RunError, Settings, StopHandle, TileKind,
};

struct RunWake(thread::Thread);

impl Wake for RunWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

/// Starts one normal four-player game and advances to the second turn.
/// The record and success payloads are temporarily unit types.
pub fn run_normal_4p(
    _settings: Settings,
    registry: &mut AgentRegistry<'_, FourPlayer>,
    agents: Agents4,
    _sink: &mut dyn RecordSink<()>,
    stop: StopHandle,
) -> Result<(), RunError> {
    let slots = match agents {
        Agents4::Independent(slots) => slots,
        Agents4::OneVsThree { one, three } => [one, three, three, three],
        Agents4::TwoVsTwo { first, second } => [first, first, second, second],
    };
    if slots.iter().any(|slot| !registry.contains(*slot)) {
        return Err(RunError::ForeignAgentHandle);
    }

    let random = RandomState::new();
    let mut order = [0, 1, 2, 3];
    order.sort_by_key(|slot| random.hash_one(slot));
    let mut wall = opening_wall();
    let mut hands = opening_hands(&mut wall);
    let mut pending = Vec::with_capacity(4);
    for (seat, index) in order.into_iter().enumerate() {
        if stop.is_requested() {
            return Err(RunError::UserStop);
        }
        let handle = slots[index];
        pending.push((
            seat,
            handle,
            registry
                .get_mut(handle)
                .ok_or(RunError::ForeignAgentHandle)?
                .start_game(opening_context(seat)),
            false,
        ));
    }

    let waker = Waker::from(Arc::new(RunWake(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut decision = None;
    let mut first_discard = None;
    let mut second_turn = false;
    let actions = opening_discards(&hands[0]);
    loop {
        if stop.is_requested() {
            return Err(RunError::UserStop);
        }
        let mut i = 0;
        while i < pending.len() {
            let (seat, handle, notification, round_started) = &mut pending[i];
            match notification.as_mut().poll(&mut cx) {
                Poll::Pending => i += 1,
                Poll::Ready(result) => {
                    result.map_err(RunError::StartNotification)?;
                    if !*round_started {
                        let obs = opening_observation(&hands[*seat]);
                        *notification = registry
                            .get_mut(*handle)
                            .ok_or(RunError::ForeignAgentHandle)?
                            .start_round(opening_context(*seat), obs);
                        *round_started = true;
                        continue;
                    }
                    if *seat == 0 {
                        let request = DecisionRequest {
                            context: opening_context(*seat),
                            observation: opening_observation(&hands[*seat]),
                            request_id: 0,
                            legal_actions: actions.clone(),
                        };
                        decision = Some(
                            registry
                                .get_mut(*handle)
                                .ok_or(RunError::ForeignAgentHandle)?
                                .decide(vec![request]),
                        );
                    }
                    drop(pending.swap_remove(i));
                }
            }
        }
        if let Some(answer) = &mut decision
            && let Poll::Ready(result) = answer.as_mut().poll(&mut cx)
        {
            let replies = result.map_err(RunError::Decision)?;
            if second_turn {
                return Err(RunError::NotImplemented);
            }
            let [reply] = replies.as_slice() else {
                return Err(RunError::InvalidDecision);
            };
            if reply.request_id != 0 || !actions.contains(&reply.action) {
                return Err(RunError::InvalidDecision);
            }
            let Action::Dapai(Dapai::Shouqie(tile)) = reply.action else {
                return Err(RunError::InvalidDecision);
            };
            let index = hands[0]
                .iter()
                .position(|&held| held == tile)
                .expect("a legal discard must be in the dealer's hand");
            hands[0].remove(index);
            first_discard = Some(tile);
            decision = None;
        }
        if !second_turn
            && let Some(discard) = first_discard
            && !pending.iter().any(|(seat, ..)| *seat == 1)
        {
            // Continue without calls until discard reactions are implemented.
            let drawn = wall.next().expect("the wall has tiles after the deal");
            let mut legal_actions = opening_discards(&hands[1]);
            legal_actions.push(Action::Dapai(Dapai::Moqie(drawn)));
            hands[1].push(drawn);
            let mut observation = opening_observation(&hands[1]);
            observation.rivers[0].push(discard);
            let request = DecisionRequest {
                context: opening_context(1),
                observation,
                request_id: 1,
                legal_actions,
            };
            decision = Some(
                registry
                    .get_mut(slots[order[1]])
                    .ok_or(RunError::ForeignAgentHandle)?
                    .decide(vec![request]),
            );
            second_turn = true;
            continue;
        }
        thread::park_timeout(Duration::from_millis(50));
    }
}

fn opening_context(seat: usize) -> AgentContext<FourPlayer> {
    AgentContext {
        game_id: 0,
        seat: crate::Seat::from_index(seat as u8).expect("opening seat must be in range"),
    }
}

fn opening_observation(hand: &[TileKind]) -> Observation<FourPlayer> {
    Observation {
        hand: hand.to_vec(),
        rivers: Default::default(),
        players: PhantomData,
    }
}

fn opening_wall() -> impl Iterator<Item = TileKind> {
    // Use the same provisional shuffle strategy as for seat assignment.
    let random = RandomState::new();
    let mut wall: Vec<_> = (0..136).collect();
    wall.sort_by_cached_key(|tile| random.hash_one(tile));
    wall.into_iter().map(|tile| TileKind::ALL[tile / 4])
}

fn opening_hands(wall: impl Iterator<Item = TileKind>) -> [Vec<TileKind>; 4] {
    let mut hands: [Vec<_>; 4] = std::array::from_fn(|_| Vec::with_capacity(14));
    for (i, tile) in wall.take(53).enumerate() {
        let seat = if i < 48 { (i / 4) % 4 } else { i % 4 };
        hands[seat].push(tile);
    }
    hands
}

fn opening_discards(hand: &[TileKind]) -> Vec<Action> {
    let mut actions = Vec::new();
    for &tile in hand {
        let discard = Action::Dapai(Dapai::Shouqie(tile));
        if !actions.contains(&discard) {
            actions.push(discard);
        }
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_discards_collapse_repeated_tiles() {
        use TileKind::{M1, P2};
        assert_eq!(
            opening_discards(&[M1, M1, P2]),
            vec![
                Action::Dapai(Dapai::Shouqie(M1)),
                Action::Dapai(Dapai::Shouqie(P2))
            ]
        );
        assert_eq!(
            opening_hands(opening_wall()).each_ref().map(Vec::len),
            [14, 13, 13, 13]
        );
    }
}
