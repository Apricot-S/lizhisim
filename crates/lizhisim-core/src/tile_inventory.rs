// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use core::marker::PhantomData;

use crate::{PlayerCount, TileKind};

/// The number of copies of each tile kind used in a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileInventory<P: PlayerCount> {
    counts: [u8; TileKind::ALL.len()],
    players: PhantomData<fn() -> P>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileInventoryError {
    TooManyCopies { kind: TileKind, count: u16 },
    WrongTotal { expected: usize, actual: usize },
}

impl<P: PlayerCount> TileInventory<P> {
    /// Validates counts in the order of [`TileKind::ALL`] against the rules' expected total.
    pub fn new(
        counts: [u8; TileKind::ALL.len()],
        expected_total: usize,
    ) -> Result<Self, TileInventoryError> {
        for kind in TileKind::ALL
            .into_iter()
            .filter(|kind| !kind.is_hong_baopai())
        {
            let red_count = match kind {
                TileKind::M5 => counts[TileKind::M0.index()],
                TileKind::P5 => counts[TileKind::P0.index()],
                TileKind::S5 => counts[TileKind::S0.index()],
                _ => 0,
            };
            let count = u16::from(counts[kind.index()]) + u16::from(red_count);
            if count > 4 {
                return Err(TileInventoryError::TooManyCopies { kind, count });
            }
        }
        let actual = counts.iter().copied().map(usize::from).sum();
        if actual != expected_total {
            return Err(TileInventoryError::WrongTotal {
                expected: expected_total,
                actual,
            });
        }
        Ok(Self {
            counts,
            players: PhantomData,
        })
    }

    /// Returns the number of copies of this exact kind, including its red status.
    pub const fn count(&self, kind: TileKind) -> u8 {
        self.counts[kind.index()]
    }
}
