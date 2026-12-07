// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

mod sealed {
    pub trait Sealed {}
}

/// A player count supported by LizhiSim.
///
/// Implementing `PlayerCount` for a custom type outside `lizhisim-core` fails to compile.
///
/// ```compile_fail,E0277
/// struct CustomCount;
/// // This implementation fails to compile because PlayerCount is sealed.
/// impl lizhisim_core::PlayerCount for CustomCount {}
/// ```
pub trait PlayerCount: sealed::Sealed {
    /// The number of seats in a game.
    const COUNT: usize;
}

/// Type-level marker for a four-player game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FourPlayer {}

impl sealed::Sealed for FourPlayer {}

impl PlayerCount for FourPlayer {
    const COUNT: usize = 4;
}

/// Type-level marker for a three-player game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThreePlayer {}

impl sealed::Sealed for ThreePlayer {}

impl PlayerCount for ThreePlayer {
    const COUNT: usize = 3;
}
