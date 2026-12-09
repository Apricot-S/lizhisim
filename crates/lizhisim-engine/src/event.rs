// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use lizhisim_core::{
    action::Dapai,
    player_count::PlayerCount,
    seat::Seat,
    tile::{TileCounts, TileKind},
};

/// A fact established by a round transition. Contains private information.
#[non_exhaustive]
pub enum Event<P: PlayerCount> {
    StartRound {
        zhuangjia: Seat<P>,
        /// The initial hands in fixed seat order.
        hands: P::Array<TileCounts>,
        baopai_indicator: Option<TileKind>,
    },
    Zimo {
        seat: Seat<P>,
        tile: TileKind,
    },
    Dapai {
        seat: Seat<P>,
        dapai: Dapai,
    },
    Peng {
        seat: Seat<P>,
        from: Seat<P>,
        tile: TileKind,
        /// The two tiles taken from the caller's concealed hand.
        consumed: [TileKind; 2],
    },
    HuangpaiPingju,
}
