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
    pub consumed: [TileKind; 2],
}

impl<P: PlayerCount> Copy for Chi<P> {}

impl<P: PlayerCount> Clone for Chi<P> {
    fn clone(&self) -> Self {
        *self
    }
}

/// A claimed triplet.
#[derive(Debug, PartialEq, Eq)]
pub struct Peng<P: PlayerCount> {
    /// Seat that discarded the claimed tile.
    pub from: Seat<P>,
    pub tile: TileKind,
    /// The two tiles taken from the caller's concealed hand.
    pub consumed: [TileKind; 2],
}

impl<P: PlayerCount> Copy for Peng<P> {}

impl<P: PlayerCount> Clone for Peng<P> {
    fn clone(&self) -> Self {
        *self
    }
}
