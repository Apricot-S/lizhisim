// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use lizhisim_core::{
    action::{Action, Dapai},
    bipai::{Bipai, BipaiError},
    player::{Player, PlayerError},
    player_count::PlayerCount,
    seat::Seat,
};
use lizhisim_rules::RuleSet;
use thiserror::Error;

use crate::event::Event;

/// An operation failed while starting or advancing a round.
#[derive(Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RoundError {
    #[error("the wall operation failed")]
    Bipai(#[from] BipaiError),
    #[error("the player operation failed")]
    Player(#[from] PlayerError),
}

/// The next round state or outcome, with events in occurrence order on success.
pub type RoundResult<State, Events> = Result<(State, Events), RoundError>;

/// The round is waiting for the current seat to discard.
pub struct AwaitDapai<P: PlayerCount> {
    seat: Seat<P>,
}

/// The round is ready for the next seat to draw.
pub struct AwaitZimo<P: PlayerCount> {
    seat: Seat<P>,
}

/// The round has ended.
pub struct Ended;

/// The wall and fixed-seat player states for one round.
pub struct RoundState<'a, 'rules, P: PlayerCount, B: Bipai<'a, P>, Phase> {
    rules: &'rules RuleSet<P>,
    bipai: B,
    players: P::Array<Player<'a, P>>,
    phase: Phase,
}

impl<'a, 'rules, P: PlayerCount, B: Bipai<'a, P>, Phase> RoundState<'a, 'rules, P, B, Phase> {
    /// The players in fixed seat order, starting with the initial zhuangjia.
    pub fn players(&self) -> &P::Array<Player<'a, P>> {
        &self.players
    }

    /// The wall used by this round.
    pub fn bipai(&self) -> &B {
        &self.bipai
    }

    fn transition<Next>(self, phase: Next) -> RoundState<'a, 'rules, P, B, Next> {
        RoundState {
            rules: self.rules,
            bipai: self.bipai,
            players: self.players,
            phase,
        }
    }
}

impl<'a, 'rules, P: PlayerCount, B: Bipai<'a, P>> RoundState<'a, 'rules, P, B, AwaitDapai<P>> {
    /// Deals the initial hands, optionally reveals baopai, and prepares the first discard.
    pub fn new(
        rules: &'rules RuleSet<P>,
        mut bipai: B,
        zhuangjia: Seat<P>,
    ) -> RoundResult<Self, impl Iterator<Item = Event<P>>> {
        let zhuangjia_index = usize::from(zhuangjia.index());
        let mut hands = bipai.qipai()?;
        // The deal starts at the dealer, while players are indexed by fixed seat.
        hands.as_mut().rotate_right(zhuangjia_index);
        let baopai_indicator = if rules.baopai_enabled() {
            Some(bipai.reveal_baopai_indicator()?)
        } else {
            None
        };
        // The wall deals thirteen tiles to every seat. Complete the zhuangjia's deal.
        let last_dealt_tile = bipai.zimo(zhuangjia)?;
        hands.as_mut()[zhuangjia_index]
            .add(last_dealt_tile)
            .map_err(PlayerError::from)?;
        let start = Event::StartRound {
            zhuangjia,
            hands: P::array_from_fn(|index| *hands.as_ref()[index].counts()),
            baopai_indicator,
        };
        let round = Self {
            rules,
            bipai,
            players: P::map_array(hands, Player::new),
            phase: AwaitDapai { seat: zhuangjia },
        };
        Ok((round, [start].into_iter()))
    }

    /// The fixed seat expected to discard.
    pub fn seat(&self) -> Seat<P> {
        self.phase.seat
    }

    /// The current seat's discard choices in candidate order.
    pub fn legal_actions(&self) -> impl Iterator<Item = Action> {
        let player = &self.players.as_ref()[usize::from(self.phase.seat.index())];
        player.dapai_candidates().map(Action::Dapai)
    }

    /// Applies the current seat's discard and advances to the next seat.
    pub fn dapai(
        mut self,
        dapai: Dapai,
    ) -> RoundResult<RoundState<'a, 'rules, P, B, AwaitZimo<P>>, impl Iterator<Item = Event<P>>>
    {
        let actor = self.phase.seat;
        let index = usize::from(actor.index());
        self.players.as_mut()[index].dapai(dapai)?;
        let next = (index + 1) % P::COUNT;
        let seat = Seat::from_index(next as u8).expect("the next seat must be in range");
        let event = Event::Dapai { seat: actor, dapai };
        Ok((self.transition(AwaitZimo { seat }), [event].into_iter()))
    }
}

/// The result of attempting to draw from the live wall.
pub enum ZimoOutcome<'a, 'rules, P: PlayerCount, B: Bipai<'a, P>> {
    Drew(RoundState<'a, 'rules, P, B, AwaitDapai<P>>),
    Ended(RoundState<'a, 'rules, P, B, Ended>),
}

impl<'a, 'rules, P: PlayerCount, B: Bipai<'a, P>> RoundState<'a, 'rules, P, B, AwaitZimo<P>> {
    /// Draws for the next seat or ends the round if the live wall is exhausted.
    pub fn zimo(
        mut self,
    ) -> RoundResult<ZimoOutcome<'a, 'rules, P, B>, impl Iterator<Item = Event<P>>> {
        let seat = self.phase.seat;
        let (outcome, event) = match self.bipai.zimo(seat) {
            Ok(tile) => {
                self.players.as_mut()[usize::from(seat.index())].zimo(tile)?;
                (
                    ZimoOutcome::Drew(self.transition(AwaitDapai { seat })),
                    Event::Zimo { seat, tile },
                )
            }
            Err(BipaiError::LiveWallExhausted) => (
                ZimoOutcome::Ended(self.transition(Ended)),
                Event::HuangpaiPingju,
            ),
            Err(error) => return Err(error.into()),
        };
        Ok((outcome, [event].into_iter()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lizhisim_core::{
        bipai::SequentialBipai, player_count::FourPlayer, tile::TileKind,
        tile_inventory::TileInventory,
    };

    const BAOPAI: RuleSet<FourPlayer> = RuleSet::new(true);
    const NO_BAOPAI: RuleSet<FourPlayer> = RuleSet::new(false);

    fn wall() -> ([TileKind; 136], TileInventory<FourPlayer>) {
        let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
        let inventory = TileInventory::new(counts).unwrap();
        let tiles = core::array::from_fn(|index| TileKind::ALL[index / 4]);
        (tiles, inventory)
    }

    #[test]
    fn deals_from_the_zhuangjia_and_keeps_players_in_fixed_seat_order() {
        let (tiles, inventory) = wall();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let zhuangjia = Seat::from_index(3).unwrap();
        let (round, _) = RoundState::new(&BAOPAI, bipai, zhuangjia).unwrap();

        assert_eq!(round.seat(), zhuangjia);
        for (offset, kind) in TileKind::ALL[..4].iter().copied().enumerate() {
            let seat = (3 + offset) % 4;
            assert_eq!(round.players()[seat].bingpai().count(kind), 4);
        }
        assert_eq!(round.players()[3].bingpai().count(tiles[52]), 1);
    }

    #[test]
    fn start_event_includes_the_zhuangjias_fourteenth_tile() {
        let (tiles, inventory) = wall();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let zhuangjia = Seat::from_index(3).unwrap();
        let (_, mut events) = RoundState::new(&BAOPAI, bipai, zhuangjia).unwrap();

        let Some(Event::StartRound {
            zhuangjia: starting_seat,
            hands,
            baopai_indicator,
        }) = events.next()
        else {
            panic!("expected the round start");
        };
        assert_eq!(starting_seat, zhuangjia);
        assert_eq!(baopai_indicator, Some(tiles[131]));
        for (offset, kind) in TileKind::ALL[..4].iter().copied().enumerate() {
            let seat = (3 + offset) % 4;
            let hand = &hands[seat];
            assert_eq!(hand[kind.index()], 4);
            assert_eq!(hand.iter().sum::<u8>(), if seat == 3 { 14 } else { 13 });
        }
        assert_eq!(hands[3][tiles[52].index()], 1);
    }

    #[test]
    fn completing_the_deal_emits_no_separate_draw_event() {
        let (tiles, inventory) = wall();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let (_, mut events) =
            RoundState::new(&BAOPAI, bipai, Seat::from_index(0).unwrap()).unwrap();

        assert!(matches!(events.next(), Some(Event::StartRound { .. })));
        assert!(events.next().is_none());
    }

    #[test]
    fn start_event_has_no_indicator_when_baopai_is_disabled() {
        let (tiles, inventory) = wall();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let (_, mut events) =
            RoundState::new(&NO_BAOPAI, bipai, Seat::from_index(0).unwrap()).unwrap();

        assert!(matches!(
            events.next(),
            Some(Event::StartRound {
                baopai_indicator: None,
                ..
            })
        ));
    }

    #[test]
    fn emits_the_applied_discard_with_its_seat() {
        let (tiles, inventory) = wall();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let zhuangjia = Seat::from_index(3).unwrap();
        let (round, _) = RoundState::new(&BAOPAI, bipai, zhuangjia).unwrap();
        let discard = Dapai::Shouqie(tiles[0]);
        let (_, mut events) = round.dapai(discard).unwrap();

        assert!(matches!(
            events.next(),
            Some(Event::Dapai { seat, dapai }) if seat == zhuangjia && dapai == discard
        ));
        assert!(events.next().is_none());
    }

    #[test]
    fn draws_for_seat_zero_after_seat_three_discards() {
        let (tiles, inventory) = wall();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let zhuangjia = Seat::from_index(3).unwrap();
        let (round, _) = RoundState::new(&BAOPAI, bipai, zhuangjia).unwrap();

        let (awaiting_draw, _) = round.dapai(Dapai::Shouqie(tiles[0])).unwrap();
        let (outcome, mut events) = awaiting_draw.zimo().unwrap();
        let ZimoOutcome::Drew(next_turn) = outcome else {
            panic!("the next seat should draw from the live wall");
        };
        assert_eq!(next_turn.seat().index(), 0);
        assert_eq!(next_turn.players()[0].zimopai(), Some(tiles[53]));
        assert!(matches!(
            events.next(),
            Some(Event::Zimo { seat, tile }) if seat.index() == 0 && tile == tiles[53]
        ));
        assert!(events.next().is_none());
    }

    #[test]
    fn emits_huangpai_pingju_when_the_live_wall_is_exhausted() {
        let (tiles, inventory) = wall();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let (mut round, _) = RoundState::new(&BAOPAI, bipai, Seat::from_index(0).unwrap()).unwrap();
        for _ in 0..69 {
            let Some(Action::Dapai(discard)) = round.legal_actions().next() else {
                panic!("expected a discard candidate");
            };
            let (awaiting_draw, _) = round.dapai(discard).unwrap();
            let (outcome, _) = awaiting_draw.zimo().unwrap();
            let ZimoOutcome::Drew(next) = outcome else {
                panic!("the live wall should still have tiles");
            };
            round = next;
        }

        let Some(Action::Dapai(discard)) = round.legal_actions().next() else {
            panic!("expected a final discard candidate");
        };
        let (awaiting_draw, _) = round.dapai(discard).unwrap();
        let (outcome, mut events) = awaiting_draw.zimo().unwrap();

        assert!(matches!(outcome, ZimoOutcome::Ended(_)));
        assert!(matches!(events.next(), Some(Event::HuangpaiPingju)));
        assert!(events.next().is_none());
    }
}
