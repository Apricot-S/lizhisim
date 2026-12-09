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
    baopai_enabled: bool,
}

impl<P: PlayerCount> RuleSet<P> {
    /// Creates a rule set.
    pub const fn new(baopai_enabled: bool) -> Self {
        Self {
            players: PhantomData,
            baopai_enabled,
        }
    }

    /// Whether the game uses baopai.
    pub const fn baopai_enabled(&self) -> bool {
        self.baopai_enabled
    }
}
