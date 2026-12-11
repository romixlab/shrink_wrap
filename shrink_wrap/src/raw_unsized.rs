//! [RawUnsized]: the bytes of one `Unsized` value, kept undecoded, and the serdes impls of
//! [Infallible].

use crate::max_size::MaxSize;
use crate::{BufReader, BufWriter, DeserializeShrinkWrap, ElementSize, Error, SerializeShrinkWrap};
use core::convert::Infallible;
use core::fmt::{Debug, Formatter};
use core::ops::Deref;

/// The bytes of one `Unsized` value (an evolvable struct or enum), not decoded: a reader that does not know the
/// value's type passes it on, and one that learns the type later decodes it with [decode](Self::decode).
///
/// In place of an `Unsized` `T`, `RawUnsized` reads and writes the same bytes as `T` itself: a parent keeps the
/// size of an `Unsized` child in its length FIFO, and the child's own lengths are inside the child's bytes. So
/// `Holder<T>` and `Holder<RawUnsized>` are one wire shape, as long as `T` is `Unsized` (SW-89).
///
/// Only in place of an `Unsized` type: a `Sized`, `SelfDescribing` or `final_structure` value has no size of its
/// own on the wire, and its bytes can't be cut out of its parent.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RawUnsized<'i>(pub &'i [u8]);

impl<'i> RawUnsized<'i> {
    /// The bytes of the value.
    pub fn as_slice(&self) -> &'i [u8] {
        self.0
    }

    /// Decodes the value as a `T`, which must be `Unsized`.
    ///
    /// Fails as reading `T` from its parent would: the bytes are not a `T` of any version this one reads.
    pub fn decode<T: DeserializeShrinkWrap<'i>>(&self) -> Result<T, Error> {
        const {
            assert!(
                matches!(T::ELEMENT_SIZE, ElementSize::Unsized),
                "RawUnsized holds only an Unsized value"
            );
        }
        T::from_ww_bytes(self.0)
    }

    /// The bytes of `value`, which must be `Unsized`, written into `buf`.
    pub fn encode<'b, T: SerializeShrinkWrap>(
        value: &T,
        buf: &'b mut [u8],
    ) -> Result<RawUnsized<'b>, Error> {
        const {
            assert!(
                matches!(T::ELEMENT_SIZE, ElementSize::Unsized),
                "RawUnsized holds only an Unsized value"
            );
        }
        value.to_ww_bytes(buf).map(RawUnsized)
    }

    /// The owned copy.
    #[cfg(feature = "std")]
    pub fn make_owned(&self) -> RawUnsizedOwned {
        RawUnsizedOwned(self.0.to_vec())
    }
}

impl SerializeShrinkWrap for RawUnsized<'_> {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;
    const PUSHES_LEN: bool = false;

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        wr.write_raw_slice(self.0)
    }
}

impl<'i> DeserializeShrinkWrap<'i> for RawUnsized<'i> {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        Ok(RawUnsized(rd.read_raw_slice(rd.bytes_left())?))
    }
}

#[cfg(feature = "std")]
impl crate::SerializeShrinkWrapOwned for RawUnsized<'_> {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn ser_shrink_wrap_owned(&self, wr: &mut crate::BufWriterOwned) -> Result<(), Error> {
        wr.write_raw_slice(self.0)
    }
}

impl Debug for RawUnsized<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "raw({}:{:02x?})", self.0.len(), self.0)
    }
}

impl Deref for RawUnsized<'_> {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

/// [RawUnsized] that owns its bytes.
#[cfg(feature = "std")]
#[derive(Clone, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RawUnsizedOwned(pub Vec<u8>);

#[cfg(feature = "std")]
impl RawUnsizedOwned {
    /// The borrowed view.
    pub fn as_raw(&self) -> RawUnsized<'_> {
        RawUnsized(&self.0)
    }

    /// Decodes the value as a `T`, see [RawUnsized::decode].
    pub fn decode<'i, T: DeserializeShrinkWrap<'i>>(&'i self) -> Result<T, Error> {
        self.as_raw().decode()
    }

    /// Decodes the value as an owned `T`, which must be `Unsized`.
    pub fn decode_owned<T: crate::DeserializeShrinkWrapOwned>(&self) -> Result<T, Error> {
        const {
            assert!(
                matches!(T::ELEMENT_SIZE, ElementSize::Unsized),
                "RawUnsized holds only an Unsized value"
            );
        }
        T::from_ww_bytes_owned(&self.0)
    }

    /// The bytes of `value`, which must be `Unsized`.
    pub fn encode<T: crate::SerializeShrinkWrapOwned>(value: &T) -> Result<Self, Error> {
        const {
            assert!(
                matches!(T::ELEMENT_SIZE, ElementSize::Unsized),
                "RawUnsized holds only an Unsized value"
            );
        }
        value.to_ww_bytes_owned().map(RawUnsizedOwned)
    }
}

#[cfg(feature = "std")]
impl SerializeShrinkWrap for RawUnsizedOwned {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;
    const PUSHES_LEN: bool = false;

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        wr.write_raw_slice(&self.0)
    }
}

#[cfg(feature = "std")]
impl crate::SerializeShrinkWrapOwned for RawUnsizedOwned {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn ser_shrink_wrap_owned(&self, wr: &mut crate::BufWriterOwned) -> Result<(), Error> {
        wr.write_raw_slice(&self.0)
    }
}

#[cfg(feature = "std")]
impl<'i> DeserializeShrinkWrap<'i> for RawUnsizedOwned {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        Ok(RawUnsizedOwned(
            rd.read_raw_slice(rd.bytes_left())?.to_vec(),
        ))
    }
}

#[cfg(feature = "std")]
impl crate::DeserializeShrinkWrapOwned for RawUnsizedOwned {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        Ok(RawUnsizedOwned(
            rd.read_raw_slice(rd.bytes_left())?.to_vec(),
        ))
    }
}

#[cfg(feature = "std")]
impl Debug for RawUnsizedOwned {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Debug::fmt(&self.as_raw(), f)
    }
}

#[cfg(feature = "std")]
impl Deref for RawUnsizedOwned {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// A type without values, as the default of a type parameter that a user may leave out: `Holder<T = Infallible>`
/// has no `T` arm to write. `Unsized`, so that it stands where an `Unsized` `T` is required ([RawUnsized]).
///
/// Never written. Reading one fails with [Error::EnumFutureVersionOrMalformedData]: the writer had a type there that
/// this reader was built without.
impl SerializeShrinkWrap for Infallible {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;
    const PUSHES_LEN: bool = false;
    const MAX_SIZE: Option<MaxSize> = Some(MaxSize::bytes(0));

    fn ser_shrink_wrap(&self, _wr: &mut BufWriter) -> Result<(), Error> {
        match *self {}
    }
}

/// See the [SerializeShrinkWrap] impl.
impl<'i> DeserializeShrinkWrap<'i> for Infallible {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn des_shrink_wrap<'di>(_rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        Err(Error::EnumFutureVersionOrMalformedData)
    }
}

/// See the [SerializeShrinkWrap] impl.
#[cfg(feature = "std")]
impl crate::SerializeShrinkWrapOwned for Infallible {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn ser_shrink_wrap_owned(&self, _wr: &mut crate::BufWriterOwned) -> Result<(), Error> {
        match *self {}
    }
}

/// See the [SerializeShrinkWrap] impl.
impl crate::DeserializeShrinkWrapOwned for Infallible {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn des_shrink_wrap_owned(_rd: &mut BufReader<'_>) -> Result<Self, Error> {
        Err(Error::EnumFutureVersionOrMalformedData)
    }
}
