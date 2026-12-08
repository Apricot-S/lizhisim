// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use thiserror::Error;

use crate::{
    player_count::PlayerCount,
    tile::{TileCounts, TileKind},
    tile_inventory::TileInventory,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BingpaiError {
    #[error("tile kind {kind:?} is not in the hand")]
    TileNotPresent { kind: TileKind },
    #[error("tile kind {kind:?} exceeds the inventory limit of {limit}")]
    TileCountExceeded { kind: TileKind, limit: u8 },
}

/// 兵牌: The concealed tiles held by a player, counted by exact tile kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bingpai<'a, P: PlayerCount> {
    counts: TileCounts,
    inventory: &'a TileInventory<P>,
}

impl<'a, P: PlayerCount> Bingpai<'a, P> {
    pub const fn new(inventory: &'a TileInventory<P>) -> Self {
        Self {
            counts: [0; TileKind::ALL.len()],
            inventory,
        }
    }

    pub const fn counts(&self) -> &TileCounts {
        &self.counts
    }

    pub const fn count(&self, kind: TileKind) -> u8 {
        self.counts[kind.index()]
    }

    pub fn add(&mut self, kind: TileKind) -> Result<(), BingpaiError> {
        let limit = self.inventory.count(kind);
        let count = &mut self.counts[kind.index()];
        if *count >= limit {
            return Err(BingpaiError::TileCountExceeded { kind, limit });
        }
        *count += 1;
        Ok(())
    }

    pub fn remove(&mut self, kind: TileKind) -> Result<(), BingpaiError> {
        let count = &mut self.counts[kind.index()];
        *count = count
            .checked_sub(1)
            .ok_or(BingpaiError::TileNotPresent { kind })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player_count::FourPlayer;

    fn inventory() -> TileInventory<FourPlayer> {
        let mut counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
        counts[TileKind::M5.index()] = 3;
        counts[TileKind::M0.index()] = 1;
        TileInventory::new(counts).unwrap()
    }

    #[test]
    fn adds_the_exact_tile_kind() {
        let inventory = inventory();
        let mut hand = Bingpai::new(&inventory);
        hand.add(TileKind::M0).unwrap();
        let mut expected = [0; TileKind::ALL.len()];
        expected[TileKind::M0.index()] = 1;
        assert_eq!(hand.counts(), &expected);
    }

    #[test]
    fn removes_one_copy() {
        let inventory = inventory();
        let mut hand = Bingpai::new(&inventory);
        hand.add(TileKind::M5).unwrap();
        hand.add(TileKind::M5).unwrap();
        hand.remove(TileKind::M5).unwrap();
        assert_eq!(hand.count(TileKind::M5), 1);
    }

    #[test]
    fn rejects_more_copies_than_the_inventory_allows() {
        let inventory = inventory();
        let mut hand = Bingpai::new(&inventory);
        hand.add(TileKind::M0).unwrap();
        assert_eq!(
            hand.add(TileKind::M0),
            Err(BingpaiError::TileCountExceeded {
                kind: TileKind::M0,
                limit: 1
            }),
        );
    }

    #[test]
    fn rejects_removing_an_absent_tile() {
        let inventory = inventory();
        let mut hand = Bingpai::new(&inventory);
        assert_eq!(
            hand.remove(TileKind::M5),
            Err(BingpaiError::TileNotPresent { kind: TileKind::M5 }),
        );
    }
}
