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
    ExcludedTile { kind: TileKind },
    TooManyCopies { kind: TileKind, count: u16 },
    WrongTotal { expected: usize, actual: usize },
}

impl<P: PlayerCount> TileInventory<P> {
    /// Validates counts in the order of [`TileKind::ALL`] for the specified player count.
    pub fn new(counts: [u8; TileKind::ALL.len()]) -> Result<Self, TileInventoryError> {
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
            if count != 0 && P::EXCLUDED_TILES.contains(&kind) {
                return Err(TileInventoryError::ExcludedTile { kind });
            }
            if count > 4 {
                return Err(TileInventoryError::TooManyCopies { kind, count });
            }
        }
        let actual = counts.iter().copied().map(usize::from).sum();
        if actual != P::TILE_TOTAL {
            return Err(TileInventoryError::WrongTotal {
                expected: P::TILE_TOTAL,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FourPlayer, ThreePlayer};

    #[test]
    fn enforces_wall_composition_for_each_player_count() {
        let mut counts = [4; TileKind::ALL.len()];
        for kind in [TileKind::M0, TileKind::P0, TileKind::S0] {
            counts[kind.index()] = 0;
        }
        assert!(TileInventory::<FourPlayer>::new(counts).is_ok());
        for &kind in ThreePlayer::EXCLUDED_TILES {
            counts[kind.index()] = 0;
        }
        assert!(TileInventory::<ThreePlayer>::new(counts).is_ok());
        assert_eq!(
            TileInventory::<FourPlayer>::new(counts),
            Err(TileInventoryError::WrongTotal {
                expected: 136,
                actual: 108
            }),
        );
        counts[TileKind::M1.index()] -= 1;
        counts[TileKind::M0.index()] = 1;
        assert_eq!(
            TileInventory::<ThreePlayer>::new(counts),
            Err(TileInventoryError::ExcludedTile { kind: TileKind::M5 }),
        );
    }
}
