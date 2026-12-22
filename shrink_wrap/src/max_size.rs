//! Worst-case serialized size of a type, computed at compile time (SW-19, the first step of API-18).
//!
//! [`SerializeShrinkWrap::MAX_SIZE`] is `Some` for a type whose every part is
//! bounded: numbers, `bool`, arrays, tuples, `Option`, `Result`, structs and enums made of them, and lists and strings
//! with a maximum length ([MaxLen](crate::MaxLen)). It is `None` for anything that can grow without a limit: a plain
//! `Vec`, `RefVec`, `String` or `&str`, `RefBox`, compressed sequences, `TailBytes`, and every type that does not set
//! it.
//!
//! [MaxSize::buffer_len] is then the length of a buffer that `to_ww_bytes` of any value of the type always fits into:
//! a bound of the serialized size, and also of the space the writer needs while serializing (lengths are kept as
//! `u16` at the back of the buffer until they are encoded, as `u32` with the `len32` feature). It is an upper bound, not
//! the exact worst case: every length is counted as at least the nibbles of its slot (four, or eight with `len32`).
//! The padding is exact: [MaxSize] knows where a value ends for each bit of a byte it can start at.
//!
//! ```
//! use shrink_wrap::prelude::*;
//!
//! #[derive_shrink_wrap(borrowed)]
//! struct Piece<'i> {
//!     offset: u32,
//!     last: bool,
//!     data: MaxLen<RefVec<'i, u8>, 64>,
//! }
//!
//! const PIECE_MAX: usize = MaxSize::buffer_len_of(<Piece<'static> as SerializeShrinkWrap>::MAX_SIZE).unwrap();
//! let data = [0xAA; 64];
//! let piece = Piece { offset: 0, last: true, data: MaxLen::new(RefVec::new_bytes(&data)).unwrap() };
//! let mut buf = [0u8; PIECE_MAX];
//! let bytes = piece.to_ww_bytes(&mut buf).unwrap();
//! assert!(bytes.len() <= PIECE_MAX);
//! ```

use crate::buf_writer::REV_LEN_BYTES;
use crate::nib32::UNib32;
use crate::{ElementSize, SerializeShrinkWrap};

/// Upper bound of the bits a value takes on the wire, see the [module docs](self).
///
/// Built with its `const fn`s, the way `ELEMENT_SIZE` is: [bits](Self::bits), [bytes](Self::bytes) and
/// [nibbles](Self::nibbles) for plain values, [seq](Self::seq) for fields one after another,
/// [one_of](Self::one_of) for enum variants, [repeat](Self::repeat) for arrays, [list](Self::list) for a bounded
/// list and [unsized_value](Self::unsized_value) for an `Unsized` value written as a field.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MaxSize {
    /// Where the longest value ends when it starts at bit 0, 1, .. 7 of a byte, in bits from the start of that byte.
    /// The padding before the value and inside it is included. A later start never ends earlier, so the longest
    /// values of two fields are also the longest of both together. Read it with [end](Self::end).
    pub ends: [usize; 8],
    /// Nibbles of the lengths the value pushes to the back of the buffer (a list's or string's length, the size of
    /// a nested `Unsized` value), encoded when the enclosing `Unsized` value or the buffer is finished. Each one is
    /// counted as at least 4: while it waits to be encoded, it takes a `u16` slot (8 and a `u32` slot with `len32`).
    pub len_nibbles: usize,
}

impl MaxSize {
    /// Nothing at all, `()`.
    pub const ZERO: MaxSize = MaxSize {
        ends: [0, 1, 2, 3, 4, 5, 6, 7],
        len_nibbles: 0,
    };

    /// `n` bits, bit-aligned: `bool`, `U1`..`U64`, `I2`..`I64`.
    pub const fn bits(n: usize) -> MaxSize {
        MaxSize::aligned(1, n)
    }

    /// `n` nibbles, nibble-aligned: `Nibble`, `UNib32`. No nibbles need no alignment.
    pub const fn nibbles(n: usize) -> MaxSize {
        if n == 0 {
            return MaxSize::ZERO;
        }
        MaxSize::aligned(4, n * 4)
    }

    /// `n` bytes, byte-aligned: `u8`..`u128`, `i8`..`i128`, `f32`, `f64`, `UVlq32`. No bytes need no alignment.
    pub const fn bytes(n: usize) -> MaxSize {
        if n == 0 {
            return MaxSize::ZERO;
        }
        MaxSize::aligned(8, n * 8)
    }

    /// Padding to a multiple of `align` bits (1, 4 or 8), then `bits`.
    const fn aligned(align: usize, bits: usize) -> MaxSize {
        let mut ends = [0; 8];
        let mut start = 0;
        while start < ends.len() {
            ends[start] = start.next_multiple_of(align) + bits;
            start += 1;
        }
        MaxSize {
            ends,
            len_nibbles: 0,
        }
    }

    /// The bit position the longest value ends at when it starts at bit position `start`, both from the same byte
    /// boundary. The lengths it pushes are not in it.
    pub const fn end(&self, start: usize) -> usize {
        start / 8 * 8 + self.ends[start % 8]
    }

    /// A length pushed to the back of the buffer, `max` the largest value it can have.
    pub const fn len_slot(max: usize) -> MaxSize {
        MaxSize {
            len_nibbles: len_slot_nibbles(max),
            ..MaxSize::ZERO
        }
    }

    /// Length of a buffer that a root value of this size (`to_ww_bytes`) always fits into, with its lengths
    /// encoded at the end.
    pub const fn buffer_len(&self) -> usize {
        self.finished_bits().div_ceil(8)
    }

    /// [buffer_len](Self::buffer_len) of a `MAX_SIZE`, `None` stays `None`.
    pub const fn buffer_len_of(max_size: Option<MaxSize>) -> Option<usize> {
        match max_size {
            Some(max_size) => Some(max_size.buffer_len()),
            None => None,
        }
    }

    /// Bits of the value with its lengths encoded after it, as `finish` and an `Unsized` value do: aligned to a
    /// nibble, a padding nibble, the lengths.
    const fn finished_bits(&self) -> usize {
        let bits = self.end(0);
        if self.len_nibbles == 0 {
            bits
        } else {
            bits.next_multiple_of(4) + 4 + self.len_nibbles * 4
        }
    }

    /// Where `self` followed by `next` ends, for each start.
    const fn ends_with(&self, next: &MaxSize) -> [usize; 8] {
        let mut ends = self.ends;
        let mut start = 0;
        while start < ends.len() {
            ends[start] = next.end(ends[start]);
            start += 1;
        }
        ends
    }
}

/// Nibbles counted for a length of at most `max`: its `UNib32` encoding, but at least those of the slot it takes
/// until then (a `u16`, 4 nibbles; a `u32`, 8 nibbles, with the `len32` feature).
const fn len_slot_nibbles(max: usize) -> usize {
    let max = if max > u32::MAX as usize {
        u32::MAX
    } else {
        max as u32
    };
    let nibbles = UNib32(max).len_nibbles();
    let slot_nibbles = REV_LEN_BYTES * 2;
    if nibbles < slot_nibbles {
        slot_nibbles
    } else {
        nibbles
    }
}

const fn max(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

/// Composition, on `Option<MaxSize>` as `MAX_SIZE` is: `None` (unbounded) in, `None` out.
impl MaxSize {
    /// `a` followed by `b`: struct fields, a flag and the value behind it. `None` if either is unbounded.
    pub const fn seq(a: Option<MaxSize>, b: Option<MaxSize>) -> Option<MaxSize> {
        let (Some(a), Some(b)) = (a, b) else {
            return None;
        };
        Some(MaxSize {
            ends: a.ends_with(&b),
            len_nibbles: a.len_nibbles + b.len_nibbles,
        })
    }

    /// Either `a` or `b`, both starting at the same place: enum variants, `Ok` or `Err`. `None` if either is unbounded.
    pub const fn one_of(a: Option<MaxSize>, b: Option<MaxSize>) -> Option<MaxSize> {
        let (Some(a), Some(b)) = (a, b) else {
            return None;
        };
        let mut ends = a.ends;
        let mut start = 0;
        while start < ends.len() {
            ends[start] = max(a.ends[start], b.ends[start]);
            start += 1;
        }
        Some(MaxSize {
            ends,
            len_nibbles: max(a.len_nibbles, b.len_nibbles),
        })
    }

    /// `count` values one after another: an array `[T; count]`, the elements of a list.
    pub const fn repeat(a: Option<MaxSize>, count: usize) -> Option<MaxSize> {
        let Some(a) = a else {
            return None;
        };
        // 1, 2, 4, .. values, those that add up to `count` one after another: a long array takes few steps
        let mut all = MaxSize::ZERO;
        let mut run = a;
        let mut left = count;
        while left > 0 {
            if left % 2 == 1 {
                all.ends = all.ends_with(&run);
            }
            left /= 2;
            if left > 0 {
                run.ends = run.ends_with(&run);
            }
        }
        all.len_nibbles = a.len_nibbles * count;
        Some(all)
    }

    /// A list or a string of at most `max_len` elements of size `item`: its length, then the elements.
    pub const fn list(item: Option<MaxSize>, max_len: usize) -> Option<MaxSize> {
        let items = if max_len == 0 && item.is_some() {
            // an empty string is aligned to a byte too
            Some(MaxSize::aligned(8, 0))
        } else {
            MaxSize::repeat(item, max_len)
        };
        MaxSize::seq(Some(MaxSize::len_slot(max_len)), items)
    }

    /// An `Unsized` value of size `inner` written as a field ([BufWriter::write](crate::BufWriter::write)): byte-aligned,
    /// its own lengths encoded at its end, and its size in bytes pushed to the parent's lengths.
    pub const fn unsized_value(inner: Option<MaxSize>) -> Option<MaxSize> {
        let Some(inner) = inner else {
            return None;
        };
        let bytes = inner.buffer_len();
        // aligned to a byte even when it is empty
        Some(MaxSize {
            len_nibbles: len_slot_nibbles(bytes),
            ..MaxSize::aligned(8, bytes * 8)
        })
    }

    /// `MAX_SIZE` of `T` written as a field with [BufWriter::write](crate::BufWriter::write): an `Unsized` `T` gets its
    /// size slot, see [unsized_value](Self::unsized_value). What a `MAX_SIZE` of a type is made of.
    pub const fn of_write<T: SerializeShrinkWrap + ?Sized>() -> Option<MaxSize> {
        if matches!(T::ELEMENT_SIZE, ElementSize::Unsized) {
            MaxSize::unsized_value(T::MAX_SIZE)
        } else {
            T::MAX_SIZE
        }
    }
}

/// [MaxSize::of_write], as a free function next to [write_pushes_len](crate::write_pushes_len).
pub const fn write_max_size<T: SerializeShrinkWrap + ?Sized>() -> Option<MaxSize> {
    MaxSize::of_write::<T>()
}
