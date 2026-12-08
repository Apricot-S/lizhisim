// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

mod sealed {
    pub trait Sealed {}
}

/// A player count supported by LizhiSim.
///
/// Implementing `PlayerCount` for a custom type outside `lizhisim-core` fails to compile.
///
/// ```compile_fail,E0277
/// struct CustomCount;
/// // This implementation fails to compile because PlayerCount is sealed.
/// impl lizhisim_core::player_count::PlayerCount for CustomCount {
///     type Array<T> = [T; 4];
///     const COUNT: usize = 4;
///
///     fn array_from_fn<T>(f: impl FnMut(usize) -> T) -> Self::Array<T> {
///         core::array::from_fn(f)
///     }
///
///     fn map_array<T, U>(array: Self::Array<T>, f: impl FnMut(T) -> U) -> Self::Array<U> {
///         array.map(f)
///     }
/// }
/// ```
pub trait PlayerCount: sealed::Sealed {
    /// A fixed-size array containing one value per seat.
    type Array<T>: AsRef<[T]> + AsMut<[T]>;

    /// The number of seats in a game.
    const COUNT: usize;

    /// Builds one value per seat in ascending seat index order.
    fn array_from_fn<T>(f: impl FnMut(usize) -> T) -> Self::Array<T>;

    /// Transforms the value in each seat while preserving seat order.
    fn map_array<T, U>(array: Self::Array<T>, f: impl FnMut(T) -> U) -> Self::Array<U>;
}

/// Type-level marker for a four-player game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FourPlayer {}

impl sealed::Sealed for FourPlayer {}

impl PlayerCount for FourPlayer {
    type Array<T> = [T; 4];
    const COUNT: usize = 4;

    fn array_from_fn<T>(f: impl FnMut(usize) -> T) -> Self::Array<T> {
        core::array::from_fn(f)
    }

    fn map_array<T, U>(array: Self::Array<T>, f: impl FnMut(T) -> U) -> Self::Array<U> {
        array.map(f)
    }
}

/// Type-level marker for a three-player game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThreePlayer {}

impl sealed::Sealed for ThreePlayer {}

impl PlayerCount for ThreePlayer {
    type Array<T> = [T; 3];
    const COUNT: usize = 3;

    fn array_from_fn<T>(f: impl FnMut(usize) -> T) -> Self::Array<T> {
        core::array::from_fn(f)
    }

    fn map_array<T, U>(array: Self::Array<T>, f: impl FnMut(T) -> U) -> Self::Array<U> {
        array.map(f)
    }
}
