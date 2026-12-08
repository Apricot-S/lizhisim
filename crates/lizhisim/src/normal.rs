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
    RoundError, RunError, Seat, SequentialBipai, Settings, StopHandle, TileInventory, TileKind,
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
    let zhuangjia = Seat::from_index(0).expect("the initial zhuangjia has a valid seat");
    let mut round = RoundState::new(bipai, zhuangjia)?;
    let mut pending = Vec::with_capacity(4);
    for (position, index) in order.into_iter().enumerate() {
        let seat = Seat::from_index(position as u8).expect("the seat must be in range");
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
        let actions: Vec<_> = round.legal_actions().collect();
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
                            let obs = opening_observation(
                                &round.players()[usize::from(starting_seat.index())],
                            );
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
                    observation: round_observation(round.players(), seat),
                    request_id,
                    legal_actions: actions.clone(),
                };
                decision = Some(
                    registry
                        .get_mut(slots[order[usize::from(seat.index())]])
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
                let Action::Dapai(dapai) = reply.action else {
                    return Err(RunError::InvalidDecision);
                };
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
    for (position, index) in order.into_iter().enumerate() {
        let seat = Seat::from_index(position as u8).expect("the seat must be in range");
        if stop.is_requested() {
            return Err(RunError::UserStop);
        }
        notifications.push(
            registry
                .get_mut(slots[index])
                .ok_or(RunError::ForeignAgentHandle)?
                .end_round(
                    opening_context(seat),
                    round_observation(ended.players(), seat),
                ),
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

struct AwaitDapai<P: PlayerCount> {
    seat: Seat<P>,
}

struct AwaitZimo<P: PlayerCount> {
    seat: Seat<P>,
}

struct Ended;

struct RoundState<'a, P: PlayerCount, B: Bipai<'a, P>, Phase> {
    bipai: B,
    players: P::Array<Player<'a, P>>,
    phase: Phase,
}

impl<'a, P: PlayerCount, B: Bipai<'a, P>, Phase> RoundState<'a, P, B, Phase> {
    fn players(&self) -> &P::Array<Player<'a, P>> {
        &self.players
    }

    fn transition<Next>(self, phase: Next) -> RoundState<'a, P, B, Next> {
        RoundState {
            bipai: self.bipai,
            players: self.players,
            phase,
        }
    }
}

impl<'a, P: PlayerCount, B: Bipai<'a, P>> RoundState<'a, P, B, AwaitDapai<P>> {
    fn new(mut bipai: B, zhuangjia: Seat<P>) -> Result<Self, RoundError> {
        let zhuangjia_index = usize::from(zhuangjia.index());
        let mut hands = bipai.qipai()?;
        // The deal starts at the dealer, while players are indexed by fixed seat.
        hands.as_mut().rotate_right(zhuangjia_index);
        let zimopai = bipai.zimo(zhuangjia)?;
        hands.as_mut()[zhuangjia_index]
            .add(zimopai)
            .map_err(PlayerError::from)?;
        Ok(Self {
            bipai,
            players: P::map_array(hands, Player::new),
            phase: AwaitDapai { seat: zhuangjia },
        })
    }

    fn legal_actions(&self) -> impl Iterator<Item = Action> {
        let player = &self.players.as_ref()[usize::from(self.phase.seat.index())];
        let moqie = player
            .zimopai()
            .map(|tile| Action::Dapai(Dapai::Moqie(tile)));
        opening_dapai(player.bingpai()).chain(moqie)
    }

    fn dapai(mut self, dapai: Dapai) -> Result<RoundState<'a, P, B, AwaitZimo<P>>, RoundError> {
        let index = usize::from(self.phase.seat.index());
        self.players.as_mut()[index].dapai(dapai)?;
        let next = (index + 1) % P::COUNT;
        let seat = Seat::from_index(next as u8).expect("the next seat must be in range");
        Ok(self.transition(AwaitZimo { seat }))
    }
}

enum ZimoOutcome<'a, P: PlayerCount, B: Bipai<'a, P>> {
    Drew(RoundState<'a, P, B, AwaitDapai<P>>),
    Ended(RoundState<'a, P, B, Ended>),
}

impl<'a, P: PlayerCount, B: Bipai<'a, P>> RoundState<'a, P, B, AwaitZimo<P>> {
    fn zimo(mut self) -> Result<ZimoOutcome<'a, P, B>, RoundError> {
        let seat = self.phase.seat;
        match self.bipai.zimo(seat) {
            Ok(tile) => {
                self.players.as_mut()[usize::from(seat.index())].zimo(tile)?;
                Ok(ZimoOutcome::Drew(self.transition(AwaitDapai { seat })))
            }
            Err(BipaiError::LiveWallExhausted) => Ok(ZimoOutcome::Ended(self.transition(Ended))),
            Err(error) => Err(error.into()),
        }
    }
}

fn opening_context<P: PlayerCount>(seat: Seat<P>) -> AgentContext<P> {
    AgentContext { game_id: 0, seat }
}

fn round_observation(
    players: &[Player<'_, FourPlayer>; 4],
    seat: Seat<FourPlayer>,
) -> Observation<FourPlayer> {
    let mut observation = opening_observation(&players[usize::from(seat.index())]);
    observation.rivers = FourPlayer::array_from_fn(|index| {
        players[index].he().iter().map(|sipai| sipai.kind).collect()
    });
    observation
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

fn opening_dapai<P: PlayerCount>(hand: &Bingpai<'_, P>) -> impl Iterator<Item = Action> {
    TileKind::ALL
        .into_iter()
        .filter(move |&kind| hand.count(kind) > 0)
        .map(|kind| Action::Dapai(Dapai::Shouqie(kind)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deals_from_the_zhuangjia_and_keeps_players_in_fixed_seat_order() {
        let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
        let inventory = TileInventory::<FourPlayer>::new(counts).unwrap();
        let tiles: Vec<_> = TileKind::ALL
            .into_iter()
            .flat_map(|kind| std::iter::repeat_n(kind, usize::from(inventory.count(kind))))
            .collect();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let zhuangjia = Seat::from_index(3).unwrap();
        let round = RoundState::new(bipai, zhuangjia).unwrap();

        assert_eq!(round.phase.seat, zhuangjia);
        for (offset, kind) in TileKind::ALL[..4].iter().copied().enumerate() {
            let seat = (3 + offset) % 4;
            assert_eq!(round.players[seat].bingpai().count(kind), 4);
        }
        assert_eq!(round.players[3].bingpai().count(tiles[52]), 1);

        let awaiting_draw = round.dapai(Dapai::Shouqie(tiles[0])).unwrap();
        let ZimoOutcome::Drew(next_turn) = awaiting_draw.zimo().unwrap() else {
            panic!("the next seat should draw from the live wall");
        };
        assert_eq!(next_turn.phase.seat.index(), 0);
        assert_eq!(next_turn.players[0].zimopai(), Some(tiles[53]));
    }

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
            opening_dapai(&hand).collect::<Vec<_>>(),
            vec![
                Action::Dapai(Dapai::Shouqie(M1)),
                Action::Dapai(Dapai::Shouqie(P2))
            ]
        );
    }
}
