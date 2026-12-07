// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use thiserror::Error;

use crate::{Bingpai, BingpaiError, PlayerCount, TileKind};

/// A discard from the hand or of the tile just drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dapai {
    Moqie(TileKind),
    Shouqie(TileKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PlayerError {
    #[error("the player already holds a drawn tile")]
    AlreadyHasZimopai,
    #[error("the player does not hold {kind:?} as the drawn tile")]
    ZimopaiMismatch { kind: TileKind },
    #[error(transparent)]
    Bingpai(#[from] BingpaiError),
}

/// One seat's tiles during a round.
#[derive(Debug)]
pub struct Player<'a, P: PlayerCount> {
    bingpai: Bingpai<'a, P>,
    zimopai: Option<TileKind>,
}

impl<'a, P: PlayerCount> Player<'a, P> {
    /// Creates a player from the hand supplied by the deal.
    pub const fn new(bingpai: Bingpai<'a, P>) -> Self {
        Self {
            bingpai,
            zimopai: None,
        }
    }

    /// The concealed hand, excluding the drawn tile.
    pub const fn bingpai(&self) -> &Bingpai<'a, P> {
        &self.bingpai
    }

    /// The separately held drawn tile, if any.
    pub const fn zimopai(&self) -> Option<TileKind> {
        self.zimopai
    }

    /// Stores a tile drawn from the wall separately from the concealed hand.
    ///
    /// Returns an error if a drawn tile is already held.
    pub fn zimo(&mut self, tile: TileKind) -> Result<(), PlayerError> {
        if self.zimopai.is_some() {
            return Err(PlayerError::AlreadyHasZimopai);
        }
        self.zimopai = Some(tile);
        Ok(())
    }

    /// Discards a tile and folds any retained drawn tile into the concealed hand.
    ///
    /// Returns an error without changing the hand or drawn tile if the discard
    /// cannot be applied. The caller determines whether the player may discard.
    pub fn dapai(&mut self, discard: Dapai) -> Result<(), PlayerError> {
        match discard {
            Dapai::Moqie(kind) => {
                if self.zimopai != Some(kind) {
                    return Err(PlayerError::ZimopaiMismatch { kind });
                }
            }
            Dapai::Shouqie(kind) => {
                if self.bingpai.count(kind) == 0 {
                    return Err(BingpaiError::TileNotPresent { kind }.into());
                }
                // Exchanging identical tiles leaves the counts unchanged.
                if self.zimopai != Some(kind) {
                    if let Some(drawn) = self.zimopai {
                        self.bingpai.add(drawn)?;
                    }
                    self.bingpai.remove(kind)?;
                }
            }
        }
        self.zimopai = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Bingpai, Dapai, FourPlayer, Player, PlayerError, TileInventory, TileKind};

    fn inventory() -> TileInventory<FourPlayer> {
        TileInventory::new(TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 }))
            .unwrap()
    }

    fn dealt_hand(inventory: &TileInventory<FourPlayer>) -> Bingpai<'_, FourPlayer> {
        let mut hand = Bingpai::new(inventory);
        for kind in TileKind::ALL
            .into_iter()
            .filter(|k| !k.is_hong_baopai())
            .take(13)
        {
            hand.add(kind).unwrap();
        }
        hand
    }

    #[test]
    fn retains_the_dealt_hand() {
        let inventory = inventory();
        let hand = dealt_hand(&inventory);
        let expected = *hand.counts();
        assert_eq!(Player::new(hand).bingpai().counts(), &expected);
    }

    #[test]
    fn starts_without_a_drawn_tile() {
        let inventory = inventory();
        assert_eq!(Player::new(dealt_hand(&inventory)).zimopai(), None);
    }

    #[test]
    fn stores_the_drawn_tile() {
        let inventory = inventory();
        let mut player = Player::new(dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        assert_eq!(player.zimopai(), Some(TileKind::M1));
    }

    #[test]
    fn rejects_a_second_draw() {
        let inventory = inventory();
        let mut player = Player::new(dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        assert_eq!(
            player.zimo(TileKind::M2),
            Err(PlayerError::AlreadyHasZimopai)
        );
    }

    #[test]
    fn retains_the_first_drawn_tile_after_a_second_draw_fails() {
        let inventory = inventory();
        let mut player = Player::new(dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        let _ = player.zimo(TileKind::M2);
        assert_eq!(player.zimopai(), Some(TileKind::M1));
    }

    #[test]
    fn folds_the_drawn_tile_into_the_hand_after_shouqie() {
        let inventory = inventory();
        let mut player = Player::new(dealt_hand(&inventory));
        let mut expected = *player.bingpai().counts();
        expected[TileKind::M1.index()] -= 1;
        expected[TileKind::M2.index()] += 1;
        player.zimo(TileKind::M2).unwrap();
        player.dapai(Dapai::Shouqie(TileKind::M1)).unwrap();
        assert_eq!(player.bingpai().counts(), &expected);
    }

    #[test]
    fn clears_the_drawn_tile_after_moqie() {
        let inventory = inventory();
        let mut player = Player::new(dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        player.dapai(Dapai::Moqie(TileKind::M1)).unwrap();
        assert_eq!(player.zimopai(), None);
    }

    #[test]
    fn rejects_moqie_of_a_different_tile() {
        let inventory = inventory();
        let mut player = Player::new(dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        assert_eq!(
            player.dapai(Dapai::Moqie(TileKind::M2)),
            Err(PlayerError::ZimopaiMismatch { kind: TileKind::M2 })
        );
    }
}
