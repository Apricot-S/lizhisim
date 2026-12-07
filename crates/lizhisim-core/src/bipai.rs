// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use thiserror::Error;

use crate::{Bingpai, FourPlayer, PlayerCount, TileCounts, TileInventory, TileKind};

#[derive(Debug, PartialEq, Eq, Error)]
pub enum BipaiError {
    #[error("the initial hands have already been dealt")]
    AlreadyDealt,
    #[error("wall contains {actual} tiles, expected {expected}")]
    WrongLength { expected: usize, actual: usize },
    #[error("wall contains {actual} copies of {kind:?}, expected {expected}")]
    WrongTileCount {
        kind: TileKind,
        expected: u8,
        actual: u8,
    },
}

/// Operations shared by walls that supply tiles to a game.
pub trait Bipai<P: PlayerCount> {
    /// The starting hands, in seat order beginning with the dealer.
    type DealtHands;

    /// Deals the initial hands and advances the wall.
    fn qipai(&mut self) -> Result<Self::DealtHands, BipaiError>;
}

/// A wall that supplies tiles in a validated order supplied by the caller.
#[derive(Debug)]
pub struct SequentialBipai<'a, P: PlayerCount> {
    tiles: &'a [TileKind],
    inventory: &'a TileInventory<P>,
    cursor: usize,
}

impl<'a, P: PlayerCount> SequentialBipai<'a, P> {
    /// Validates the supplied wall against the inventory and borrows its order.
    pub fn new(tiles: &'a [TileKind], inventory: &'a TileInventory<P>) -> Result<Self, BipaiError> {
        let expected = TileInventory::<P>::TOTAL_TILES;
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
            tiles,
            inventory,
            cursor: 0,
        })
    }
}

impl<'a> Bipai<FourPlayer> for SequentialBipai<'a, FourPlayer> {
    type DealtHands = [Bingpai<'a, FourPlayer>; 4];

    fn qipai(&mut self) -> Result<Self::DealtHands, BipaiError> {
        if self.cursor != 0 {
            return Err(BipaiError::AlreadyDealt);
        }

        let hands = core::array::from_fn(|seat| {
            let mut hand = Bingpai::new(self.inventory);
            let offset = seat * 4;
            for start in [0, 16, 32] {
                for &tile in &self.tiles[start + offset..start + offset + 4] {
                    hand.add(tile).expect("the wall matches the inventory");
                }
            }
            hand.add(self.tiles[48 + seat])
                .expect("the wall matches the inventory");
            hand
        });
        self.cursor = 52;
        Ok(hands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> ([TileKind; 136], TileInventory<FourPlayer>) {
        let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
        let tiles = core::array::from_fn(|index| TileKind::ALL[index / 4]);
        (tiles, TileInventory::new(counts).unwrap())
    }

    #[test]
    fn deals_four_tile_batches_followed_by_one_tile_per_seat() {
        let (tiles, inventory) = wall();
        let mut wall = SequentialBipai::new(&tiles, &inventory).unwrap();
        let hands = wall.qipai().unwrap();
        let expected: [TileCounts; 4] = core::array::from_fn(|seat| {
            let mut counts = [0; TileKind::ALL.len()];
            for kind in [seat, 4 + seat, 8 + seat] {
                counts[kind] = 4;
            }
            counts[12] = 1;
            counts
        });
        assert_eq!(hands.each_ref().map(|hand| *hand.counts()), expected);
    }

    #[test]
    fn rejects_dealing_twice() {
        let (tiles, inventory) = wall();
        let mut wall = SequentialBipai::new(&tiles, &inventory).unwrap();
        wall.qipai().unwrap();
        assert_eq!(wall.qipai().unwrap_err(), BipaiError::AlreadyDealt);
    }

    #[test]
    fn accepts_a_wall_matching_the_inventory() {
        let (tiles, inventory) = wall();
        assert!(SequentialBipai::new(&tiles, &inventory).is_ok());
    }

    #[test]
    fn rejects_a_wall_with_the_wrong_length() {
        let (tiles, inventory) = wall();
        assert_eq!(
            SequentialBipai::new(&tiles[..135], &inventory).unwrap_err(),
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
            SequentialBipai::new(&tiles, &inventory).unwrap_err(),
            BipaiError::WrongTileCount {
                kind: TileKind::M1,
                expected: 4,
                actual: 3
            },
        );
    }
}
