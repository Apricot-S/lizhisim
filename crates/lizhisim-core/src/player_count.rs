// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use crate::TileKind;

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
    const TILE_TOTAL: usize;

    /// Base tile kinds excluded from the wall.
    const EXCLUDED_TILES: &'static [TileKind];
}

/// Type-level marker for a four-player game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FourPlayer {}

impl sealed::Sealed for FourPlayer {}

impl PlayerCount for FourPlayer {
    const TILE_TOTAL: usize = 136;
    const EXCLUDED_TILES: &'static [TileKind] = &[];
}

/// Type-level marker for a three-player game with a 108-tile wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThreePlayer {}

impl sealed::Sealed for ThreePlayer {}

impl PlayerCount for ThreePlayer {
    const TILE_TOTAL: usize = 108;
    const EXCLUDED_TILES: &'static [TileKind] = &[
        TileKind::M2,
        TileKind::M3,
        TileKind::M4,
        TileKind::M5,
        TileKind::M6,
        TileKind::M7,
        TileKind::M8,
    ];
}
