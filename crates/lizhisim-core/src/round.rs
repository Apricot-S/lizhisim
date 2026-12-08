// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use thiserror::Error;

use crate::{
    action::{Action, Dapai},
    bipai::{Bipai, BipaiError},
    player::{Player, PlayerError},
    player_count::PlayerCount,
    seat::Seat,
};

/// An operation failed while starting or advancing a round.
#[derive(Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RoundError {
    #[error("the wall operation failed")]
    Bipai(#[from] BipaiError),
    #[error("the player operation failed")]
    Player(#[from] PlayerError),
}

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
pub struct RoundState<'a, P: PlayerCount, B: Bipai<'a, P>, Phase> {
    bipai: B,
    players: P::Array<Player<'a, P>>,
    phase: Phase,
}

impl<'a, P: PlayerCount, B: Bipai<'a, P>, Phase> RoundState<'a, P, B, Phase> {
    /// The players in fixed seat order, starting with the initial zhuangjia.
    pub fn players(&self) -> &P::Array<Player<'a, P>> {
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
    /// Deals from the given zhuangjia and prepares that seat's first discard.
    pub fn new(mut bipai: B, zhuangjia: Seat<P>) -> Result<Self, RoundError> {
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
    pub fn dapai(mut self, dapai: Dapai) -> Result<RoundState<'a, P, B, AwaitZimo<P>>, RoundError> {
        let index = usize::from(self.phase.seat.index());
        self.players.as_mut()[index].dapai(dapai)?;
        let next = (index + 1) % P::COUNT;
        let seat = Seat::from_index(next as u8).expect("the next seat must be in range");
        Ok(self.transition(AwaitZimo { seat }))
    }
}

/// The result of attempting to draw from the live wall.
pub enum ZimoOutcome<'a, P: PlayerCount, B: Bipai<'a, P>> {
    Drew(RoundState<'a, P, B, AwaitDapai<P>>),
    Ended(RoundState<'a, P, B, Ended>),
}

impl<'a, P: PlayerCount, B: Bipai<'a, P>> RoundState<'a, P, B, AwaitZimo<P>> {
    /// Draws for the next seat or ends the round if the live wall is exhausted.
    pub fn zimo(mut self) -> Result<ZimoOutcome<'a, P, B>, RoundError> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bipai::SequentialBipai, player_count::FourPlayer, tile::TileKind,
        tile_inventory::TileInventory,
    };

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
        let round = RoundState::new(bipai, zhuangjia).unwrap();

        assert_eq!(round.seat(), zhuangjia);
        for (offset, kind) in TileKind::ALL[..4].iter().copied().enumerate() {
            let seat = (3 + offset) % 4;
            assert_eq!(round.players()[seat].bingpai().count(kind), 4);
        }
        assert_eq!(round.players()[3].bingpai().count(tiles[52]), 1);
    }

    #[test]
    fn draws_for_seat_zero_after_seat_three_discards() {
        let (tiles, inventory) = wall();
        let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        let zhuangjia = Seat::from_index(3).unwrap();
        let round = RoundState::new(bipai, zhuangjia).unwrap();

        let awaiting_draw = round.dapai(Dapai::Shouqie(tiles[0])).unwrap();
        let ZimoOutcome::Drew(next_turn) = awaiting_draw.zimo().unwrap() else {
            panic!("the next seat should draw from the live wall");
        };
        assert_eq!(next_turn.seat().index(), 0);
        assert_eq!(next_turn.players()[0].zimopai(), Some(tiles[53]));
    }
}
