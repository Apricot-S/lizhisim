// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use crate::tile::TileKind;

/// An action that can be chosen during a round.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Dapai(Dapai),
    /// Claims the discard to form a triplet.
    Peng([TileKind; 2]),
    /// Declines to respond to a discard.
    Pass,
}

/// A discard from the hand or of the tile just drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dapai {
    Moqie(TileKind),
    Shouqie(TileKind),
}
