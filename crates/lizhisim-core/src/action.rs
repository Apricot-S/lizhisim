// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use crate::{player_count::PlayerCount, seat::Seat, tile::TileKind};

/// An action that can be chosen during a round.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum Action<P: PlayerCount> {
    Dapai(Dapai),
    Chi(Chi<P>),
    /// Claims the discard to form a triplet.
    Peng(Peng<P>),
    /// Declines to respond to a discard.
    Pass,
}

/// A discard from the hand or of the tile just drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dapai {
    Moqie(TileKind),
    Shouqie(TileKind),
}

/// A claimed sequence. Consumed tiles are ordered by rank.
#[derive(Debug, PartialEq, Eq)]
pub struct Chi<P: PlayerCount> {
    pub from: Seat<P>,
    pub tile: TileKind,
    consumed: [TileKind; 2],
}

impl<P: PlayerCount> Copy for Chi<P> {}

impl<P: PlayerCount> Clone for Chi<P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: PlayerCount> Chi<P> {
    /// Stores the consumed tiles in rank order, preserving red fives.
    pub fn new(from: Seat<P>, tile: TileKind, mut consumed: [TileKind; 2]) -> Self {
        consumed.sort_unstable_by_key(|tile| tile.to_base_kind());
        Self {
            from,
            tile,
            consumed,
        }
    }

    pub const fn consumed(&self) -> [TileKind; 2] {
        self.consumed
    }
}

/// A claimed triplet.
#[derive(Debug, PartialEq, Eq)]
pub struct Peng<P: PlayerCount> {
    /// Seat that discarded the claimed tile.
    pub from: Seat<P>,
    pub tile: TileKind,
    /// The two tiles taken from the caller's concealed hand.
    consumed: [TileKind; 2],
}

impl<P: PlayerCount> Copy for Peng<P> {}

impl<P: PlayerCount> Clone for Peng<P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: PlayerCount> Peng<P> {
    /// Stores ordinary tiles before red tiles in a mixed pair.
    pub fn new(from: Seat<P>, tile: TileKind, mut consumed: [TileKind; 2]) -> Self {
        consumed.sort_unstable();
        Self {
            from,
            tile,
            consumed,
        }
    }

    pub const fn consumed(&self) -> [TileKind; 2] {
        self.consumed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player_count::FourPlayer;
    use TileKind::*;

    #[test]
    fn chi_orders_consumed_by_rank_and_preserves_red_fives() {
        let from = Seat::<FourPlayer>::from_index(2).unwrap();
        for pair in [[M6, M0], [M0, M6]] {
            let chi = Chi::new(from, M4, pair);
            assert_eq!((chi.from, chi.tile, chi.consumed()), (from, M4, [M0, M6]));
        }
    }

    #[test]
    fn peng_orders_ordinary_before_red_and_preserves_identical_pairs() {
        let from = Seat::<FourPlayer>::from_index(1).unwrap();
        for (pair, expected) in [
            ([P0, P5], [P5, P0]),
            ([P5, P0], [P5, P0]),
            ([P5; 2], [P5; 2]),
            ([P0; 2], [P0; 2]),
        ] {
            let peng = Peng::new(from, P5, pair);
            assert_eq!(
                (peng.from, peng.tile, peng.consumed()),
                (from, P5, expected)
            );
        }
    }
}
