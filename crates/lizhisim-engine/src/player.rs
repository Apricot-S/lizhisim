// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use lizhisim_rules::{RuleSet, Shiti};
use thiserror::Error;

use lizhisim_core::{
    action::{Chi, Dapai, Peng},
    bingpai::{Bingpai, BingpaiError},
    fulu::Fulu,
    he::{He, Sipai},
    player_count::{PlayerCount, ThreePlayer},
    seat::Seat,
    tile::TileKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PlayerError {
    #[error("the player already holds a drawn tile")]
    AlreadyHasZimopai,
    #[error("the player does not hold {kind:?} as the drawn tile")]
    ZimopaiMismatch { kind: TileKind },
    #[error("shiti forbids discarding {kind:?} immediately after a call")]
    ShitiForbidden { kind: TileKind },
    #[error("the player's river is full")]
    HeFull,
    #[error("the selected meld is not a legal candidate for {tile:?}")]
    InvalidFuluCandidate { tile: TileKind },
    #[error(transparent)]
    Bingpai(#[from] BingpaiError),
}

/// Returns the tile an offset away within the same numbered suit.
fn offset_tile(tile: TileKind, offset: isize) -> Option<TileKind> {
    if tile.is_zipai() {
        return None;
    }
    let index = tile.to_base_kind().index();
    let target = index.checked_add_signed(offset)?;
    let candidate = *TileKind::BASE_KINDS.get(target)?;
    (candidate.suit() == tile.suit()).then_some(candidate)
}

fn forbidden_tiles(
    shiti: Shiti,
    tile: TileKind,
    suji: Option<TileKind>,
) -> heapless::Vec<TileKind, 2> {
    let same = tile.to_base_kind();
    match (shiti, suji) {
        (Shiti::Allow, _) => heapless::Vec::new(),
        (Shiti::ForbidSameTileAndSuji, Some(other)) => heapless::Vec::from_array([same, other]),
        _ => heapless::Vec::from_array([same]),
    }
}

fn chi_forbidden<P: PlayerCount>(shiti: Shiti, chi: Chi<P>) -> heapless::Vec<TileKind, 2> {
    let tile = chi.tile.to_base_kind();
    let [low, high] = chi.consumed.map(TileKind::to_base_kind);
    let suji = if tile < low {
        offset_tile(tile, 3)
    } else if tile > high {
        offset_tile(tile, -3)
    } else {
        None
    };
    forbidden_tiles(shiti, tile, suji)
}

/// One seat's tiles during a round.
#[derive(Debug)]
pub struct Player<'a, 'rules, P: PlayerCount> {
    rules: &'rules RuleSet<P>,
    bingpai: Bingpai<'a, P>,
    zimopai: Option<TileKind>,
    fulu: heapless::Vec<Fulu<P>, 4>,
    he: He<P>,
    forbidden_discards: heapless::Vec<TileKind, 2>,
}

impl<'a, 'rules, P: PlayerCount> Player<'a, 'rules, P> {
    /// Creates a player from the hand supplied by the deal.
    pub const fn new(rules: &'rules RuleSet<P>, bingpai: Bingpai<'a, P>) -> Self {
        Self {
            rules,
            bingpai,
            zimopai: None,
            fulu: heapless::Vec::new(),
            he: He::new(),
            forbidden_discards: heapless::Vec::new(),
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

    /// The player's melds in declaration order.
    pub fn fulu(&self) -> &[Fulu<P>] {
        &self.fulu
    }

    /// The player's discards in chronological order.
    pub fn he(&self) -> &[Sipai<P>] {
        self.he.as_slice()
    }

    /// Lists one hand discard per tile kind, followed by the drawn-tile discard if present.
    /// The caller determines whether the player may discard.
    pub fn dapai_candidates(&self) -> impl Iterator<Item = Dapai> {
        TileKind::ALL
            .into_iter()
            .filter(move |&kind| self.bingpai.count(kind) > 0)
            .map(Dapai::Shouqie)
            .chain(self.zimopai.map(Dapai::Moqie))
            .filter(|&discard| self.check_shiti(discard).is_ok())
    }

    /// Lists sequences that leave at least one legal discard after consuming the pair.
    pub fn chi_candidates(&self, from: Seat<P>, tile: TileKind) -> impl Iterator<Item = Chi<P>> {
        let mut candidates = heapless::Vec::<_, 5>::new();
        if P::COUNT == ThreePlayer::COUNT || self.fulu.is_full() {
            return candidates.into_iter();
        }
        for [a, b] in [[-2, -1], [-1, 1], [1, 2]] {
            let (Some(low), Some(high)) = (offset_tile(tile, a), offset_tile(tile, b)) else {
                continue;
            };
            let variants = |kind: TileKind| {
                let red = kind.to_hong_baopai();
                core::iter::once(kind)
                    .chain((red != kind).then_some(red))
                    .filter(|&k| self.bingpai.count(k) > 0)
            };
            for first in variants(low) {
                for second in variants(high) {
                    let chi = Chi {
                        from,
                        tile,
                        consumed: [first, second],
                    };
                    let forbidden = chi_forbidden(self.rules.shiti(), chi);
                    if TileKind::ALL.into_iter().any(|k| {
                        self.bingpai.count(k) > u8::from(chi.consumed.contains(&k))
                            && !forbidden.contains(&k.to_base_kind())
                    }) {
                        candidates
                            .push(chi)
                            .unwrap_or_else(|_| unreachable!("at most six chi candidates"));
                    }
                }
            }
        }
        candidates.into_iter()
    }

    /// Lists the distinct triplets that can claim the given seat's discard.
    pub fn peng_candidates(&self, from: Seat<P>, tile: TileKind) -> impl Iterator<Item = Peng<P>> {
        use TileKind::*;
        if self.fulu.is_full() {
            return [None; 3].into_iter().flatten();
        }

        let (ordinary, red) = match tile {
            M0 | M5 => (M5, Some(M0)),
            P0 | P5 => (P5, Some(P0)),
            S0 | S5 => (S5, Some(S0)),
            _ => (tile, None),
        };
        let count = self.bingpai.count(ordinary);
        let red_count = red.map_or(0, |r| self.bingpai.count(r));
        [
            (count >= 2).then_some([ordinary; 2]),
            red.filter(|_| count >= 1 && red_count >= 1)
                .map(|r| [ordinary, r]),
            red.filter(|_| red_count >= 2).map(|r| [r; 2]),
        ]
        .map(|pair| {
            pair.map(|consumed| Peng {
                from,
                tile,
                consumed,
            })
        })
        .into_iter()
        .flatten()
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
    /// Returns an error without changing the player's tiles if the discard
    /// cannot be applied. The caller determines whether the player may discard.
    pub fn dapai(&mut self, discard: Dapai) -> Result<(), PlayerError> {
        self.check_shiti(discard)?;
        if self.he.is_full() {
            return Err(PlayerError::HeFull);
        }

        let (kind, is_moqie) = match discard {
            Dapai::Moqie(kind) => {
                if self.zimopai != Some(kind) {
                    return Err(PlayerError::ZimopaiMismatch { kind });
                }
                (kind, true)
            }
            Dapai::Shouqie(kind) => {
                self.bingpai.remove(kind)?;
                if let Some(drawn) = self.zimopai
                    && let Err(error) = self.bingpai.add(drawn)
                {
                    self.bingpai
                        .add(kind)
                        .expect("the discarded tile was just removed");
                    return Err(error.into());
                }
                (kind, false)
            }
        };

        self.he
            .push(Sipai {
                kind,
                is_moqie,
                called_by: None,
            })
            .unwrap_or_else(|_| unreachable!("the river has room for the discard"));

        self.zimopai = None;
        self.forbidden_discards.clear();
        Ok(())
    }

    /// Forms a sequence and restricts the immediate discard.
    pub fn chi(&mut self, chi: Chi<P>) -> Result<(), PlayerError> {
        if !self
            .chi_candidates(chi.from, chi.tile)
            .any(|c| c.consumed == chi.consumed)
        {
            return Err(PlayerError::InvalidFuluCandidate { tile: chi.tile });
        }
        for tile in chi.consumed {
            self.bingpai.remove(tile)?;
        }
        self.fulu
            .push(Fulu::Chi(chi))
            .unwrap_or_else(|_| unreachable!("checked meld capacity"));
        self.forbidden_discards = chi_forbidden(self.rules.shiti(), chi);
        Ok(())
    }

    /// Forms a triplet with the selected concealed pair.
    pub fn peng(&mut self, peng: Peng<P>) -> Result<(), PlayerError> {
        if !self
            .peng_candidates(peng.from, peng.tile)
            .any(|candidate| candidate.consumed == peng.consumed)
        {
            return Err(PlayerError::InvalidFuluCandidate { tile: peng.tile });
        }
        for tile in peng.consumed {
            self.bingpai.remove(tile)?;
        }
        self.fulu
            .push(Fulu::Peng(peng))
            .unwrap_or_else(|_| unreachable!("checked triplet capacity"));
        self.forbidden_discards = forbidden_tiles(self.rules.shiti(), peng.tile, None);
        Ok(())
    }

    /// Records the caller of the most recent discard.
    pub fn mark_last_discard_called(&mut self, seat: Seat<P>) {
        self.he.mark_last_discard_called(seat);
    }

    fn check_shiti(&self, discard: Dapai) -> Result<(), PlayerError> {
        let (Dapai::Shouqie(kind) | Dapai::Moqie(kind)) = discard;
        if self.forbidden_discards.contains(&kind.to_base_kind()) {
            return Err(PlayerError::ShitiForbidden { kind });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lizhisim_core::{player_count::FourPlayer, tile_inventory::TileInventory};

    const RULES: RuleSet<FourPlayer> = RuleSet::new(true);

    fn inventory() -> TileInventory<FourPlayer> {
        TileInventory::new(TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 }))
            .unwrap()
    }

    fn dealt_hand(inventory: &TileInventory<FourPlayer>) -> Bingpai<'_, FourPlayer> {
        let mut hand = Bingpai::new(inventory);
        for kind in TileKind::BASE_KINDS.into_iter().take(13) {
            hand.add(kind).unwrap();
        }
        hand
    }

    #[test]
    fn chi_keeps_red_consumption_distinct_and_forbids_both_fives_on_suji() {
        use TileKind::{M0, M2, M3, M4, M5, M6, Z1};
        let mut counts = TileKind::ALL.map(|k| if k.is_hong_baopai() { 0 } else { 4 });
        counts[M0.index()] = 1;
        counts[M5.index()] = 3;
        let inventory = TileInventory::<FourPlayer>::new(counts).unwrap();
        let rules = RULES.with_shiti(Shiti::ForbidSameTileAndSuji);
        let from = Seat::from_index(0).unwrap();
        let mut hand = Bingpai::new(&inventory);
        for k in [M3, M4, M0, M5, Z1] {
            hand.add(k).unwrap();
        }
        let mut player = Player::new(&rules, hand);
        assert!(
            player
                .chi_candidates(from, M6)
                .map(|c| c.consumed)
                .eq([[M4, M5], [M4, M0]])
        );
        player
            .chi(Chi {
                from,
                tile: M2,
                consumed: [M3, M4],
            })
            .unwrap();
        assert!(player.dapai_candidates().eq([Dapai::Shouqie(Z1)]));
    }

    #[test]
    fn three_player_chi_is_unavailable_even_with_a_sequence_and_a_discard() {
        use TileKind::{M2, M8, P1, P2, P3, Z1};
        use lizhisim_core::player_count::ThreePlayer;

        let counts = TileKind::ALL.map(|k| {
            if k.is_hong_baopai() || (M2..=M8).contains(&k) {
                0
            } else {
                4
            }
        });
        let inventory = TileInventory::<ThreePlayer>::new(counts).unwrap();
        let rules = RuleSet::new(true);
        let mut hand = Bingpai::new(&inventory);
        for k in [P2, P3, Z1, Z1] {
            hand.add(k).unwrap();
        }
        let mut player = Player::new(&rules, hand);
        let from = Seat::from_index(0).unwrap();
        let chi = Chi {
            from,
            tile: P1,
            consumed: [P2, P3],
        };
        assert!(player.chi_candidates(from, P1).next().is_none());
        assert_eq!(
            player.chi(chi),
            Err(PlayerError::InvalidFuluCandidate { tile: P1 })
        );
    }

    #[test]
    fn chi_candidates_and_discards_follow_the_same_shiti_rule() {
        use TileKind::{P1, P2, P3, P4, Z1};
        let inventory = inventory();
        let from = Seat::from_index(0).unwrap();
        for shiti in [
            Shiti::Allow,
            Shiti::ForbidSameTile,
            Shiti::ForbidSameTileAndSuji,
        ] {
            let rules = RULES.with_shiti(shiti);
            for (tile, consumed, remaining, permitted) in [
                (P2, [P1, P3], P2, shiti == Shiti::Allow),
                (P4, [P2, P3], P1, shiti != Shiti::ForbidSameTileAndSuji),
                (P1, [P2, P3], P4, shiti != Shiti::ForbidSameTileAndSuji),
            ] {
                let chi = Chi {
                    from,
                    tile,
                    consumed,
                };
                for extra_discard in [false, true] {
                    let mut hand = Bingpai::new(&inventory);
                    for k in consumed.into_iter().chain([remaining, remaining]) {
                        hand.add(k).unwrap();
                    }
                    if extra_discard {
                        hand.add(Z1).unwrap();
                    }
                    let mut player = Player::new(&rules, hand);
                    let offered = player.chi_candidates(from, tile).any(|c| c == chi);
                    assert_eq!(offered, permitted || extra_discard);
                    if !offered {
                        assert_eq!(
                            player.chi(chi),
                            Err(PlayerError::InvalidFuluCandidate { tile })
                        );
                        continue;
                    }
                    player.chi(chi).unwrap();
                    assert_eq!(player.fulu(), &[Fulu::Chi(chi)]);
                    let discard = Dapai::Shouqie(remaining);
                    assert_eq!(player.dapai_candidates().any(|d| d == discard), permitted);
                    if !permitted {
                        assert_eq!(
                            player.dapai(discard),
                            Err(PlayerError::ShitiForbidden { kind: remaining })
                        );
                        player.dapai(Dapai::Shouqie(Z1)).unwrap();
                        player.zimo(Z1).unwrap();
                    }
                    player.dapai(discard).unwrap();
                }
            }
        }
    }

    #[test]
    fn peng_shiti_applies_only_to_the_immediate_discard() {
        use TileKind::{M0, M2, M5};
        let mut counts = TileKind::ALL.map(|k| if k.is_hong_baopai() { 0 } else { 4 });
        counts[M0.index()] = 1;
        counts[M5.index()] = 3;
        let inventory = TileInventory::<FourPlayer>::new(counts).unwrap();
        for (claimed, remaining, consumed) in
            [(M0, M5, [M5; 2]), (M5, M0, [M5; 2]), (M5, M5, [M5, M0])]
        {
            for shiti in [
                Shiti::Allow,
                Shiti::ForbidSameTile,
                Shiti::ForbidSameTileAndSuji,
            ] {
                let mut hand = Bingpai::new(&inventory);
                for tile in [consumed[0], consumed[1], remaining, M2] {
                    hand.add(tile).unwrap();
                }
                let rules = RULES.with_shiti(shiti);
                let mut player = Player::new(&rules, hand);
                player
                    .peng(Peng {
                        from: Seat::from_index(0).unwrap(),
                        tile: claimed,
                        consumed,
                    })
                    .unwrap();

                let discard = Dapai::Shouqie(remaining);
                assert_eq!(
                    player.dapai_candidates().any(|d| d == discard),
                    shiti == Shiti::Allow
                );
                if shiti != Shiti::Allow {
                    assert_eq!(
                        player.dapai(discard),
                        Err(PlayerError::ShitiForbidden { kind: remaining })
                    );
                    // A pon never forbids the suji tile, even in the strictest mode.
                    assert!(player.dapai_candidates().any(|d| d == Dapai::Shouqie(M2)));
                    player.dapai(Dapai::Shouqie(M2)).unwrap();
                    player.zimo(TileKind::P1).unwrap();
                    assert!(player.dapai_candidates().any(|d| d == discard));
                }
                player.dapai(discard).unwrap();
            }
        }
    }

    #[test]
    fn retains_the_dealt_hand() {
        let inventory = inventory();
        let hand = dealt_hand(&inventory);
        let expected = *hand.counts();
        assert_eq!(Player::new(&RULES, hand).bingpai().counts(), &expected);
    }

    #[test]
    fn starts_without_a_drawn_tile() {
        let inventory = inventory();
        assert_eq!(Player::new(&RULES, dealt_hand(&inventory)).zimopai(), None);
    }

    #[test]
    fn stores_the_drawn_tile() {
        let inventory = inventory();
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        assert_eq!(player.zimopai(), Some(TileKind::M1));
    }

    #[test]
    fn rejects_a_second_draw() {
        let inventory = inventory();
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        assert_eq!(
            player.zimo(TileKind::M2),
            Err(PlayerError::AlreadyHasZimopai)
        );
    }

    #[test]
    fn retains_the_first_drawn_tile_after_a_second_draw_fails() {
        let inventory = inventory();
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        let _ = player.zimo(TileKind::M2);
        assert_eq!(player.zimopai(), Some(TileKind::M1));
    }

    #[test]
    fn lists_one_shouqie_candidate_per_tile_kind() {
        use TileKind::{M1, P2};

        let inventory = inventory();
        let mut hand = Bingpai::new(&inventory);
        for kind in [M1, M1, P2] {
            hand.add(kind).unwrap();
        }
        let player = Player::new(&RULES, hand);

        assert!(
            player
                .dapai_candidates()
                .eq([Dapai::Shouqie(M1), Dapai::Shouqie(P2)])
        );
    }

    #[test]
    fn appends_moqie_after_shouqie_candidates() {
        use TileKind::{M1, P2};

        let inventory = inventory();
        let mut hand = Bingpai::new(&inventory);
        hand.add(M1).unwrap();
        hand.add(P2).unwrap();
        let mut player = Player::new(&RULES, hand);
        player.zimo(M1).unwrap();

        assert!(player.dapai_candidates().eq([
            Dapai::Shouqie(M1),
            Dapai::Shouqie(P2),
            Dapai::Moqie(M1),
        ]));
    }

    #[test]
    fn folds_the_drawn_tile_into_the_hand_after_shouqie() {
        let inventory = inventory();
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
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
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        player.dapai(Dapai::Moqie(TileKind::M1)).unwrap();
        assert_eq!(player.zimopai(), None);
    }

    #[test]
    fn rejects_moqie_of_a_different_tile() {
        let inventory = inventory();
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        assert_eq!(
            player.dapai(Dapai::Moqie(TileKind::M2)),
            Err(PlayerError::ZimopaiMismatch { kind: TileKind::M2 })
        );
    }

    #[test]
    fn records_a_moqie_in_the_river() {
        let inventory = inventory();
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
        player.zimo(TileKind::M1).unwrap();
        player.dapai(Dapai::Moqie(TileKind::M1)).unwrap();
        assert_eq!(
            player.he(),
            &[Sipai {
                kind: TileKind::M1,
                is_moqie: true,
                called_by: None,
            }]
        );
    }

    #[test]
    fn leaves_the_river_empty_after_an_invalid_discard() {
        let inventory = inventory();
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
        player.dapai(Dapai::Moqie(TileKind::M1)).unwrap_err();
        assert!(player.he().is_empty());
    }

    #[test]
    fn rejects_the_twenty_eighth_discard() {
        let inventory = inventory();
        let mut player = Player::new(&RULES, dealt_hand(&inventory));
        for _ in 0..27 {
            player.zimo(TileKind::M1).unwrap();
            player.dapai(Dapai::Moqie(TileKind::M1)).unwrap();
        }
        player.zimo(TileKind::M1).unwrap();
        assert_eq!(
            player.dapai(Dapai::Moqie(TileKind::M1)),
            Err(PlayerError::HeFull)
        );
    }
}
