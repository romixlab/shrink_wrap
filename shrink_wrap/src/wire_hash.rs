//! A hash of a type's wire format, so that two builds can tell at compile time whether they mean the same type (DER-27).
//!
//! WireWeaver encodes constant answers in a build script. The script is built for the host, with the features of
//! `[build-dependencies]`; the firmware has its own. A feature that adds a variant would let the firmware serve bytes
//! of another type, so both compare the [WireHash] of their type.
//!
//! `derive_shrink_wrap` implements it from the directives, the names, numbers and types of fields and variants, and
//! the hash of every type inside; a variant behind `#[cfg]` counts only where it exists. A hand-written encoder has
//! none, nor has a type around it: nothing says when its bytes change. Its crate implements [WireHash] by hand, with
//! [named] and [mix], from everything its bytes depend on.
//!
//! What hand-written code does under a `#[cfg]` (`validate`, [WireAs](crate::WireAs), a `#[default = CONST]`) is not
//! part of the hash. A type that contains itself has a hash. Two types that contain each other have none: asking for it
//! is a compile error, `cycle detected`, that points at both; nothing else about them changes.
//!
//! ```compile_fail,E0391
//! use shrink_wrap::{prelude::*, wire_hash::WireHash};
//!
//! #[derive_shrink_wrap]
//! struct Left<'i> {
//!     right: Option<RefBox<'i, Right<'i>>>,
//! }
//!
//! #[derive_shrink_wrap]
//! struct Right<'i> {
//!     left: Option<RefBox<'i, Left<'i>>>,
//! }
//!
//! const LEFT: Option<u64> = <Left as WireHash>::WIRE_HASH;
//! ```

use crate::series::{SeriesColumns, SeriesPolicy};
use core::marker::PhantomData;

/// The hash of a type's wire format, see the [module](self).
///
/// `L` means nothing: an impl is written for every `L`, `impl<L> WireHash<L> for Celsius`, which keeps the compiler from
/// computing a hash that nobody asks for. A bound is `T: WireHash`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` has no wire hash, so two builds can't check that they mean the same type",
    note = "`derive_shrink_wrap` implements it; a type with a hand-written encoder needs `impl WireHash` by hand"
)]
pub trait WireHash<L = ()> {
    /// `None` when a type inside has no hash. The same for every target and every build of the same type.
    const WIRE_HASH: Option<u64>;
}

/// Looks up the hash of a concrete type that may have none: `Probe::<T, L>::HASH`, with [NoHash] in scope.
#[doc(hidden)]
pub struct Probe<T: ?Sized, L>(PhantomData<L>, PhantomData<T>);

impl<T: WireHash<L> + ?Sized, L> Probe<T, L> {
    /// Found before [NoHash::HASH], wherever `T` has a hash.
    pub const HASH: Option<u64> = T::WIRE_HASH;
}

/// `Probe::<T, L>::HASH` of a type without a hash.
#[doc(hidden)]
pub trait NoHash {
    /// No hash.
    const HASH: Option<u64> = None;
}

impl<T: ?Sized, L> NoHash for Probe<T, L> {}

/// Stands for the type itself where a type contains itself: `RefBox<Self>` in a tree.
#[doc(hidden)]
pub struct Itself;

impl<L> WireHash<L> for Itself {
    const WIRE_HASH: Option<u64> = named("Self");
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// The hash of a type that is told apart by its name alone, and the start of one with parts to [mix] in.
pub const fn named(name: &str) -> Option<u64> {
    let bytes = name.as_bytes();
    let mut hash = FNV_OFFSET;
    let mut i = 0;
    while i < bytes.len() {
        hash = (hash ^ bytes[i] as u64).wrapping_mul(FNV_PRIME);
        i += 1;
    }
    Some(hash)
}

/// `hash` with `part` after it: a type inside, a number. The order counts. `None` when either has no hash.
pub const fn mix(hash: Option<u64>, part: Option<u64>) -> Option<u64> {
    match (hash, part) {
        (Some(hash), Some(part)) => {
            let mut x = hash.rotate_left(5).wrapping_mul(FNV_PRIME) ^ part;
            x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            Some(x ^ (x >> 31))
        }
        _ => None,
    }
}

/// `hash` with all of `parts` after it, as the derive writes it.
#[doc(hidden)]
pub const fn mix_all(hash: u64, parts: &[Option<u64>]) -> Option<u64> {
    let mut hash = Some(hash);
    let mut i = 0;
    while i < parts.len() {
        hash = mix(hash, parts[i]);
        i += 1;
    }
    hash
}

/// Types told apart by their name alone.
macro_rules! by_name {
    ($($ty:ty = $name:literal),* $(,)?) => {
        $(impl<L> WireHash<L> for $ty {
            const WIRE_HASH: Option<u64> = named($name);
        })*
    };
}

by_name!(
    bool = "bool", u8 = "u8", u16 = "u16", u32 = "u32", u64 = "u64", u128 = "u128", i8 = "i8", i16 = "i16",
    i32 = "i32", i64 = "i64", i128 = "i128", f32 = "f32", f64 = "f64", char = "char", () = "()",
    str = "str", [u8] = "[u8]", core::convert::Infallible = "Infallible",
    crate::ElementSize = "ElementSize", crate::Nibble = "Nibble", crate::UNib32 = "UNib32", crate::INib32 = "INib32",
    crate::UVlq32 = "UVlq32", crate::UVlq64 = "UVlq64", crate::IVlq32 = "IVlq32", crate::IVlq64 = "IVlq64",
    crate::un::UN = "UN", crate::un::IN = "IN",
    crate::OptionAnyVec<'_> = "OptionAnyVec", crate::either_any_vec::EitherAnyVec<'_> = "EitherAnyVec",
    crate::tail_bytes::TailBytes<'_> = "TailBytes", crate::RawUnsized<'_> = "RawUnsized",
);

/// One type around another: its name, then the hash of what it holds.
macro_rules! around {
    ($($ty:ty = $name:literal),* $(,)?) => {
        $(impl<T: WireHash<L>, L> WireHash<L> for $ty {
            const WIRE_HASH: Option<u64> = mix(named($name), T::WIRE_HASH);
        })*
    };
}

around!(
    Option<T> = "Option", core::ops::Range<T> = "Range", core::ops::RangeInclusive<T> = "RangeInclusive",
    crate::RefVec<'_, T> = "RefVec", crate::RefBox<'_, T> = "RefBox",
);
#[cfg(feature = "std")]
around!(Vec<T> = "RefVec", Box<T> = "Box");
#[cfg(feature = "std")]
by_name!(String = "str");

impl<T: WireHash<L> + ?Sized, L> WireHash<L> for &T {
    const WIRE_HASH: Option<u64> = T::WIRE_HASH;
}

/// A marker in the type only: `PhantomData<Volt>` of a quantity.
impl<T: WireHash<L> + ?Sized, L> WireHash<L> for PhantomData<T> {
    const WIRE_HASH: Option<u64> = mix(named("PhantomData"), T::WIRE_HASH);
}

impl<T: WireHash<L>, E: WireHash<L>, L> WireHash<L> for Result<T, E> {
    const WIRE_HASH: Option<u64> = mix(mix(named("Result"), T::WIRE_HASH), E::WIRE_HASH);
}

/// The policy picks how the columns are packed, which every reader reads: it is not part of the type.
impl<'i, T: WireHash<L> + SeriesColumns<'i>, P: SeriesPolicy, L> WireHash<L>
    for crate::Series<'i, T, P>
{
    const WIRE_HASH: Option<u64> = mix(named("Series"), T::WIRE_HASH);
}

/// Types with a length: its name, the length, then the hash of what it holds.
macro_rules! with_len {
    ($($ty:ty = $name:literal),* $(,)?) => {
        $(impl<T: WireHash<L>, const N: usize, L> WireHash<L> for $ty {
            const WIRE_HASH: Option<u64> = mix(mix(named($name), Some(N as u64)), T::WIRE_HASH);
        })*
    };
}

with_len!([T; N] = "[T; N]", crate::ArrayVec<T, N> = "ArrayVec", crate::MaxLen<T, N> = "MaxLen");

impl<const N: usize, L> WireHash<L> for crate::ArrayString<N> {
    const WIRE_HASH: Option<u64> = mix(named("ArrayString"), Some(N as u64));
}

impl<const N: usize, L> WireHash<L> for crate::TailSize<N> {
    const WIRE_HASH: Option<u64> = mix(named("TailSize"), Some(N as u64));
}

/// The enum's hash tells which variant each bit is.
#[cfg(feature = "enumset")]
impl<E: enumset::EnumSetType + WireHash<L>, L> WireHash<L> for enumset::EnumSet<E> {
    const WIRE_HASH: Option<u64> = mix(named("EnumSet"), E::WIRE_HASH);
}

#[cfg(feature = "enumset")]
impl<E: enumset::EnumSetType + WireHash<L>, L> WireHash<L>
    for crate::enum_set::EnumSetWithUnknown<E>
{
    const WIRE_HASH: Option<u64> = mix(named("EnumSetWithUnknown"), E::WIRE_HASH);
}

macro_rules! tuple {
    ($($ty:ident),*) => {
        impl<$($ty: WireHash<L>,)* L> WireHash<L> for ($($ty),*) {
            const WIRE_HASH: Option<u64> = {
                let hash = named("()");
                $(let hash = mix(hash, $ty::WIRE_HASH);)*
                hash
            };
        }
    };
}
tuple!(A, B);
tuple!(A, B, C);
tuple!(A, B, C, D);
tuple!(A, B, C, D, E);
tuple!(A, B, C, D, E, F);
tuple!(A, B, C, D, E, F, G);
tuple!(A, B, C, D, E, F, G, H);
