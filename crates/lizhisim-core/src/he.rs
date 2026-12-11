// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use crate::{player_count::PlayerCount, seat::Seat, tile::TileKind};

const HE_CAPACITY: usize = 27;

/// 死牌: A discarded tile in a player's river.
#[derive(Debug, PartialEq, Eq)]
pub struct Sipai<P: PlayerCount> {
    pub kind: TileKind,
    pub is_moqie: bool,
    /// The seat that called this discard, if any.
    pub called_by: Option<Seat<P>>,
}

impl<P: PlayerCount> Copy for Sipai<P> {}

impl<P: PlayerCount> Clone for Sipai<P> {
    fn clone(&self) -> Self {
        *self
    }
}

/// 河: A player's discards in chronological order.
#[derive(Debug)]
pub struct He<P: PlayerCount> {
    discards: heapless::Vec<Sipai<P>, HE_CAPACITY>,
}

impl<P: PlayerCount> Default for He<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P: PlayerCount> He<P> {
    pub const fn new() -> Self {
        Self {
            discards: heapless::Vec::new(),
        }
    }

    pub fn is_full(&self) -> bool {
        self.discards.is_full()
    }

    /// Returns the discards in chronological order.
    pub fn as_slice(&self) -> &[Sipai<P>] {
        &self.discards
    }

    /// Appends a discard, returning it if the river is full.
    pub fn push(&mut self, discard: Sipai<P>) -> Result<(), Sipai<P>> {
        self.discards.push(discard)
    }

    /// Records the caller of the most recent discard.
    ///
    /// # Panics
    ///
    /// Panics if the river is empty.
    pub fn mark_last_discard_called(&mut self, seat: Seat<P>) {
        self.discards
            .last_mut()
            .expect("a claim follows a discard")
            .called_by = Some(seat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player_count::FourPlayer;

    const FIRST: Sipai<FourPlayer> = Sipai {
        kind: TileKind::M1,
        is_moqie: false,
        called_by: None,
    };
    const SECOND: Sipai<FourPlayer> = Sipai {
        kind: TileKind::P2,
        is_moqie: true,
        called_by: None,
    };

    #[test]
    fn starts_empty() {
        assert!(He::<FourPlayer>::new().as_slice().is_empty());
    }

    #[test]
    fn appends_discards_in_order() {
        let mut he = He::new();
        he.push(FIRST).unwrap();
        he.push(SECOND).unwrap();

        assert_eq!(he.as_slice(), &[FIRST, SECOND]);
    }

    #[test]
    fn rejects_the_twenty_eighth_discard_without_changing_the_river() {
        let mut he = He::new();
        for _ in 0..27 {
            he.push(FIRST).unwrap();
        }

        assert_eq!(he.push(SECOND), Err(SECOND));
        assert_eq!(he.as_slice(), &[FIRST; 27]);
    }

    #[test]
    fn updates_only_the_calling_seat_of_the_last_discard() {
        let mut he = He::new();
        let original_caller = Seat::from_index(1).unwrap();
        let new_caller = Seat::from_index(2).unwrap();
        he.push(FIRST).unwrap();
        he.push(SECOND).unwrap();

        he.mark_last_discard_called(original_caller);
        assert_eq!(
            he.as_slice(),
            &[
                FIRST,
                Sipai {
                    called_by: Some(original_caller),
                    ..SECOND
                },
            ]
        );

        he.mark_last_discard_called(new_caller);
        assert_eq!(
            he.as_slice(),
            &[
                FIRST,
                Sipai {
                    called_by: Some(new_caller),
                    ..SECOND
                },
            ]
        );
    }

    #[test]
    #[should_panic(expected = "a claim follows a discard")]
    fn panics_when_marking_an_empty_river() {
        let mut he = He::<FourPlayer>::new();
        he.mark_last_discard_called(Seat::from_index(1).unwrap());
    }
}
