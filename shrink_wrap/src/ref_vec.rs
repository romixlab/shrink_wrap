use core::fmt::{Debug, Formatter};

use crate::traits::ElementSize;
use crate::undecoded::Undecoded;
use crate::{BufReader, BufWriter, DeserializeShrinkWrap, Error, SerializeShrinkWrap};

mod builder;
pub use builder::RefVecBuilder;
#[cfg(feature = "std")]
pub use builder::RefVecBuilderOwned;

/// Zero-copy, no_std and no-alloc growable array.
///
/// Generic over any type `T`: other vectors, user defined structs with dynamic size, etc. Writing a list needs
/// [SerializeShrinkWrap] of `T`, reading one [DeserializeShrinkWrap]. A list that was read can be written too.
///
/// Write one from a slice (`RefVec::Slice`), or element by element in place with [RefVecBuilder].
#[derive(Copy, Clone)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum RefVec<'i, T> {
    Slice { slice: &'i [T] },
    Buf(RefVecBuf<'i, T>),
}

/// The elements of a [RefVec] that was read: where they are, how many, and how to decode one.
///
/// The decoder comes from the place that reads the list (or calls [new](Self::new)), so that writing a
/// [RefVec::Slice] links none.
///
/// The decoder can't be used for another type, nor with a reader that lives shorter:
/// ```compile_fail,E0308
/// use shrink_wrap::prelude::*;
///
/// fn other_type<'i>(read: RefVecBuf<'i, u8>) -> RefVecBuf<'i, bool> {
///     read
/// }
/// ```
/// ```compile_fail,E0597
/// use shrink_wrap::{BufReader, prelude::*};
///
/// let mut read: RefVecBuf<'static, &'static str> = RefVecBuf::new(BufReader::new(&[]), 0);
/// let short = [0x61u8, 0x01];
/// read = RefVecBuf::new(BufReader::new(&short), 1);
/// drop(read);
/// ```
pub struct RefVecBuf<'i, T> {
    elements: Undecoded<'i, T>,
    count: usize,
}

impl<'i, T: DeserializeShrinkWrap<'i>> RefVecBuf<'i, T> {
    /// `elements_count` elements from `buf` on. They are not checked here: one that does not decode is an error
    /// when it is iterated over or written.
    pub fn new(buf: BufReader<'i>, elements_count: usize) -> Self {
        Self {
            elements: Undecoded::elements(buf),
            count: elements_count,
        }
    }
}

impl<'i, T> RefVecBuf<'i, T> {
    /// A reader at the first element, after the length of the list.
    pub fn reader(&self) -> BufReader<'i> {
        self.elements.reader()
    }

    /// How many elements the list says it has.
    pub fn elements_count(&self) -> usize {
        self.count
    }
}

// not derived: a derive would ask for `T: Copy`
impl<T> Clone for RefVecBuf<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for RefVecBuf<'_, T> {}

#[cfg(feature = "defmt")]
impl<T> defmt::Format for RefVecBuf<'_, T> {
    fn format(&self, f: defmt::Formatter) {
        defmt::write!(
            f,
            "RefVecBuf {{ reader: {}, elements_count: {} }}",
            self.reader(),
            self.count
        );
    }
}

pub enum RefVecIter<'i, T> {
    Slice {
        slice: &'i [T],
        pos: usize,
    },
    Buf {
        buf: BufReader<'i>,
        elements_count: usize,
        pos: usize,
    },
}

impl<T> RefVec<'_, T> {
    pub const fn new() -> Self {
        Self::Slice { slice: &[] }
    }

    pub fn len(&self) -> usize {
        match self {
            RefVec::Slice { slice, .. } => slice.len(),
            RefVec::Buf(list) => list.count,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<T> Default for RefVec<'_, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'i, T> RefVec<'i, T>
where
    T: DeserializeShrinkWrap<'i>,
{
    pub fn iter(&self) -> RefVecIter<'i, T> {
        match self {
            RefVec::Slice { slice, .. } => RefVecIter::Slice { slice, pos: 0 },
            RefVec::Buf(list) => RefVecIter::Buf {
                buf: list.reader(),
                elements_count: list.count,
                pos: 0,
            },
        }
    }
}

// implementing separately because partial specialization is not yet supported
// https://github.com/rust-lang/rust/issues/31844
impl<'i> RefVec<'i, u8> {
    pub const fn new_bytes(slice: &'i [u8]) -> Self {
        RefVec::Slice { slice }
    }

    /// Write the list as `#[derive_shrink_wrap]` does for a `Vec<u8>` field of the borrowed form: the same bytes
    /// as [ser_shrink_wrap](SerializeShrinkWrap::ser_shrink_wrap), so an empty list writes no alignment either.
    pub fn ser_shrink_wrap_vec_u8(&self, wr: &mut BufWriter) -> Result<(), Error> {
        match self {
            RefVec::Slice { slice, .. } => write_plain_list(wr, slice.len(), slice),
            RefVec::Buf(list) => {
                let bytes = read_plain_list(list.reader(), list.count, 1)?;
                write_plain_list(wr, list.count, bytes)
            }
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        match self {
            RefVec::Slice { slice, .. } => slice,
            RefVec::Buf(list) => {
                // RefVec::Buf is created during deserialization, at which point it is checked that there
                // are actually element_count bytes available, see DeserializeShrinkWrap below.
                list.reader().read_raw_slice(list.count).unwrap_or(&[])
            }
        }
    }
}

impl<'i> RefVec<'i, &'i str> {
    pub fn new_str_slice(str_slice: &'i [&'i str]) -> Self {
        RefVec::Slice { slice: str_slice }
    }
}

impl<T: SerializeShrinkWrap> SerializeShrinkWrap for RefVec<'_, T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        match self {
            RefVec::Slice { slice, .. } => {
                if let Some(bytes) = plain_bytes(slice) {
                    return write_plain_list(wr, bytes.len(), bytes);
                }
                wr.write_rev_len(slice.len())?;
                for item in slice.iter() {
                    wr.write(item)?;
                }
            }
            RefVec::Buf(list) => {
                if let Some(size) = T::WRITES_PLAIN_BYTES {
                    let bytes = read_plain_list(list.reader(), list.count, size)?;
                    return write_plain_list(wr, list.count, bytes);
                }
                // Decoded and encoded again, not copied: where an element is aligned, and so how long it is, depends
                // on the bit the list starts at, and its lengths are among those of the parent. The decoder is the
                // one the list was read with, see RefVecBuf.
                wr.write_rev_len(list.count)?;
                let mut elements = list.elements;
                for _ in 0..list.count {
                    wr.write(&elements.decode()?)?;
                }
            }
        }
        Ok(())
    }
}

/// A list of `count` plain numbers (`u8`..`u128`, `i8`..`i128`, `f32`, `f64`), `bytes` being all of them: its length
/// and one copy, the same bytes as a write per element, as each aligns to a byte and then puts its own (an empty list
/// writes nothing, not even the alignment [write_raw_slice](BufWriter::write_raw_slice) would). Not generic, so every
/// such list shares it.
fn write_plain_list(wr: &mut BufWriter, count: usize, bytes: &[u8]) -> Result<(), Error> {
    wr.write_rev_len(count)?;
    if !bytes.is_empty() {
        wr.write_raw_slice(bytes)?;
    }
    Ok(())
}

/// The bytes of `count` plain numbers of `size` bytes at `rd`, none of them for an empty list, which does not align
/// either. Checked when the list was read, but not for a list made by hand. Not generic, so every list shares it.
fn read_plain_list<'i>(
    mut rd: BufReader<'i>,
    count: usize,
    size: usize,
) -> Result<&'i [u8], Error> {
    match count.checked_mul(size) {
        Some(0) => Ok(&[]),
        Some(len) => rd.read_raw_slice(len),
        None => Err(Error::OutOfBoundsReadRawSlice),
    }
}

/// `slice` as its bytes when its elements are written as one plain byte each: `WRITES_PLAIN_BYTES` is `Some(1)` (`u8`,
/// `i8`: their write aligns to a byte and puts the byte, as [write_raw_slice](BufWriter::write_raw_slice) does
/// for the whole slice) and a `T` takes one byte of memory, so every element is one initialized byte.
fn plain_bytes<T: SerializeShrinkWrap>(slice: &[T]) -> Option<&[u8]> {
    if T::WRITES_PLAIN_BYTES != Some(1) || core::mem::size_of::<T>() != 1 {
        return None;
    }
    // Safety: `T` is one byte in size, so the slice is `len` initialized bytes
    Some(unsafe { core::slice::from_raw_parts(slice.as_ptr().cast::<u8>(), slice.len()) })
}

#[cfg(feature = "std")]
impl<T: crate::SerializeShrinkWrapOwned> crate::SerializeShrinkWrapOwned for RefVec<'_, T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn ser_shrink_wrap_owned(&self, wr: &mut crate::BufWriterOwned) -> Result<(), Error> {
        match self {
            RefVec::Slice { slice, .. } => {
                wr.write_rev_len(slice.len())?;
                T::ser_elements_owned(slice, wr)?;
            }
            RefVec::Buf(list) => {
                wr.write_rev_len(list.count)?;
                if let Some(size) = T::WRITES_PLAIN_BYTES {
                    if list.count > 0 {
                        wr.write_raw_slice(read_plain_list(list.reader(), list.count, size)?)?;
                    }
                    return Ok(());
                }
                let mut elements = list.elements;
                for _ in 0..list.count {
                    wr.write(&elements.decode()?)?;
                }
            }
        }
        Ok(())
    }
}

impl<'i, T: DeserializeShrinkWrap<'i>> DeserializeShrinkWrap<'i> for RefVec<'i, T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        let elements_count = rd.read_rev_len()?;

        // save BufReader state and read out elements to advance beyond Vec
        let buf = *rd;
        // u8..u128, i8..i128, f32, f64 only (SW-37): reading one is `read_raw_slice(size)` and nothing else, so
        // all of them succeed exactly when one read of count * size bytes does, and that one leaves the reader
        // where they would (tests/ref_vec_skip.rs compares the two on result and reader state). A constant per
        // T, so every other RefVec<T> compiles to the pass alone, as before.
        //
        // Only success is decided here. An empty list reads nothing and so does not align either; a count
        // whose size overflows, or a list that is too short, goes on to the pass below, which gives the error
        // and the reader state it always gave (a failed read_raw_slice has only aligned to a byte, which the
        // first read of the pass does too).
        //
        // Not done from ElementSize::Sized { size_bits } for other types, on purpose:
        // - size_bits has no alignment padding in it, so it is not the stride of an element
        //   (`struct { a: bool, b: u8 }` is 9 bits and takes 2 bytes; bit-packed elements share bytes with each
        //   other, and the last one with the lengths read from the back);
        // - the pass is also where an element is validated (an enum's discriminant, a string's UTF-8, a nested
        //   length): skipping it would move those errors from here to the iteration.
        if let Some(size) = T::PLAIN_BYTES
            && skip_plain_list(rd, elements_count, size)
        {
            return Ok(RefVec::Buf(RefVecBuf::new(buf, elements_count)));
        }
        for _ in 0..elements_count {
            let _item: T = rd.read()?;
        }

        Ok(RefVec::Buf(RefVecBuf::new(buf, elements_count)))
    }
}

/// Whether `count` plain elements of `size` bytes are there, skipping them if so, see
/// [DeserializeShrinkWrap::PLAIN_BYTES]. Not generic, so every list of plain numbers shares it.
fn skip_plain_list(rd: &mut BufReader, count: usize, size: usize) -> bool {
    match count.checked_mul(size) {
        Some(len) => len == 0 || rd.read_raw_slice(len).is_ok(),
        None => false,
    }
}

impl core::ops::Deref for RefVec<'_, u8> {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<'i, T: DeserializeShrinkWrap<'i> + Clone> Iterator for RefVecIter<'i, T> {
    type Item = Result<T, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            RefVecIter::Slice { slice, pos } => {
                if *pos >= slice.len() {
                    return None;
                }
                let idx = *pos;
                *pos += 1;
                Some(Ok(slice[idx].clone())) // Clone requirement in multiple places only because of this line
            }
            RefVecIter::Buf {
                buf,
                elements_count,
                pos,
            } => {
                if *pos >= *elements_count {
                    return None;
                }
                *pos += 1;
                let item = buf.read();
                Some(item)
            }
        }
    }
}

impl<'i, T: DeserializeShrinkWrap<'i> + Debug + Clone> Debug for RefVec<'i, T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.write_str("[")?;
        let it = self.iter();
        let len = self.len();
        for (i, elem) in it.enumerate() {
            match elem {
                Ok(elem) => write!(f, "{elem:02X?}")?,
                Err(e) => write!(f, "{e:?}")?,
            }
            if i < len - 1 {
                f.write_str(", ")?;
            }
        }
        f.write_str("]")
    }
}

impl<'i, T: DeserializeShrinkWrap<'i> + PartialEq + Clone> PartialEq for RefVec<'i, T> {
    fn eq(&self, other: &Self) -> bool {
        let mut other = other.iter();
        for x in self.iter() {
            let Ok(x) = x else {
                return false;
            };
            let Some(y) = other.next() else {
                return false;
            };
            let Ok(y) = y else {
                return false;
            };
            if x != y {
                return false;
            }
        }
        // `self` may be a prefix of `other`
        other.next().is_none()
    }
}

impl<'i, T: DeserializeShrinkWrap<'i> + Eq + Clone> Eq for RefVec<'i, T> {}

/// Hashes the elements as [PartialEq] compares them, up to the first that doesn't decode, then their count.
impl<'i, T: DeserializeShrinkWrap<'i> + core::hash::Hash + Clone> core::hash::Hash
    for RefVec<'i, T>
{
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        let mut n = 0usize;
        for x in self.iter() {
            let Ok(x) = x else { break };
            x.hash(state);
            n += 1;
        }
        state.write_usize(n);
    }
}

#[cfg(test)]
mod tests {
    use crate::ref_vec::RefVec;
    use crate::traits::ElementSize;
    use crate::un::U7;
    use crate::{BufReader, BufWriter, DeserializeShrinkWrap, Error, SerializeShrinkWrap};
    use hex_literal::hex;

    #[test]
    fn eq_needs_the_same_length() {
        let (a, b) = ([1u16, 2], [1u16, 2, 3]);
        let short = RefVec::Slice { slice: &a[..] };
        let long = RefVec::Slice { slice: &b[..] };
        assert!(short != long && long != short);
        assert!(RefVec::<u16>::Slice { slice: &[] } != short);
        assert!(
            short
                == RefVec::Slice {
                    slice: &[1u16, 2][..]
                }
        );
    }

    #[test]
    fn hash_follows_eq() {
        use core::hash::BuildHasher;
        let state = std::collections::hash_map::RandomState::new();
        let h = |v: &RefVec<'_, u8>| state.hash_one(v);
        let buf = [0xAB, 0xCD, 0x02];
        let read: RefVec<'_, u8> = BufReader::new(&buf).read().unwrap();
        let slice = RefVec::Slice {
            slice: &[0xABu8, 0xCD][..],
        };
        assert!(read == slice);
        assert_eq!(h(&read), h(&slice));
        assert_ne!(
            h(&slice),
            h(&RefVec::Slice {
                slice: &[0xABu8][..]
            })
        );
    }

    #[test]
    fn read_vec_sized() {
        let buf = [0xAB, 0xCD, 0x02];
        let mut rd = BufReader::new(&buf);
        let arr: RefVec<'_, u8> = rd.read().unwrap();
        let mut iter = arr.iter();
        assert_eq!(iter.next(), Some(Ok(0xAB)));
        assert_eq!(iter.next(), Some(Ok(0xCD)));
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn write_vec_sized() {
        let mut buf = [0u8; 64];
        let mut wr = BufWriter::new(&mut buf);
        let arr = RefVec::Slice {
            slice: &[0xABu8, 0xCD],
        };
        wr.write(&arr).unwrap();
        assert_eq!(wr.finish(), Ok(&[0xAB, 0xCD, 0x02][..]));
    }

    #[test]
    fn read_vec_unsized() {
        #[derive(Clone, PartialEq, Debug)]
        struct Old {
            byte: u8,
        }
        impl<'i> DeserializeShrinkWrap<'i> for Old {
            const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

            fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
                Ok(Old { byte: rd.read()? })
            }
        }

        let buf = [0xAB, 0x12, 0x34, 0x56, 0xCD, 0x78, 0x02, 0x42];
        let mut rd = BufReader::new(&buf);
        let arr: RefVec<'_, Old> = rd.read().unwrap();
        let mut iter = arr.iter();
        assert_eq!(iter.next(), Some(Ok(Old { byte: 0xAB })));
        assert_eq!(iter.next(), Some(Ok(Old { byte: 0xCD })));
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn write_vec_unsized() {
        let mut buf = [0u8; 64];
        let mut wr = BufWriter::new(&mut buf);

        #[derive(Clone)]
        struct Evolved<'i> {
            byte: u8,
            additional_data: &'i [u8],
        }
        impl SerializeShrinkWrap for Evolved<'_> {
            const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

            fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
                wr.write_u8(self.byte)?;
                wr.write_raw_slice(self.additional_data)
            }
        }
        impl<'i> DeserializeShrinkWrap<'i> for Evolved<'i> {
            const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

            fn des_shrink_wrap<'di>(_rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
                unimplemented!()
            }
        }

        let arr = RefVec::Slice {
            slice: &[
                Evolved {
                    byte: 0xAB,
                    additional_data: &[0x12, 0x34, 0x56],
                },
                Evolved {
                    byte: 0xCD,
                    additional_data: &[0x78],
                },
            ],
        };
        wr.write(&arr).unwrap();
        assert_eq!(
            wr.finish(),
            Ok(&[0xAB, 0x12, 0x34, 0x56, 0xCD, 0x78, 0x02, 0x42][..])
        );
    }

    #[test]
    fn string_sanity() {
        // &str and String are Unsized
        const _: () = assert!(
            matches!(
                <Vec<&str> as SerializeShrinkWrap>::ELEMENT_SIZE,
                ElementSize::UnsizedFinalStructure
            ),
            "Vec<Unsized> must be UnsizedFinalStructure"
        );
        const _: () = assert!(
            matches!(
                <Vec<String> as SerializeShrinkWrap>::ELEMENT_SIZE,
                ElementSize::UnsizedFinalStructure
            ),
            "Vec<Unsized> must be UnsizedFinalStructure"
        );
    }

    #[test]
    fn vec_vec_string() {
        let arr = vec![vec!["a", "bc"], vec!["def", "ghij"], vec!["klmno"]];
        let mut buf = [0u8; 64];
        let mut wr = BufWriter::new(&mut buf);
        wr.write(&arr).unwrap();
        let buf = wr.finish_and_take().unwrap();
        assert_eq!(
            buf,
            hex!(
                "616263"
                "6465666768696A"
                "6B6C6D6E6F"
                "0 5 1 4 3 2 2 1 2 3"
            )
        );

        let mut rd = BufReader::new(buf);
        let arr_des: Vec<Vec<String>> = rd.read().unwrap();
        assert_eq!(arr, arr_des);

        // deserialize without alloc
        let mut rd = BufReader::new(buf);
        let arr_des: RefVec<'_, RefVec<'_, &str>> = rd.read().unwrap();
        let mut iter = arr_des.iter();
        let mut iter0 = iter.next().unwrap().unwrap().iter();
        assert_eq!(iter0.next(), Some(Ok("a")));
        assert_eq!(iter0.next(), Some(Ok("bc")));
        assert_eq!(iter0.next(), None);
        let mut iter1 = iter.next().unwrap().unwrap().iter();
        assert_eq!(iter1.next(), Some(Ok("def")));
        assert_eq!(iter1.next(), Some(Ok("ghij")));
        assert_eq!(iter1.next(), None);
        let mut iter2 = iter.next().unwrap().unwrap().iter();
        assert_eq!(iter2.next(), Some(Ok("klmno")));
        assert_eq!(iter2.next(), None);

        // serialize without alloc
        let arr_ref = RefVec::Slice {
            slice: &[
                RefVec::Slice {
                    slice: &["a", "bc"],
                },
                RefVec::Slice {
                    slice: &["def", "ghij"],
                },
                RefVec::Slice { slice: &["klmno"] },
            ],
        };
        let mut buf2 = [0u8; 64];
        let mut wr = BufWriter::new(&mut buf2);
        wr.write(&arr_ref).unwrap();
        let buf_ref = wr.finish_and_take().unwrap();
        assert_eq!(buf, buf_ref);
    }

    #[test]
    fn vec_u7() {
        let arr = vec![
            Some(U7::new(1).unwrap()),
            Some(U7::new(2).unwrap()),
            Some(U7::new(3).unwrap()),
            None,
        ];
        let mut buf = [0u8; 64];
        let mut wr = BufWriter::new(&mut buf);
        wr.write(&arr).unwrap();
        let buf = wr.finish_and_take().unwrap();
        println!("{:02X?}", buf);
        assert_eq!(buf, hex!("81 82 83 04"));
    }
}
