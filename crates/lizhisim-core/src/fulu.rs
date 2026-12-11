// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use crate::{
    action::{Chi, Peng},
    player_count::PlayerCount,
};

/// A meld in a player's hand.
#[non_exhaustive]
#[derive(Debug, PartialEq, Eq)]
pub enum Fulu<P: PlayerCount> {
    Chi(Chi<P>),
    Peng(Peng<P>),
}
