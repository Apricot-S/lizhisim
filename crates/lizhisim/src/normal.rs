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
    Action, AgentContext, AgentRegistry, Agents4, Bingpai, Bipai, BipaiError, Dapai,
    DecisionRequest, FourPlayer, Observation, Player, PlayerCount, PlayerError, RecordSink,
    RunError, Seat, SequentialBipai, Settings, StopHandle, TileInventory, TileKind,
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

/// Runs one normal four-player round through an exhaustive draw.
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
    let inventory = TileInventory::<FourPlayer>::new(counts)?;
    let tiles = opening_bipai(&inventory);
    let bipai = SequentialBipai::new(&tiles, &inventory)?;
    let mut round = RoundState::new(bipai)?;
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
    let mut request_id = 0;
    let ended = loop {
        let seat = round.phase.seat;
        let actions = round.legal_actions();
        let mut decision = None;
        let dapai = loop {
            if stop.is_requested() {
                return Err(RunError::UserStop);
            }
            let mut i = 0;
            while i < pending.len() {
                let (starting_seat, handle, notification, round_started) = &mut pending[i];
                match notification.as_mut().poll(&mut cx) {
                    Poll::Pending => i += 1,
                    Poll::Ready(result) => {
                        result.map_err(RunError::StartNotification)?;
                        if !*round_started {
                            let obs = opening_observation(&round.players[*starting_seat]);
                            *notification = registry
                                .get_mut(*handle)
                                .ok_or(RunError::ForeignAgentHandle)?
                                .start_round(opening_context(*starting_seat), obs);
                            *round_started = true;
                        } else {
                            drop(pending.swap_remove(i));
                        }
                    }
                }
            }

            if decision.is_none()
                && !pending
                    .iter()
                    .any(|(starting_seat, ..)| *starting_seat == seat)
            {
                let request = DecisionRequest {
                    context: opening_context(seat),
                    observation: round.observation(seat),
                    request_id,
                    legal_actions: actions.clone(),
                };
                decision = Some(
                    registry
                        .get_mut(slots[order[seat]])
                        .ok_or(RunError::ForeignAgentHandle)?
                        .decide(vec![request]),
                );
            }
            if let Some(answer) = &mut decision
                && let Poll::Ready(result) = answer.as_mut().poll(&mut cx)
            {
                let replies = result.map_err(RunError::Decision)?;
                let [reply] = replies.as_slice() else {
                    return Err(RunError::InvalidDecision);
                };
                if reply.request_id != request_id || !actions.contains(&reply.action) {
                    return Err(RunError::InvalidDecision);
                }
                let Action::Dapai(dapai) = reply.action;
                break dapai;
            }
            thread::park_timeout(Duration::from_millis(50));
        };

        match round.dapai(dapai)?.zimo()? {
            ZimoOutcome::Drew(next_turn) => round = next_turn,
            ZimoOutcome::Ended(ended) => break ended,
        }
        request_id += 1;
    };

    let mut notifications = Vec::with_capacity(4);
    for (seat, index) in order.into_iter().enumerate() {
        if stop.is_requested() {
            return Err(RunError::UserStop);
        }
        notifications.push(
            registry
                .get_mut(slots[index])
                .ok_or(RunError::ForeignAgentHandle)?
                .end_round(opening_context(seat), ended.observation(seat)),
        );
    }
    while !notifications.is_empty() {
        if stop.is_requested() {
            return Err(RunError::UserStop);
        }
        let mut i = 0;
        while i < notifications.len() {
            match notifications[i].as_mut().poll(&mut cx) {
                Poll::Pending => i += 1,
                Poll::Ready(result) => {
                    result.map_err(RunError::EndNotification)?;
                    drop(notifications.swap_remove(i));
                }
            }
        }
        if !notifications.is_empty() {
            thread::park_timeout(Duration::from_millis(50));
        }
    }
    Ok(())
}

struct AwaitDapai {
    seat: usize,
}

struct AwaitZimo {
    seat: usize,
}

struct Ended;

struct RoundState<'a, P: PlayerCount, B: Bipai<P>, Phase, const N: usize> {
    bipai: B,
    players: [Player<'a, P>; N],
    phase: Phase,
}

impl<'a, P: PlayerCount, B: Bipai<P>, Phase, const N: usize> RoundState<'a, P, B, Phase, N> {
    fn transition<Next>(self, phase: Next) -> RoundState<'a, P, B, Next, N> {
        RoundState {
            bipai: self.bipai,
            players: self.players,
            phase,
        }
    }
}

impl<B: Bipai<FourPlayer>, Phase> RoundState<'_, FourPlayer, B, Phase, 4> {
    fn observation(&self, seat: usize) -> Observation<FourPlayer> {
        let mut observation = opening_observation(&self.players[seat]);
        observation.rivers = std::array::from_fn(|index| {
            self.players[index]
                .he()
                .iter()
                .map(|sipai| sipai.kind)
                .collect()
        });
        observation
    }
}

impl<'a, P: PlayerCount, B: Bipai<P>, const N: usize> RoundState<'a, P, B, AwaitDapai, N> {
    fn new(mut bipai: B) -> Result<Self, RunError>
    where
        B: Bipai<P, DealtHands = [Bingpai<'a, P>; N]>,
    {
        if N != P::COUNT {
            return Err(RunError::WrongDealtHandCount {
                expected: P::COUNT,
                actual: N,
            });
        }

        let mut hands = bipai.qipai()?;
        let dealer_tile = bipai.zimo(opening_context::<P>(0).seat)?;
        hands[0].add(dealer_tile).map_err(PlayerError::from)?;
        Ok(Self {
            bipai,
            players: hands.map(Player::new),
            phase: AwaitDapai { seat: 0 },
        })
    }

    fn legal_actions(&self) -> Vec<Action> {
        let player = &self.players[self.phase.seat];
        let mut actions = opening_dapai(player.bingpai());
        if let Some(tile) = player.zimopai() {
            actions.push(Action::Dapai(Dapai::Moqie(tile)));
        }
        actions
    }

    fn dapai(mut self, dapai: Dapai) -> Result<RoundState<'a, P, B, AwaitZimo, N>, RunError> {
        let seat = self.phase.seat;
        self.players[seat].dapai(dapai)?;
        Ok(self.transition(AwaitZimo {
            seat: (seat + 1) % P::COUNT,
        }))
    }
}

enum ZimoOutcome<'a, P: PlayerCount, B: Bipai<P>, const N: usize> {
    Drew(RoundState<'a, P, B, AwaitDapai, N>),
    Ended(RoundState<'a, P, B, Ended, N>),
}

impl<'a, P: PlayerCount, B: Bipai<P>, const N: usize> RoundState<'a, P, B, AwaitZimo, N> {
    fn zimo(mut self) -> Result<ZimoOutcome<'a, P, B, N>, RunError> {
        let seat = self.phase.seat;
        match self.bipai.zimo(opening_context(seat).seat) {
            Ok(tile) => {
                self.players[seat].zimo(tile)?;
                Ok(ZimoOutcome::Drew(self.transition(AwaitDapai { seat })))
            }
            Err(BipaiError::LiveWallExhausted) => Ok(ZimoOutcome::Ended(self.transition(Ended))),
            Err(error) => Err(error.into()),
        }
    }
}

fn opening_context<P: PlayerCount>(seat: usize) -> AgentContext<P> {
    AgentContext {
        game_id: 0,
        seat: Seat::from_index(seat as u8).expect("opening seat must be in range"),
    }
}

fn opening_observation(player: &Player<'_, FourPlayer>) -> Observation<FourPlayer> {
    let zimopai = player.zimopai();
    Observation {
        hand: TileKind::ALL
            .into_iter()
            .flat_map(|kind| {
                let count =
                    usize::from(player.bingpai().count(kind)) + usize::from(zimopai == Some(kind));
                std::iter::repeat_n(kind, count)
            })
            .collect(),
        rivers: Default::default(),
        players: PhantomData,
    }
}

fn opening_bipai(inventory: &TileInventory<FourPlayer>) -> Vec<TileKind> {
    // Use the same provisional shuffle strategy as for seat assignment.
    let random = RandomState::new();
    let mut bipai: Vec<_> = TileKind::ALL
        .into_iter()
        .flat_map(|kind| std::iter::repeat_n(kind, usize::from(inventory.count(kind))))
        .enumerate()
        .collect();
    bipai.sort_by_cached_key(|(index, _)| random.hash_one(index));
    bipai.into_iter().map(|(_, kind)| kind).collect()
}

fn opening_dapai<P: PlayerCount>(hand: &Bingpai<'_, P>) -> Vec<Action> {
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
    fn opening_dapai_collapse_repeated_tiles() {
        use TileKind::{M1, P2};
        let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
        let inventory = TileInventory::<FourPlayer>::new(counts).unwrap();
        let mut hand = Bingpai::new(&inventory);
        for kind in [M1, M1, P2] {
            hand.add(kind).unwrap();
        }
        assert_eq!(
            opening_dapai(&hand),
            vec![
                Action::Dapai(Dapai::Shouqie(M1)),
                Action::Dapai(Dapai::Shouqie(P2))
            ]
        );
    }
}
