//! [`EnumSet<E>`](enumset::EnumSet) of a unit-only enum as a built-in type (feature `enumset`).
//!
//! On the wire a set is the [UNib32] of its bit mask: bit `n` is the variant with discriminant `n`. An empty set takes
//! one nibble, and every 3 bits up to the highest set one take one more. The mask has 32 bits, so the enum's
//! discriminants are at most 31; a larger one fails to compile.
//!
//! A newer writer may know variants the reader's enum doesn't have. Reading such a set into `EnumSet<E>` drops their
//! bits and is not an error, as an enum's `#[future_version]` variant keeps a discriminant the reader doesn't know.
//! [EnumSetWithUnknown] reads the same bytes and keeps those bits, so a reader can tell, and writes them back.

/// The set and the trait of its enum, for code that names them through shrink_wrap (generated code).
pub use enumset::{EnumSet, EnumSetType};

use crate::max_size::MaxSize;
use crate::traits::ElementSize;
use crate::{
    BufReader, BufWriter, DeserializeShrinkWrap, DeserializeShrinkWrapOwned, Error,
    SerializeShrinkWrap, UNib32,
};

/// The mask of every bit an `E` can have; fails to compile for a discriminant above 31.
const fn all_bits<E: EnumSetType>() -> u32 {
    let width = EnumSet::<E>::bit_width();
    const {
        assert!(
            EnumSet::<E>::bit_width() <= u32::BITS,
            "an EnumSet on the wire has 32 bits: every discriminant of its enum is at most 31"
        );
    }
    if width == u32::BITS {
        u32::MAX
    } else {
        (1 << width) - 1
    }
}

/// The largest set of `E` in nibbles: the [UNib32] of all its bits.
const fn max_size<E: EnumSetType>() -> Option<MaxSize> {
    Some(MaxSize::nibbles(UNib32(all_bits::<E>()).len_nibbles()))
}

/// The bits of `set`, all below 32 by [all_bits].
fn bits_of<E: EnumSetType>(set: EnumSet<E>) -> u32 {
    let _ = all_bits::<E>();
    set.as_u32_truncated()
}

impl<E: EnumSetType> SerializeShrinkWrap for EnumSet<E> {
    const ELEMENT_SIZE: ElementSize = ElementSize::SelfDescribing;
    const PUSHES_LEN: bool = false;
    const MAX_SIZE: Option<MaxSize> = max_size::<E>();

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        wr.write_unib32(bits_of(*self))
    }
}

#[cfg(feature = "std")]
impl<E: EnumSetType> crate::SerializeShrinkWrapOwned for EnumSet<E> {
    const ELEMENT_SIZE: ElementSize = ElementSize::SelfDescribing;

    fn ser_shrink_wrap_owned(&self, wr: &mut crate::BufWriterOwned) -> Result<(), Error> {
        wr.write_unib32(bits_of(*self))
    }
}

impl<'i, E: EnumSetType> DeserializeShrinkWrap<'i> for EnumSet<E> {
    const ELEMENT_SIZE: ElementSize = ElementSize::SelfDescribing;

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        Ok(EnumSetWithUnknown::read(rd)?.set)
    }
}

impl<E: EnumSetType> DeserializeShrinkWrapOwned for EnumSet<E> {
    const ELEMENT_SIZE: ElementSize = ElementSize::SelfDescribing;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        Ok(EnumSetWithUnknown::read(rd)?.set)
    }
}

/// An [`EnumSet<E>`](EnumSet) with the bits of variants `E` doesn't have: the same bytes on the wire.
///
/// A field of this type tells a reader that a newer writer set variants it doesn't know, and writes those bits back
/// when the value is forwarded or stored, as an enum's `#[future_version]` variant does with a discriminant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EnumSetWithUnknown<E: EnumSetType> {
    /// The variants `E` has.
    pub set: EnumSet<E>,
    /// The bits of the mask that are no variant of `E`, from a newer writer; 0 when there are none.
    pub unknown: u32,
}

impl<E: EnumSetType> EnumSetWithUnknown<E> {
    /// A set without unknown bits.
    pub fn new(set: EnumSet<E>) -> Self {
        Self { set, unknown: 0 }
    }

    /// Whether the writer set a variant `E` doesn't have.
    pub fn has_unknown(&self) -> bool {
        self.unknown != 0
    }

    /// The whole mask: the known variants and the unknown bits.
    pub fn bits(&self) -> u32 {
        bits_of(self.set) | self.unknown
    }

    /// The set of a mask: the bits of `E`'s variants into `set`, the others into `unknown`.
    pub fn from_bits(bits: u32) -> Self {
        let known = all_bits::<E>() & bits;
        Self {
            set: EnumSet::from_u32_truncated(known),
            unknown: bits & !EnumSet::<E>::all().as_u32_truncated(),
        }
    }

    fn read(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        Ok(Self::from_bits(rd.read_unib32()?))
    }
}

impl<E: EnumSetType> From<EnumSet<E>> for EnumSetWithUnknown<E> {
    fn from(set: EnumSet<E>) -> Self {
        Self::new(set)
    }
}

impl<E: EnumSetType> SerializeShrinkWrap for EnumSetWithUnknown<E> {
    const ELEMENT_SIZE: ElementSize = ElementSize::SelfDescribing;
    const PUSHES_LEN: bool = false;
    // unknown bits may go up to bit 31
    const MAX_SIZE: Option<MaxSize> = Some(MaxSize::nibbles(UNib32(u32::MAX).len_nibbles()));

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        wr.write_unib32(self.bits())
    }
}

#[cfg(feature = "std")]
impl<E: EnumSetType> crate::SerializeShrinkWrapOwned for EnumSetWithUnknown<E> {
    const ELEMENT_SIZE: ElementSize = ElementSize::SelfDescribing;

    fn ser_shrink_wrap_owned(&self, wr: &mut crate::BufWriterOwned) -> Result<(), Error> {
        wr.write_unib32(self.bits())
    }
}

impl<'i, E: EnumSetType> DeserializeShrinkWrap<'i> for EnumSetWithUnknown<E> {
    const ELEMENT_SIZE: ElementSize = ElementSize::SelfDescribing;

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        Self::read(rd)
    }
}

impl<E: EnumSetType> DeserializeShrinkWrapOwned for EnumSetWithUnknown<E> {
    const ELEMENT_SIZE: ElementSize = ElementSize::SelfDescribing;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        Self::read(rd)
    }
}
