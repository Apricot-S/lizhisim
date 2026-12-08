// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use thiserror::Error;

use crate::{BipaiError, PlayerError};

/// An operation failed while starting or advancing a round.
#[derive(Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RoundError {
    #[error("the wall operation failed")]
    Bipai(#[from] BipaiError),
    #[error("the player operation failed")]
    Player(#[from] PlayerError),
}
