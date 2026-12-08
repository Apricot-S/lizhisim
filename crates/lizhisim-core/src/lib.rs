// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

#![no_std]

mod action;
mod bingpai;
mod bipai;
mod player;
mod player_count;
pub mod round;
mod seat;
mod tile;
mod tile_inventory;

pub use action::{Action, Dapai};
pub use bingpai::{Bingpai, BingpaiError};
pub use bipai::{Bipai, BipaiError, SequentialBipai};
pub use player::{Player, PlayerError, Sipai};
pub use player_count::{FourPlayer, PlayerCount, ThreePlayer};
pub use round::RoundError;
pub use seat::Seat;
pub use tile::{TileCounts, TileKind};
pub use tile_inventory::{TileInventory, TileInventoryError};
