// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use core::marker::PhantomData;

use thiserror::Error;

use crate::{FourPlayer, PlayerCount, ThreePlayer, TileKind};

const THREE_PLAYER_EXCLUDED_TILES: &[TileKind] = &[
    TileKind::M2,
    TileKind::M3,
    TileKind::M4,
    TileKind::M5,
    TileKind::M6,
    TileKind::M7,
    TileKind::M8,
];

/// The number of copies of each tile kind used in a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileInventory<P: PlayerCount> {
    counts: [u8; TileKind::ALL.len()],
    players: PhantomData<fn() -> P>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TileInventoryError {
    #[error("tile kind {kind:?} is excluded for this player count")]
    ExcludedTile { kind: TileKind },
    #[error("tile kind {kind:?} has {count} copies, exceeding the limit of four")]
    TooManyCopies { kind: TileKind, count: u16 },
    #[error("expected {expected} tiles, got {actual}")]
    WrongTotal { expected: usize, actual: usize },
}

impl<P: PlayerCount> TileInventory<P> {
    /// Validates counts in the order of [`TileKind::ALL`] for the specified player count.
    ///
    /// ```
    /// use lizhisim_core::{PlayerCount, TileInventory, TileInventoryError, TileKind};
    ///
    /// fn inventory<P: PlayerCount>(
    ///     counts: [u8; TileKind::ALL.len()],
    /// ) -> Result<TileInventory<P>, TileInventoryError> {
    ///     TileInventory::<P>::new(counts)
    /// }
    /// ```
    pub fn new(counts: [u8; TileKind::ALL.len()]) -> Result<Self, TileInventoryError> {
        let (expected, excluded) = match P::COUNT {
            FourPlayer::COUNT => (136, &[][..]),
            ThreePlayer::COUNT => (108, THREE_PLAYER_EXCLUDED_TILES),
            _ => unreachable!("PlayerCount is sealed to four and three players"),
        };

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
            if count != 0 && excluded.contains(&kind) {
                return Err(TileInventoryError::ExcludedTile { kind });
            }
            if count > 4 {
                return Err(TileInventoryError::TooManyCopies { kind, count });
            }
        }

        let actual = counts.iter().copied().map(usize::from).sum();
        if actual != expected {
            return Err(TileInventoryError::WrongTotal { expected, actual });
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

    fn four_player_counts() -> [u8; TileKind::ALL.len()] {
        TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 })
    }

    fn three_player_counts() -> [u8; TileKind::ALL.len()] {
        let mut counts = four_player_counts();
        for kind in [
            TileKind::M2,
            TileKind::M3,
            TileKind::M4,
            TileKind::M5,
            TileKind::M6,
            TileKind::M7,
            TileKind::M8,
        ] {
            counts[kind.index()] = 0;
        }
        counts
    }

    #[test]
    fn accepts_four_player_wall() {
        assert!(TileInventory::<FourPlayer>::new(four_player_counts()).is_ok());
    }

    #[test]
    fn accepts_three_player_wall() {
        assert!(TileInventory::<ThreePlayer>::new(three_player_counts()).is_ok());
    }

    #[test]
    fn rejects_wrong_total_for_four_players() {
        assert_eq!(
            TileInventory::<FourPlayer>::new(three_player_counts()),
            Err(TileInventoryError::WrongTotal {
                expected: 136,
                actual: 108
            }),
        );
    }

    #[test]
    fn rejects_red_five_manzu_for_three_players() {
        let mut counts = three_player_counts();
        counts[TileKind::M1.index()] -= 1;
        counts[TileKind::M0.index()] = 1;
        assert_eq!(
            TileInventory::<ThreePlayer>::new(counts),
            Err(TileInventoryError::ExcludedTile { kind: TileKind::M5 }),
        );
    }
}
