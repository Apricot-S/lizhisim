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
    Action, AgentContext, AgentRegistry, Agents4, Bingpai, Bipai, Dapai, DecisionRequest,
    FourPlayer, Observation, Player, RecordSink, RunError, Seat, SequentialBipai, Settings,
    StopHandle, TileInventory, TileKind,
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
    let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
    let inventory = TileInventory::<FourPlayer>::new(counts).expect("valid provisional inventory");
    let tiles = opening_wall(&inventory);
    let mut wall = SequentialBipai::new(&tiles, &inventory).expect("wall generated from inventory");
    let mut hands = wall.qipai().expect("new wall has not been dealt");
    let dealer_tile = wall
        .zimo(opening_context(0).seat)
        .expect("wall contains the dealer's first tile");
    hands[0]
        .add(dealer_tile)
        .expect("dealer tile comes from the same wall");
    let mut players = hands.map(Player::new);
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
    let actions = opening_discards(players[0].bingpai());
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
                        let obs = opening_observation(&players[*seat]);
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
                            observation: opening_observation(&players[*seat]),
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
            players[0]
                .dapai(Dapai::Shouqie(tile))
                .expect("a legal discard must be in the dealer's hand");
            first_discard = Some(tile);
            decision = None;
        }
        if !second_turn
            && let Some(discard) = first_discard
            && !pending.iter().any(|(seat, ..)| *seat == 1)
        {
            // Continue without calls until discard reactions are implemented.
            let drawn = wall
                .zimo(opening_context(1).seat)
                .expect("wall contains the second seat's first tile");
            players[1]
                .zimo(drawn)
                .expect("the second seat has not drawn yet");
            let mut legal_actions = opening_discards(players[1].bingpai());
            legal_actions.push(Action::Dapai(Dapai::Moqie(drawn)));
            let mut observation = opening_observation(&players[1]);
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
        seat: Seat::from_index(seat as u8).expect("opening seat must be in range"),
    }
}

fn opening_observation(player: &Player<'_, FourPlayer>) -> Observation<FourPlayer> {
    let drawn = player.zimopai();
    Observation {
        hand: TileKind::ALL
            .into_iter()
            .flat_map(|kind| {
                let count =
                    usize::from(player.bingpai().count(kind)) + usize::from(drawn == Some(kind));
                std::iter::repeat_n(kind, count)
            })
            .collect(),
        rivers: Default::default(),
        players: PhantomData,
    }
}

fn opening_wall(inventory: &TileInventory<FourPlayer>) -> Vec<TileKind> {
    // Use the same provisional shuffle strategy as for seat assignment.
    let random = RandomState::new();
    let mut wall: Vec<_> = TileKind::ALL
        .into_iter()
        .flat_map(|kind| std::iter::repeat_n(kind, usize::from(inventory.count(kind))))
        .enumerate()
        .collect();
    wall.sort_by_cached_key(|(index, _)| random.hash_one(index));
    wall.into_iter().map(|(_, kind)| kind).collect()
}

fn opening_discards(hand: &Bingpai<'_, FourPlayer>) -> Vec<Action> {
    TileKind::ALL
        .into_iter()
        .filter(|&kind| hand.count(kind) > 0)
        .map(|kind| Action::Dapai(Dapai::Shouqie(kind)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_discards_collapse_repeated_tiles() {
        use TileKind::{M1, P2};
        let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
        let inventory = TileInventory::<FourPlayer>::new(counts).unwrap();
        let mut hand = Bingpai::new(&inventory);
        for kind in [M1, M1, P2] {
            hand.add(kind).unwrap();
        }
        assert_eq!(
            opening_discards(&hand),
            vec![
                Action::Dapai(Dapai::Shouqie(M1)),
                Action::Dapai(Dapai::Shouqie(P2))
            ]
        );
    }
}
