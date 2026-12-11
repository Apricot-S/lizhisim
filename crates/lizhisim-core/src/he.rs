// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use crate::{player_count::PlayerCount, seat::Seat, tile::TileKind};

const HE_CAPACITY: usize = 27;

/// 死牌: A discarded tile in a player's river.
#[derive(Debug, PartialEq, Eq)]
pub struct Sipai<P: PlayerCount> {
    pub kind: TileKind,
    pub is_moqie: bool,
    /// The seat that called this discard, if any.
    pub called_by: Option<Seat<P>>,
}

impl<P: PlayerCount> Copy for Sipai<P> {}

impl<P: PlayerCount> Clone for Sipai<P> {
    fn clone(&self) -> Self {
        *self
    }
}

/// 河: A player's discards in chronological order.
#[derive(Debug)]
pub struct He<P: PlayerCount> {
    discards: heapless::Vec<Sipai<P>, HE_CAPACITY>,
}

impl<P: PlayerCount> He<P> {
    pub(crate) const fn new() -> Self {
        Self {
            discards: heapless::Vec::new(),
        }
    }

    pub(crate) fn is_full(&self) -> bool {
        self.discards.is_full()
    }

    /// Returns the discards in chronological order.
    pub fn as_slice(&self) -> &[Sipai<P>] {
        &self.discards
    }

    /// Appends a discard, returning it if the river is full.
    pub fn push(&mut self, discard: Sipai<P>) -> Result<(), Sipai<P>> {
        self.discards.push(discard)
    }

    /// Records the caller of the most recent discard.
    ///
    /// # Panics
    ///
    /// Panics if the river is empty.
    pub fn mark_last_discard_called(&mut self, seat: Seat<P>) {
        self.discards
            .last_mut()
            .expect("a claim follows a discard")
            .called_by = Some(seat);
    }
}
