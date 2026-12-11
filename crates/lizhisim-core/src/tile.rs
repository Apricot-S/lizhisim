// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
#[rustfmt::skip]
pub enum TileKind {
    // wanzi
    M1, M2, M3, M4, M5, M6, M7, M8, M9,
    // tongzi
    P1, P2, P3, P4, P5, P6, P7, P8, P9,
    // suozi
    S1, S2, S3, S4, S5, S6, S7, S8, S9,
    // zipai
    Z1, // dong
    Z2, // nan
    Z3, // xi
    Z4, // bei
    Z5, // bai
    Z6, // fa
    Z7, // zhong
    // hong_baopai
    M0, P0, S0,
}

/// Groups tiles into characters, circles, bamboo, and honors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileSuit {
    Wanzi,
    Tongzi,
    Suozi,
    Zipai,
}

impl TileKind {
    #[rustfmt::skip]
    pub const ALL: [Self; 37] = [
        // wanzi
        Self::M1, Self::M2, Self::M3, Self::M4, Self::M5,
        Self::M6, Self::M7, Self::M8, Self::M9,
        // tongzi
        Self::P1, Self::P2, Self::P3, Self::P4, Self::P5,
        Self::P6, Self::P7, Self::P8, Self::P9,
        // suozi
        Self::S1, Self::S2, Self::S3, Self::S4, Self::S5,
        Self::S6, Self::S7, Self::S8, Self::S9,
        // zipai
        Self::Z1, // dong
        Self::Z2, // nan
        Self::Z3, // xi
        Self::Z4, // bei
        Self::Z5, // bai
        Self::Z6, // fa
        Self::Z7, // zhong
        // hong_baopai
        Self::M0, Self::P0, Self::S0,
    ];

    /// All 34 non-red tile kinds in index order.
    pub const BASE_KINDS: [Self; 34] = *Self::ALL.first_chunk().unwrap();

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Returns the suit, treating red and ordinary fives alike.
    pub const fn suit(self) -> TileSuit {
        use TileKind::*;
        match self {
            M1 | M2 | M3 | M4 | M5 | M6 | M7 | M8 | M9 | M0 => TileSuit::Wanzi,
            P1 | P2 | P3 | P4 | P5 | P6 | P7 | P8 | P9 | P0 => TileSuit::Tongzi,
            S1 | S2 | S3 | S4 | S5 | S6 | S7 | S8 | S9 | S0 => TileSuit::Suozi,
            Z1 | Z2 | Z3 | Z4 | Z5 | Z6 | Z7 => TileSuit::Zipai,
        }
    }

    /// Whether this is a suited tile, including a red five.
    pub const fn is_shupai(self) -> bool {
        !self.is_zipai()
    }

    /// Whether this is a honor tile.
    pub const fn is_zipai(self) -> bool {
        matches!(self.suit(), TileSuit::Zipai)
    }

    pub const fn is_hong_baopai(self) -> bool {
        matches!(self, Self::M0 | Self::P0 | Self::S0)
    }

    /// Shifts a numbered tile by rank within its suit, returning an ordinary tile.
    /// Returns None for honors or when the target rank falls outside 1 through 9.
    pub fn offset(self, ranks: isize) -> Option<Self> {
        if self.is_zipai() {
            return None;
        }
        let target = self.to_base_kind().index().checked_add_signed(ranks)?;
        let candidate = *Self::BASE_KINDS.get(target)?;
        (candidate.suit() == self.suit()).then_some(candidate)
    }

    /// Converts a red five to its regular counterpart, leaving other kinds unchanged.
    pub const fn to_base_kind(self) -> Self {
        match self {
            Self::M0 => Self::M5,
            Self::P0 => Self::P5,
            Self::S0 => Self::S5,
            _ => self,
        }
    }

    /// Converts a regular five to its red counterpart, leaving other kinds unchanged.
    pub const fn to_hong_baopai(self) -> Self {
        match self {
            Self::M5 => Self::M0,
            Self::P5 => Self::P0,
            Self::S5 => Self::S0,
            _ => self,
        }
    }
}

/// Counts indexed by [`TileKind::index`].
pub type TileCounts = [u8; TileKind::ALL.len()];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[rustfmt::skip]
    fn tile_kind_orders_base_kinds_before_red_kinds() {
        assert_eq!(TileKind::ALL, [
            TileKind::M1, TileKind::M2, TileKind::M3, TileKind::M4, TileKind::M5,
            TileKind::M6, TileKind::M7, TileKind::M8, TileKind::M9,
            TileKind::P1, TileKind::P2, TileKind::P3, TileKind::P4, TileKind::P5,
            TileKind::P6, TileKind::P7, TileKind::P8, TileKind::P9,
            TileKind::S1, TileKind::S2, TileKind::S3, TileKind::S4, TileKind::S5,
            TileKind::S6, TileKind::S7, TileKind::S8, TileKind::S9,
            TileKind::Z1, TileKind::Z2, TileKind::Z3, TileKind::Z4,
            TileKind::Z5, TileKind::Z6, TileKind::Z7,
            TileKind::M0, TileKind::P0, TileKind::S0,
        ]);
    }

    #[test]
    fn offsets_stay_within_one_numbered_suit() {
        use TileKind::*;
        assert_eq!(P0.offset(-1), Some(P4));
        assert_eq!(P0.offset(0), Some(P5));
        assert_eq!(P4.offset(1), Some(P5));
        assert_eq!(M9.offset(1), None);
        assert_eq!(P1.offset(-1), None);
        assert_eq!(S9.offset(1), None);
        assert_eq!(Z1.offset(0), None);
        assert_eq!(S1.offset(isize::MIN), None);
        assert_eq!(S9.offset(isize::MAX), None);
    }

    #[test]
    fn suit_groups_all_tiles_including_red_fives() {
        use TileKind::*;
        let groups: [(TileSuit, &[TileKind]); 4] = [
            (TileSuit::Wanzi, &[M1, M2, M3, M4, M5, M6, M7, M8, M9, M0]),
            (TileSuit::Tongzi, &[P1, P2, P3, P4, P5, P6, P7, P8, P9, P0]),
            (TileSuit::Suozi, &[S1, S2, S3, S4, S5, S6, S7, S8, S9, S0]),
            (TileSuit::Zipai, &[Z1, Z2, Z3, Z4, Z5, Z6, Z7]),
        ];
        for (suit, tiles) in groups {
            for tile in tiles {
                assert_eq!(tile.suit(), suit, "{tile:?}");
            }
        }
    }

    #[test]
    fn classifies_all_tiles_as_shupai_or_zipai() {
        use TileKind::*;
        for kind in TileKind::ALL {
            let honor = [Z1, Z2, Z3, Z4, Z5, Z6, Z7].contains(&kind);
            assert_eq!(kind.is_shupai(), !honor, "{kind:?}");
            assert_eq!(kind.is_zipai(), honor, "{kind:?}");
        }
    }

    #[test]
    fn zero_numbered_suit_kinds_are_hong_baopai() {
        assert_eq!(
            [TileKind::M0, TileKind::P0, TileKind::S0].map(TileKind::is_hong_baopai),
            [true; 3],
        );
    }

    #[test]
    fn base_kinds_are_not_hong_baopai() {
        assert!(
            TileKind::BASE_KINDS
                .iter()
                .copied()
                .all(|tile_kind| !tile_kind.is_hong_baopai())
        );
    }

    #[test]
    fn to_base_kind_converts_only_red_fives() {
        use TileKind::*;

        const CONVERTED: [TileKind; 3] = [M0.to_base_kind(), P0.to_base_kind(), S0.to_base_kind()];
        assert_eq!(CONVERTED, [M5, P5, S5]);

        for kind in TileKind::ALL {
            if !matches!(kind, M0 | P0 | S0) {
                assert_eq!(kind.to_base_kind(), kind, "input: {kind:?}");
            }
        }
    }

    #[test]
    fn to_hong_baopai_converts_only_regular_fives() {
        use TileKind::*;

        const CONVERTED: [TileKind; 3] = [
            M5.to_hong_baopai(),
            P5.to_hong_baopai(),
            S5.to_hong_baopai(),
        ];
        assert_eq!(CONVERTED, [M0, P0, S0]);

        for kind in TileKind::ALL {
            if !matches!(kind, M5 | P5 | S5) {
                assert_eq!(kind.to_hong_baopai(), kind, "input: {kind:?}");
            }
        }
    }
}
