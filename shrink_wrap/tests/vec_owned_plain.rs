//! An owned `Vec<T>` of `u8`..`u128`, `i8`..`i128`, `f32`, `f64` is read with one bounds check and one copy (SW-92).
//! That must not be observable: for every input the result (the values or the error) and the whole reader state
//! afterwards are the ones of the element by element pass, which is kept here as [PassVec] to compare against.
//! Every other `Vec<T>` reserves no more than its input can hold.

use shrink_wrap::prelude::*;
use shrink_wrap::{BufReader, BufWriterOwned, ElementSize, Error};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The system allocator, keeping the size of the largest allocation asked for since [Largest::reset]. nextest runs
/// each test in a process of its own, so only the test that resets it reads it.
struct Largest;

static LARGEST: AtomicUsize = AtomicUsize::new(0);

impl Largest {
    fn reset() {
        LARGEST.store(0, Ordering::SeqCst);
    }

    fn get() -> usize {
        LARGEST.load(Ordering::SeqCst)
    }
}

// SAFETY: every call is forwarded to `System` unchanged; the counter has no effect on the memory handed out.
unsafe impl GlobalAlloc for Largest {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LARGEST.fetch_max(layout.size(), Ordering::SeqCst);
        // SAFETY: the caller's contract for `alloc` is passed on as it is
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by `System` with `layout`, through `alloc` or `realloc` above
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LARGEST.fetch_max(new_size, Ordering::SeqCst);
        // SAFETY: the caller's contract for `realloc` is passed on as it is
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Largest = Largest;

/// `Vec<T>` as it was read before SW-92, and still is for every other `T`: the count, then every element.
struct PassVec<T>(Vec<T>);

impl<T: DeserializeShrinkWrapOwned> DeserializeShrinkWrapOwned for PassVec<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        let elements_count = rd.read_rev_len()?;
        let mut items = vec![];
        for _ in 0..elements_count {
            items.push(rd.read_owned()?);
        }
        Ok(PassVec(items))
    }
}

/// The plain numbers, compared by their bytes (a float NaN is not equal to itself).
trait Plain: DeserializeShrinkWrapOwned + SerializeShrinkWrap + Copy {
    fn bytes(self) -> Vec<u8>;
    fn from_index(i: usize) -> Self;
}

macro_rules! plain {
    ($($ty:ty),*) => {
        $(impl Plain for $ty {
            fn bytes(self) -> Vec<u8> {
                self.to_le_bytes().to_vec()
            }
            fn from_index(i: usize) -> Self {
                i as $ty
            }
        })*
    };
}
plain!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64);

fn bytes_of<T: Plain>(values: &[T]) -> Vec<Vec<u8>> {
    values.iter().map(|v| v.bytes()).collect()
}

/// Read a `Vec<T>` from a copy of `rd` both ways and compare everything. Returns the count when it was read.
fn check<T: Plain>(rd: BufReader<'_>, what: &str) -> Result<usize, Error> {
    let size =
        <T as DeserializeShrinkWrapOwned>::PLAIN_BYTES.expect("only called for the types in scope");
    assert_eq!(
        <T as DeserializeShrinkWrapOwned>::ELEMENT_SIZE,
        ElementSize::Sized {
            size_bits: size * 8
        }
    );
    let mut rd_fast = rd;
    let mut rd_pass = rd;
    let fast = rd_fast.read_owned::<Vec<T>>();
    let pass = rd_pass.read_owned::<PassVec<T>>().map(|v| v.0);
    let ty = core::any::type_name::<T>();
    assert_eq!(
        fast.as_deref().map(bytes_of),
        pass.as_deref().map(bytes_of),
        "{ty}: result, {what}"
    );
    assert_eq!(rd_fast, rd_pass, "{ty}: reader after, {what}");
    fast.map(|v| v.len())
}

/// Runs `$body` with `$T` being every type in scope, and proves at compile time that each of them is.
macro_rules! for_each_plain {
    (|$T:ident| $body:block) => {
        for_each_plain!(@types $T $body; u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64);
    };
    (@types $T:ident $body:block; $($ty:ty),*) => {
        $({
            const _: () = assert!(
                <$ty as DeserializeShrinkWrapOwned>::PLAIN_BYTES.unwrap() == size_of::<$ty>()
            );
            #[allow(dead_code)]
            type $T = $ty;
            $body
        })*
    };
}

/// `count` elements of `size` bytes (a counter as content), then the count as it is written at the back.
fn list_bytes(count: usize, size: usize) -> Vec<u8> {
    let mut wr = BufWriterOwned::new();
    wr.write_rev_len(count).unwrap();
    for i in 0..count * size {
        wr.write_u8(i as u8).unwrap();
    }
    wr.finish_and_take().unwrap()
}

#[test]
fn scope_is_exactly_the_plain_primitives() {
    assert_eq!(<bool as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<Nibble as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<U7 as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<UNib32 as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<String as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(
        <Option<u8> as DeserializeShrinkWrapOwned>::PLAIN_BYTES,
        None
    );
    assert_eq!(<[u8; 4] as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<(u8, u8) as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<Vec<u8> as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<Box<u8> as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<Byte as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(<Kind as DeserializeShrinkWrapOwned>::PLAIN_BYTES, None);
    assert_eq!(
        <bool as DeserializeShrinkWrapOwned>::vec_from_plain_bytes(&[1]),
        None
    );
    for_each_plain!(|T| {
        assert!(<T as DeserializeShrinkWrapOwned>::PLAIN_BYTES.is_some());
    });
}

#[test]
fn plain_bytes_are_little_endian_values() {
    assert_eq!(
        u8::vec_from_plain_bytes(&[1, 2, 0xFF]),
        Some(vec![1, 2, 0xFF])
    );
    assert_eq!(
        u16::vec_from_plain_bytes(&[1, 2, 3, 4]),
        Some(vec![0x0201, 0x0403])
    );
    assert_eq!(i32::vec_from_plain_bytes(&[0xFF; 4]), Some(vec![-1]));
    assert_eq!(
        f32::vec_from_plain_bytes(&1.5f32.to_le_bytes()),
        Some(vec![1.5])
    );
    assert_eq!(u16::vec_from_plain_bytes(&[]), Some(vec![]));
    // not a whole number of values
    assert_eq!(u16::vec_from_plain_bytes(&[1, 2, 3]), None);
    assert_eq!(u128::vec_from_plain_bytes(&[0; 15]), None);
}

#[test]
fn round_trip() {
    for_each_plain!(|T| {
        for count in [0, 1, 2, 7, 300] {
            let values: Vec<T> = (0..count).map(T::from_index).collect();
            let bytes = values.to_ww_bytes_owned().unwrap();
            let back = Vec::<T>::from_ww_bytes_owned(&bytes).unwrap();
            assert_eq!(bytes_of(&back), bytes_of(&values));
        }
    });
}

#[test]
fn counts_zero_one_many() {
    for_each_plain!(|T| {
        let size = size_of::<T>();
        for count in [0, 1, 2, 7, 8, 9, 63, 64, 300] {
            let buf = list_bytes(count, size);
            let rd = BufReader::new(&buf);
            assert_eq!(check::<T>(rd, &format!("count {count}")), Ok(count));
        }
    });
}

#[test]
fn truncated() {
    for_each_plain!(|T| {
        let size = size_of::<T>();
        for count in [1, 2, 7, 8, 9, 300] {
            let full = list_bytes(count, size);
            // one byte short, one element short, only the count left, and everything in between for small lists
            let mut cuts = vec![1, size, count * size];
            if count * size <= 64 {
                cuts.extend(1..=count * size);
            }
            for cut in cuts {
                let buf = &full[cut..];
                let res = check::<T>(BufReader::new(buf), &format!("count {count}, {cut} short"));
                let expected = if size == 1 {
                    Error::OutOfBoundsReadU8
                } else {
                    Error::OutOfBoundsReadRawSlice
                };
                assert_eq!(res, Err(expected), "count {count}, {cut} short");
            }
        }
    });
}

#[test]
fn huge_count() {
    // counts whose size in bytes does not fit the buffer by far, or overflows a 32-bit usize (a count of the
    // wire is at most u32::MAX, so count * size overflows only there)
    for count in [
        u16::MAX as usize,
        0x1000_0000,
        0x7FFF_FFFF,
        0x8000_0000,
        u32::MAX as usize,
    ] {
        let mut wr = BufWriterOwned::new();
        wr.write_rev_len(count).unwrap();
        for i in 0..40u8 {
            wr.write_u8(i).unwrap();
        }
        let buf = wr.finish_and_take().unwrap();
        for_each_plain!(|T| {
            let res = check::<T>(BufReader::new(&buf), &format!("count {count}"));
            assert!(res.is_err(), "count {count}");
        });
    }
}

#[test]
fn mid_byte_start() {
    // a list after 1 to 8 bits: the first element aligns to the next byte, an empty list does not
    for_each_plain!(|T| {
        let size = size_of::<T>();
        for count in [0, 1, 5] {
            for bits in 0..=8 {
                let mut wr = BufWriterOwned::new();
                for bit in 0..bits {
                    wr.write_bool(bit % 2 == 0).unwrap();
                }
                wr.write_rev_len(count).unwrap();
                for i in 0..count * size {
                    wr.write_u8(i as u8).unwrap();
                }
                wr.write_bool(true).unwrap();
                wr.write_u8(0xAA).unwrap();
                let full = wr.finish_and_take().unwrap();

                for cut in 0..=1 {
                    // cut: the same with the last data byte missing
                    let mut buf = full.clone();
                    if cut == 1 {
                        buf.remove(buf.len() - 2);
                    }
                    let mut rd = BufReader::new(&buf);
                    for _ in 0..bits {
                        rd.read_bool().unwrap();
                    }
                    let what = format!("count {count} after {bits} bits, cut {cut}");
                    let res = check::<T>(rd, &what);
                    if cut == 0 {
                        assert_eq!(res, Ok(count), "{what}");
                        // what follows the list reads as written
                        let mut rd_after = rd;
                        let _: Vec<T> = rd_after.read_owned().unwrap();
                        assert_eq!(rd_after.read_bool(), Ok(true), "{what}");
                        assert_eq!(rd_after.read_u8(), Ok(0xAA), "{what}");
                    }
                }
            }
        }
    });
}

#[test]
fn shared_last_byte() {
    // The reverse length region and the data meet: lists that end right where the lengths begin, with one and
    // with two length nibbles taken from the back.
    for_each_plain!(|T| {
        let size = size_of::<T>();
        for (a, b) in [(0, 0), (1, 0), (0, 1), (2, 3), (7, 7), (9, 1), (70, 600)] {
            let mut wr = BufWriterOwned::new();
            wr.write_rev_len(a).unwrap();
            for i in 0..a * size {
                wr.write_u8(i as u8).unwrap();
            }
            wr.write_rev_len(b).unwrap();
            for i in 0..b * size {
                wr.write_u8(i as u8).unwrap();
            }
            let full = wr.finish_and_take().unwrap();
            for cut in 0..=full.len().min(3 * size) {
                let buf = &full[cut..];
                let rd = BufReader::new(buf);
                let what = format!("lists {a} + {b}, {cut} short");
                let first = check::<T>(rd, &what);
                if let Ok(count) = first {
                    let mut rd = rd;
                    let _: Vec<T> = rd.read_owned().unwrap();
                    let second = check::<T>(rd, &what);
                    if cut == 0 {
                        assert_eq!((count, second), (a, Ok(b)), "{what}");
                    }
                } else {
                    assert_ne!(cut, 0, "{what}");
                }
            }
        }
    });
}

#[derive_shrink_wrap(owned, derive(Debug, PartialEq, Clone, Copy), sized)]
struct Byte {
    value: u8,
}

#[derive_shrink_wrap(owned, derive(Debug, PartialEq, Clone, Copy), ww_repr = u8, sized)]
enum Kind {
    A,
    B,
}

#[test]
fn out_of_scope_types_still_validate() {
    // an enum of one byte looks like a u8 on the wire, but 7 is not a variant
    let buf = [0, 1, 7, 3];
    assert!(Vec::<Kind>::from_ww_bytes_owned(&buf).is_err());
    assert_eq!(Vec::<u8>::from_ww_bytes_owned(&buf), Ok(vec![0, 1, 7]));
    let list = Vec::<Byte>::from_ww_bytes_owned(&buf).unwrap();
    let values: Vec<u8> = list.iter().map(|b| b.value).collect();
    assert_eq!(values, [0, 1, 7]);
    assert_eq!(
        Vec::<Byte>::from_ww_bytes_owned(&[0, 1, 3]),
        Err(Error::OutOfBoundsReadU8)
    );
}

#[derive_shrink_wrap(owned, derive(Debug, PartialEq, Clone))]
struct BigOwned {
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    name: String,
}

#[test]
fn huge_count_of_other_types_does_not_allocate_it() {
    // with a capacity of the count, each of these would ask for gigabytes and abort the test
    for count in [0x1000_0000, 0x7FFF_FFFF, u32::MAX as usize] {
        let mut wr = BufWriterOwned::new();
        wr.write_rev_len(count).unwrap();
        for i in 0..40u8 {
            wr.write_u8(i).unwrap();
        }
        let buf = wr.finish_and_take().unwrap();
        assert!(
            Vec::<BigOwned>::from_ww_bytes_owned(&buf).is_err(),
            "{count}"
        );
        assert!(
            Vec::<(u64, u64)>::from_ww_bytes_owned(&buf).is_err(),
            "{count}"
        );
        assert!(
            Vec::<Vec<u64>>::from_ww_bytes_owned(&buf).is_err(),
            "{count}"
        );
        assert!(Vec::<bool>::from_ww_bytes_owned(&buf).is_err(), "{count}");
    }
}

#[test]
fn reserve_covers_a_list_of_sized_elements() {
    // a list of `Sized` elements no larger in memory than on the wire gets all of its capacity up front
    let values: Vec<(u16, u16)> = (0..100).map(|i| (i, i * 3)).collect();
    let bytes = values.to_ww_bytes_owned().unwrap();
    let back = Vec::<(u16, u16)>::from_ww_bytes_owned(&bytes).unwrap();
    assert_eq!(back, values);
    assert_eq!(back.capacity(), values.len());
    // bit-packed elements, 8 per byte: the reserve stops at the input's size in bytes, the list grows past it
    let flags: Vec<bool> = (0..77).map(|i| i % 5 == 0).collect();
    let bytes = flags.to_ww_bytes_owned().unwrap();
    let back = Vec::<bool>::from_ww_bytes_owned(&bytes).unwrap();
    assert_eq!(back, flags);
}

#[test]
fn reserve_is_bounded_by_the_input_size() {
    // A large input with a huge count of a large unsized element: the reserve would be bits_left * size_of::<T>()
    // (about 450 MB here) if every element were assumed to take one bit. No allocation may be larger than the input.
    let input_len = 1 << 20;
    for count in [0x10_0000, 0x1000_0000, u32::MAX as usize] {
        let mut wr = BufWriterOwned::new();
        wr.write_rev_len(count).unwrap();
        wr.write_raw_slice(&vec![0xA5; input_len]).unwrap();
        let buf = wr.finish_and_take().unwrap();
        Largest::reset();
        let res = Vec::<BigOwned>::from_ww_bytes_owned(&buf);
        let largest = Largest::get();
        assert!(res.is_err(), "{count}");
        assert!(
            largest <= buf.len(),
            "count {count}: an allocation of {largest} bytes for {} bytes of input",
            buf.len()
        );
    }
}

#[derive_shrink_wrap(owned, derive(Debug, PartialEq, Clone))]
struct ListsOwned {
    flag: bool,
    bytes: Vec<u8>,
    after: u8,
    words: Vec<u32>,
    floats: Vec<f64>,
    last: bool,
}

#[test]
fn inside_a_struct() {
    for (n, m) in [(0, 0u32), (1, 0), (0, 1), (3, 2), (9, 70), (1000, 300)] {
        let value = ListsOwned {
            flag: true,
            bytes: (0..n).map(|i| i as u8).collect(),
            after: 0x5A,
            words: (0..m).map(|i| i.wrapping_mul(0x0101_0101)).collect(),
            floats: (0..m).map(|i| i as f64 / 3.0).collect(),
            last: true,
        };
        let bytes = value.to_ww_bytes_owned().unwrap();
        assert_eq!(ListsOwned::from_ww_bytes_owned(&bytes), Ok(value.clone()));
        // every truncation from the front and the back fails cleanly or reads something
        for i in 0..bytes.len() {
            let _ = ListsOwned::from_ww_bytes_owned(&bytes[i..]);
            let _ = ListsOwned::from_ww_bytes_owned(&bytes[..i]);
        }
    }
}

/// xorshift64*: a fixed seed keeps a failure reproducible.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 33) as usize % n
    }
}

/// A reader over `buf` in a random state: some bits, nibbles, bytes or lengths already read, or a split of it.
fn random_reader<'i>(rng: &mut Rng, buf: &'i [u8]) -> BufReader<'i> {
    let mut rd = BufReader::new(buf);
    for _ in 0..rng.below(5) {
        // errors are fine here: they are one more state to start from
        match rng.below(6) {
            0 => {
                let _ = rd.read_bool();
            }
            1 => {
                let _ = rd.read_nib();
            }
            2 => {
                let _ = rd.read_u8();
            }
            3 => {
                let _ = rd.read_rev_len();
            }
            4 => {
                let _ = rd.read_un8(1 + rng.below(8) as u8);
            }
            _ => {
                let len = rng.below(buf.len() + 2);
                if let Ok(split) = rd.split(len) {
                    rd = split;
                }
            }
        }
    }
    rd
}

#[test]
fn random_buffers() {
    let mut rng = Rng(0x5357_3932_0000_0001);
    let mut decoded = 0;
    for round in 0..20_000 {
        let len = rng.below(if round % 8 == 0 { 400 } else { 40 });
        let mut buf: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        // random lengths are large more often than not: make half of them small, so lists decode too
        if round % 2 == 0 {
            for byte in buf.iter_mut().rev().take(2) {
                *byte &= 0x77;
            }
        }
        let rd = random_reader(&mut rng, &buf);
        for_each_plain!(|T| {
            if check::<T>(rd, &format!("round {round}, {buf:02x?}")).is_ok() {
                decoded += 1;
            }
        });
    }
    // the loop is worth something only if both outcomes happen
    assert!(decoded > 25_000, "{decoded} lists decoded");
}
