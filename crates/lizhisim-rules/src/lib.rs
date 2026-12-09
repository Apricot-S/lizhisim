// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

#![no_std]

//! Rule configuration and preset resolution for LizhiSim.

use core::marker::PhantomData;

use lizhisim_core::player_count::PlayerCount;

/// Rules for a game with the specified player count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSet<P: PlayerCount> {
    players: PhantomData<P>,
    enable_baopai: bool,
}

impl<P: PlayerCount> RuleSet<P> {
    /// Creates a rule set.
    pub const fn new(enable_baopai: bool) -> Self {
        Self {
            players: PhantomData,
            enable_baopai,
        }
    }

    /// Whether the game uses baopai.
    pub const fn enable_baopai(&self) -> bool {
        self.enable_baopai
    }
}
