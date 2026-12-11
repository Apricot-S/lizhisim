// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use thiserror::Error;

use crate::{
    bingpai::Bingpai,
    player_count::PlayerCount,
    seat::Seat,
    tile::{TileCounts, TileKind},
    tile_inventory::TileInventory,
};

const WANGPAI_LEN: usize = 14;
const FIRST_BAOPAI_INDICATOR_FROM_END: usize = 5;
const BAOPAI_INDICATOR_STRIDE: usize = 2;
const BAOPAI_INDICATOR_COUNT: usize = 5;

#[derive(Debug, PartialEq, Eq, Error)]
pub enum BipaiError {
    #[error("the initial hands have already been dealt")]
    AlreadyDealt,
    #[error("the initial hands have not been dealt")]
    NotDealt,
    #[error("no baopai indicators remain to reveal")]
    BaopaiIndicatorsExhausted,
    #[error("no tiles remain in the live wall")]
    LiveWallExhausted,
    #[error("wall contains {actual} tiles, expected {expected}")]
    WrongLength { expected: usize, actual: usize },
    #[error("wall contains {actual} copies of {kind:?}, expected {expected}")]
    WrongTileCount {
        kind: TileKind,
        expected: u8,
        actual: u8,
    },
}

/// 壁牌: Operations shared by walls that supply tiles to a game.
pub trait Bipai<'a, P: PlayerCount> {
    /// Deals the initial hands in seat order starting with the current dealer
    /// and advances the live wall.
    fn qipai(&mut self) -> Result<P::Array<Bingpai<'a, P>>, BipaiError>;

    /// Reveals the next baopai indicator after the deal, without consuming a draw.
    fn reveal_baopai_indicator(&mut self) -> Result<TileKind, BipaiError>;

    /// The revealed baopai indicators in reveal order. Empty before the first reveal.
    fn baopai_indicators(&self) -> &[TileKind];

    /// The number of tiles remaining in the live wall.
    fn remaining(&self) -> usize;

    /// Draws one tile from the live wall for the given seat.
    fn zimo(&mut self, seat: Seat<P>) -> Result<TileKind, BipaiError>;
}

/// A wall that supplies tiles in a validated order supplied by the caller.
///
/// The last fourteen tiles are the dead wall. Baopai indicators start at the
/// fifth tile from the end and proceed toward the beginning at two-tile intervals.
#[derive(Debug)]
pub struct SequentialBipai<'a, P: PlayerCount> {
    tiles: &'a [TileKind],
    inventory: &'a TileInventory<P>,
    cursor: usize,
    remaining: usize,
    baopai_indicators: heapless::Vec<TileKind, BAOPAI_INDICATOR_COUNT>,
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
            remaining: tiles.len() - WANGPAI_LEN,
            baopai_indicators: heapless::Vec::new(),
        })
    }
}

impl<'a, P: PlayerCount> Bipai<'a, P> for SequentialBipai<'a, P> {
    fn qipai(&mut self) -> Result<P::Array<Bingpai<'a, P>>, BipaiError> {
        if self.cursor != 0 {
            return Err(BipaiError::AlreadyDealt);
        }

        const TILES_PER_BATCH: usize = 4;
        const BATCH_ROUNDS: usize = 3;
        let tiles_per_round = TILES_PER_BATCH * P::COUNT;
        let final_round_start = BATCH_ROUNDS * tiles_per_round;
        let hands = P::array_from_fn(|seat| {
            let mut hand = Bingpai::new(self.inventory);
            let offset = seat * TILES_PER_BATCH;
            for round in 0..BATCH_ROUNDS {
                let start = round * tiles_per_round + offset;
                for &tile in &self.tiles[start..start + TILES_PER_BATCH] {
                    hand.add(tile).expect("the wall matches the inventory");
                }
            }
            hand.add(self.tiles[final_round_start + seat])
                .expect("the wall matches the inventory");
            hand
        });
        let dealt = final_round_start + P::COUNT;
        self.cursor += dealt;
        self.remaining -= dealt;
        Ok(hands)
    }

    fn reveal_baopai_indicator(&mut self) -> Result<TileKind, BipaiError> {
        if self.cursor == 0 {
            return Err(BipaiError::NotDealt);
        }
        if self.baopai_indicators.is_full() {
            return Err(BipaiError::BaopaiIndicatorsExhausted);
        }
        let offset = FIRST_BAOPAI_INDICATOR_FROM_END
            + self.baopai_indicators.len() * BAOPAI_INDICATOR_STRIDE;
        let indicator = self.tiles[self.tiles.len() - offset];
        self.baopai_indicators
            .push(indicator)
            .expect("the indicator list has room for the next reveal");
        Ok(indicator)
    }

    fn baopai_indicators(&self) -> &[TileKind] {
        self.baopai_indicators.as_slice()
    }

    fn remaining(&self) -> usize {
        self.remaining
    }

    fn zimo(&mut self, _seat: Seat<P>) -> Result<TileKind, BipaiError> {
        if self.cursor == 0 {
            return Err(BipaiError::NotDealt);
        }
        if self.remaining == 0 {
            return Err(BipaiError::LiveWallExhausted);
        }

        let tile = self.tiles[self.cursor];
        self.cursor += 1;
        self.remaining -= 1;
        Ok(tile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player_count::{FourPlayer, ThreePlayer};

    fn wall() -> ([TileKind; 136], TileInventory<FourPlayer>) {
        let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
        let tiles = core::array::from_fn(|index| TileKind::BASE_KINDS[index / 4]);
        (tiles, TileInventory::new(counts).unwrap())
    }

    #[test]
    fn three_player_draws_leave_fourteen_tiles_in_the_dead_wall() {
        use TileKind::{M2, M3, M4, M5, M6, M7, M8};

        let counts = TileKind::ALL.map(|kind| {
            if kind.is_hong_baopai() || matches!(kind, M2 | M3 | M4 | M5 | M6 | M7 | M8) {
                0
            } else {
                4
            }
        });
        let inventory = TileInventory::<ThreePlayer>::new(counts).unwrap();
        let mut kinds = TileKind::ALL
            .into_iter()
            .flat_map(|kind| core::iter::repeat_n(kind, usize::from(inventory.count(kind))));
        let tiles: [_; 108] = core::array::from_fn(|_| kinds.next().unwrap());
        let mut wall = SequentialBipai::new(&tiles, &inventory).unwrap();
        wall.qipai().unwrap();
        let seat = Seat::from_index(0).unwrap();
        for _ in 0..55 {
            wall.zimo(seat).unwrap();
        }
        assert_eq!(wall.zimo(seat), Err(BipaiError::LiveWallExhausted));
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
    fn rejects_drawing_before_the_deal() {
        let (tiles, inventory) = wall();
        let mut wall = SequentialBipai::new(&tiles, &inventory).unwrap();
        let dealer = Seat::from_index(0).unwrap();
        assert_eq!(wall.zimo(dealer), Err(BipaiError::NotDealt));
    }

    #[test]
    fn draws_in_wall_order_immediately_after_the_deal() {
        let (tiles, inventory) = wall();
        let mut wall = SequentialBipai::new(&tiles, &inventory).unwrap();
        wall.qipai().unwrap();
        let dealer = Seat::from_index(0).unwrap();
        let drawn: [TileKind; 5] = core::array::from_fn(|_| wall.zimo(dealer).unwrap());
        assert_eq!(drawn, tiles[52..57]);
    }

    #[test]
    fn tracks_live_tiles_through_dealing_and_drawing() {
        let (tiles, inventory) = wall();
        let mut wall = SequentialBipai::new(&tiles, &inventory).unwrap();
        assert_eq!(wall.remaining(), 122);
        wall.qipai().unwrap();
        assert_eq!(wall.remaining(), 70);
        wall.reveal_baopai_indicator().unwrap();
        assert_eq!(wall.remaining(), 70);
        wall.zimo(Seat::from_index(0).unwrap()).unwrap();
        assert_eq!(wall.remaining(), 69);
    }

    #[test]
    fn rejects_drawing_from_the_dead_wall() {
        let (tiles, inventory) = wall();
        let mut wall = SequentialBipai::new(&tiles, &inventory).unwrap();
        wall.qipai().unwrap();
        let dealer = Seat::from_index(0).unwrap();
        for _ in 0..70 {
            wall.zimo(dealer).unwrap();
        }
        assert_eq!(wall.zimo(dealer), Err(BipaiError::LiveWallExhausted));
    }

    #[test]
    fn exposes_the_initial_indicator_after_explicit_reveal() {
        let (tiles, inventory) = wall();
        let mut bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        bipai.qipai().unwrap();

        assert_eq!(bipai.reveal_baopai_indicator(), Ok(tiles[131]));
        assert_eq!(bipai.baopai_indicators(), &[tiles[131]]);
    }

    #[test]
    fn dealing_does_not_reveal_an_indicator() {
        let (tiles, inventory) = wall();
        let mut bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        bipai.qipai().unwrap();

        assert!(bipai.baopai_indicators().is_empty());
    }

    #[test]
    fn appends_additional_indicators_in_wall_order() {
        let (mut tiles, inventory) = wall();
        let positions = [131, 129, 127, 125, 123];
        for (position, source) in positions.into_iter().zip([0, 4, 8, 12, 16]) {
            tiles.swap(position, source);
        }
        let mut bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        bipai.qipai().unwrap();

        for position in positions {
            assert_eq!(bipai.reveal_baopai_indicator(), Ok(tiles[position]));
        }
        assert_eq!(
            bipai.baopai_indicators(),
            &positions.map(|index| tiles[index])
        );
    }

    #[test]
    fn rejects_revealing_an_indicator_after_all_are_revealed() {
        let (tiles, inventory) = wall();
        let mut bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
        bipai.qipai().unwrap();
        for _ in 0..5 {
            bipai.reveal_baopai_indicator().unwrap();
        }

        assert_eq!(
            bipai.reveal_baopai_indicator(),
            Err(BipaiError::BaopaiIndicatorsExhausted)
        );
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
