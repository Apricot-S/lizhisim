// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use core::marker::PhantomData;

use crate::{FourPlayer, PlayerCount};

/// A participant's fixed position within a game. Position zero is the initial dealer.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Seat<P: PlayerCount> {
    index: u8,
    players: PhantomData<fn() -> P>,
}

impl<P: PlayerCount> Copy for Seat<P> {}

impl<P: PlayerCount> Clone for Seat<P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: PlayerCount> Seat<P> {
    pub const fn index(self) -> u8 {
        self.index
    }
}

impl Seat<FourPlayer> {
    /// Returns the seat at a zero-based position, if it exists.
    pub const fn from_index(index: u8) -> Option<Self> {
        if index < 4 {
            Some(Self {
                index,
                players: PhantomData,
            })
        } else {
            None
        }
    }
}
