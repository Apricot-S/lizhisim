// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use thiserror::Error;

use crate::{PlayerCount, TileCounts, TileInventory, TileKind};

#[derive(Debug, PartialEq, Eq, Error)]
pub enum BipaiError {
    #[error("wall contains {actual} tiles, expected {expected}")]
    WrongLength { expected: usize, actual: usize },
    #[error("wall contains {actual} copies of {kind:?}, expected {expected}")]
    WrongTileCount {
        kind: TileKind,
        expected: u8,
        actual: u8,
    },
}

/// A wall with a validated order supplied by the caller.
#[derive(Debug)]
pub struct Bipai<'a, P: PlayerCount> {
    _tiles: &'a [TileKind],
    _inventory: &'a TileInventory<P>,
}

impl<'a, P: PlayerCount> Bipai<'a, P> {
    /// Validates the supplied wall against the inventory and borrows its order.
    pub fn new(tiles: &'a [TileKind], inventory: &'a TileInventory<P>) -> Result<Self, BipaiError> {
        let expected = TileKind::ALL
            .into_iter()
            .map(|kind| usize::from(inventory.count(kind)))
            .sum();
        if tiles.len() != expected {
            return Err(BipaiError::WrongLength {
                expected,
                actual: tiles.len(),
            });
        }

        let mut counts: TileCounts = [0; TileKind::ALL.len()];
        for &kind in tiles {
            counts[kind.index()] += 1;
        }
        for kind in TileKind::ALL {
            let expected = inventory.count(kind);
            let actual = counts[kind.index()];
            if actual != expected {
                return Err(BipaiError::WrongTileCount {
                    kind,
                    expected,
                    actual,
                });
            }
        }

        Ok(Self {
            _tiles: tiles,
            _inventory: inventory,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FourPlayer;

    fn wall() -> ([TileKind; 136], TileInventory<FourPlayer>) {
        let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
        let tiles = core::array::from_fn(|index| TileKind::ALL[index / 4]);
        (tiles, TileInventory::new(counts).unwrap())
    }

    #[test]
    fn accepts_a_wall_matching_the_inventory() {
        let (tiles, inventory) = wall();
        assert!(Bipai::new(&tiles, &inventory).is_ok());
    }

    #[test]
    fn rejects_a_wall_with_the_wrong_length() {
        let (tiles, inventory) = wall();
        assert_eq!(
            Bipai::new(&tiles[..135], &inventory).unwrap_err(),
            BipaiError::WrongLength {
                expected: 136,
                actual: 135
            },
        );
    }

    #[test]
    fn rejects_a_wall_with_the_wrong_tile_counts() {
        let (mut tiles, inventory) = wall();
        tiles[0] = TileKind::M2;
        assert_eq!(
            Bipai::new(&tiles, &inventory).unwrap_err(),
            BipaiError::WrongTileCount {
                kind: TileKind::M1,
                expected: 4,
                actual: 3
            },
        );
    }
}
