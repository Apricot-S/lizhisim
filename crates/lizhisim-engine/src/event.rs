// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use lizhisim_core::{
    action::{Chi, Dapai, Peng},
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
    Chi {
        seat: Seat<P>,
        chi: Chi<P>,
    },
    Peng {
        seat: Seat<P>,
        peng: Peng<P>,
    },
    HuangpaiPingju,
}
