// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use std::hash::{BuildHasher, RandomState};
use std::marker::PhantomData;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread;
use std::time::Duration;

use lizhisim_core::{
    action::Action,
    bipai::{Bipai, SequentialBipai},
    player_count::{FourPlayer, PlayerCount},
    seat::Seat,
    tile::TileKind,
    tile_inventory::TileInventory,
};
use lizhisim_engine::player::Player;
use lizhisim_engine::round::{DapaiOutcome, RoundState, ZimoOutcome};
use lizhisim_rules::RuleSet;

use super::{
    AgentContext, Agents4, DecisionRequest, Observation, RecordSink, RunError, Settings, StopHandle,
};
use crate::registry::{AgentHandle, AgentRegistry};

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
    let random = RandomState::new();
    let mut order = [0, 1, 2, 3];
    order.sort_by_key(|slot| random.hash_one(slot));
    let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
    let inventory = TileInventory::<FourPlayer>::new(counts)?;
    let tiles = opening_bipai(&inventory);
    let bipai = SequentialBipai::new(&tiles, &inventory)?;
    let zhuangjia = Seat::from_index(0).expect("the initial zhuangjia has a valid seat");
    run_round_4p(
        registry,
        order.map(|index| slots[index]),
        zhuangjia,
        bipai,
        &RuleSet::new(true),
        stop,
    )
}

/// Runs one four-player round using fixed seats and a caller-supplied wall.
///
/// `seats` is indexed by fixed seat, and `zhuangjia` identifies this round's first
/// seat to receive tiles. The wall is consumed in the order provided by the caller.
/// The initial baopai indicator is revealed only if the rules enable baopai.
pub fn run_round_4p(
    registry: &mut AgentRegistry<'_, FourPlayer>,
    seats: [AgentHandle<FourPlayer>; 4],
    zhuangjia: Seat<FourPlayer>,
    bipai: SequentialBipai<'_, FourPlayer>,
    rules: &RuleSet<FourPlayer>,
    stop: StopHandle,
) -> Result<(), RunError> {
    if seats.iter().any(|handle| !registry.contains(*handle)) {
        return Err(RunError::ForeignAgentHandle);
    }
    let (mut round, _) = RoundState::new(rules, bipai, zhuangjia)?;
    let mut pending = Vec::with_capacity(4);
    for (position, handle) in seats.into_iter().enumerate() {
        let seat = Seat::from_index(position as u8).expect("the seat must be in range");
        if stop.is_requested() {
            return Err(RunError::UserStop);
        }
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
    let mut opening = FourPlayer::array_from_fn(|i| {
        Some(opening_observation(&round.players()[i], round.bipai()))
    });
    let mut decide = |seat: Seat<FourPlayer>,
                      actions: Vec<Action<FourPlayer>>,
                      observation: Observation<FourPlayer>| {
        let mut observation = Some(observation);
        let mut decision = None;
        loop {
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
                            let obs = opening[usize::from(starting_seat.index())]
                                .take()
                                .expect("one start notification per seat");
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
                    observation: observation.take().expect("one observation per request"),
                    request_id,
                    legal_actions: actions.clone(),
                };
                decision = Some(
                    registry
                        .get_mut(seats[usize::from(seat.index())])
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
                request_id += 1;
                return Ok(reply.action.clone());
            }
            thread::park_timeout(Duration::from_millis(50));
        }
    };
    let ended = 'turn: loop {
        let seat = round.seat();
        let action = decide(
            seat,
            round.legal_actions().collect(),
            round_observation(round.players(), seat, round.bipai()),
        )?;
        let Action::Dapai(dapai) = action else {
            return Err(RunError::InvalidDecision);
        };
        let (mut after_discard, _) = round.dapai(dapai)?;
        let awaiting_draw = loop {
            match after_discard {
                DapaiOutcome::Draw(draw) => break draw,
                DapaiOutcome::Response(response) => {
                    let seat = response.responder();
                    match decide(
                        seat,
                        response.legal_actions().collect(),
                        round_observation(response.players(), seat, response.bipai()),
                    )? {
                        Action::Pass => after_discard = response.pass(),
                        Action::Chi(chi) => {
                            (round, _) = response.chi(chi)?;
                            continue 'turn;
                        }
                        Action::Peng(peng) => {
                            (round, _) = response.peng(peng)?;
                            continue 'turn;
                        }
                        _ => return Err(RunError::InvalidDecision),
                    }
                }
            }
        };
        let (outcome, _) = awaiting_draw.zimo()?;
        match outcome {
            ZimoOutcome::Drew(next_turn) => round = next_turn,
            ZimoOutcome::Ended(ended) => break ended,
        }
    };

    let mut notifications = Vec::with_capacity(4);
    for (position, handle) in seats.into_iter().enumerate() {
        let seat = Seat::from_index(position as u8).expect("the seat must be in range");
        if stop.is_requested() {
            return Err(RunError::UserStop);
        }
        notifications.push(
            registry
                .get_mut(handle)
                .ok_or(RunError::ForeignAgentHandle)?
                .end_round(
                    opening_context(seat),
                    round_observation(ended.players(), seat, ended.bipai()),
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

fn opening_context<P: PlayerCount>(seat: Seat<P>) -> AgentContext<P> {
    AgentContext { game_id: 0, seat }
}

fn round_observation(
    players: &[Player<'_, '_, FourPlayer>; 4],
    seat: Seat<FourPlayer>,
    bipai: &SequentialBipai<'_, FourPlayer>,
) -> Observation<FourPlayer> {
    let mut observation = opening_observation(&players[usize::from(seat.index())], bipai);
    observation.rivers = FourPlayer::array_from_fn(|index| {
        players[index].he().iter().map(|sipai| sipai.kind).collect()
    });
    observation
}

fn opening_observation(
    player: &Player<'_, '_, FourPlayer>,
    bipai: &SequentialBipai<'_, FourPlayer>,
) -> Observation<FourPlayer> {
    let zimopai = player.zimopai();
    Observation {
        remaining: bipai.remaining(),
        baopai_indicators: bipai.baopai_indicators().to_vec(),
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
