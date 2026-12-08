// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use crate::Dapai;

/// An action that can be chosen during a round.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Dapai(Dapai),
}
