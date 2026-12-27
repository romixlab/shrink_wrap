//! A value that was read but not decoded yet, with the decoder it was read for, see [Undecoded].

use crate::{BufReader, DeserializeShrinkWrap, Error};

/// Decodes one `T` from a reader of any lifetime.
///
/// # Safety
/// The reader is over data that lives as long as the `'i` this pointer was made for, see [Undecoded].
type Decode<T> = unsafe fn(&mut BufReader<'_>) -> Result<T, Error>;

/// [Decode] with the lifetime of its reader.
type DecodeAt<'i, T> = fn(&mut BufReader<'i>) -> Result<T, Error>;

/// A reader at values of type `T`, one after another, and how to decode one.
///
/// The writers of [RefVec](crate::RefVec) need the decoder of `T` only for a list that was read before. It is taken
/// here, where the list is read, and not from a bound on the writers: a firmware that only writes lists of its own
/// links no decoder (SW-94). Reading a list decodes its elements to find its end, so the pointer brings in nothing.
///
/// The two fields stay private and are only ever set together. That is what makes [decode](Self::decode) safe: a
/// reader of a shorter lifetime, or one of another type, can't get next to the pointer.
pub(crate) struct Undecoded<'i, T> {
    rd: BufReader<'i>,
    /// Returns `T`, so this type is covariant in it, as a slice of `T` is. The lifetime of the reader is not in the
    /// type of the pointer: as an argument it would make `'i` invariant.
    ///
    /// `None` for a list of plain numbers, see [elements](Self::elements).
    decode: Option<Decode<T>>,
}

impl<'i, T: DeserializeShrinkWrap<'i>> Undecoded<'i, T> {
    /// Values one after another, each as [read](BufReader::read) reads it.
    ///
    /// Plain numbers ([PLAIN_BYTES](DeserializeShrinkWrap::PLAIN_BYTES)) get no decoder: the writers copy a list of
    /// them, and a firmware that reads one would have a decoder of one number in flash for this pointer alone.
    pub(crate) fn elements(rd: BufReader<'i>) -> Self {
        let decode: Option<DecodeAt<'i, T>> = match T::PLAIN_BYTES {
            Some(_) => None,
            None => Some(BufReader::read::<T>),
        };
        Self {
            rd,
            // SAFETY: the two pointer types differ in the lifetime of an argument only, so in nothing at run time.
            // The one of `rd`, which `decode` relies on, is what the caller of the result promises.
            decode: decode.map(|decode| unsafe {
                core::mem::transmute::<DecodeAt<'i, T>, Decode<T>>(decode)
            }),
        }
    }
}

impl<'i, T> Undecoded<'i, T> {
    /// The reader, at the first value.
    pub(crate) fn reader(&self) -> BufReader<'i> {
        self.rd
    }

    /// Decode the next value and go past it. Not for a list of plain numbers: the writers take the branch that
    /// copies those before, unless a hand-written impl sets only one of the two hidden constants, against their docs.
    pub(crate) fn decode(&mut self) -> Result<T, Error> {
        let Some(decode) = self.decode else {
            return Err(Error::InternalSliceToArrayCast);
        };
        // SAFETY: `rd` was set together with `decode` in `elements`, for the same lifetime, and nothing else sets it.
        // A coercion may have shortened `'i` and the lifetimes in `T` since, but not those of the data `rd` is over.
        unsafe { decode(&mut self.rd) }
    }
}

// not derived: a derive would ask for `T: Copy`
impl<T> Clone for Undecoded<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Undecoded<'_, T> {}
