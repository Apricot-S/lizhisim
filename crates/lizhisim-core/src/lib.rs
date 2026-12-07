// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

#![no_std]

mod player_count;
mod seat;
mod tile;

pub use player_count::{FourPlayer, PlayerCount};
pub use seat::Seat;
pub use tile::TileKind;
