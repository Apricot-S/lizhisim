// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

#![no_std]

//! Rule configuration and preset resolution for LizhiSim.

use core::marker::PhantomData;

use lizhisim_core::player_count::PlayerCount;

/// Immediate discard restrictions after chi or peng. Red and ordinary fives
/// of the same suit count as the same tile for these restrictions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shiti {
    /// Allow any otherwise legal discard.
    Allow,
    /// Forbid discarding the same tile as the claimed tile.
    ForbidSameTile,
    /// Also forbid the tile at the other end of a two-sided chi.
    ForbidSameTileAndSuji,
}

/// Rules for a game with the specified player count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSet<P: PlayerCount> {
    players: PhantomData<P>,
    enable_baopai: bool,
    shiti: Shiti,
}

impl<P: PlayerCount> RuleSet<P> {
    /// Creates a rule set that allows shiti.
    pub const fn new(enable_baopai: bool) -> Self {
        Self {
            players: PhantomData,
            enable_baopai,
            shiti: Shiti::Allow,
        }
    }

    /// Sets the immediate discard restriction after a call.
    pub const fn with_shiti(mut self, shiti: Shiti) -> Self {
        self.shiti = shiti;
        self
    }

    /// The configured restriction on the discard after a call.
    pub const fn shiti(&self) -> Shiti {
        self.shiti
    }

    /// Whether the game uses baopai.
    pub const fn enable_baopai(&self) -> bool {
        self.enable_baopai
    }
}
