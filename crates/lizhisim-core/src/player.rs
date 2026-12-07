// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use crate::{Bingpai, PlayerCount, TileKind};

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
}

#[cfg(test)]
mod tests {
    use crate::{Bingpai, FourPlayer, Player, TileInventory, TileKind};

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
}
