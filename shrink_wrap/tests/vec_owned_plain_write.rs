//! An owned `Vec<T>` and a `RefVec<T>` of `u8`..`u128`, `i8`..`i128`, `f32`, `f64` are written in one copy (SW-93).
//! That must not be observable: the bytes and the writer's position are the ones of a write per element, also after
//! bits that leave the writer off a byte boundary, and with more values after the list.

use shrink_wrap::prelude::*;
use shrink_wrap::{BufReader, BufWriterOwned};

/// `lead_bits` bits, what `write` writes, a bit and a byte, with the position right after `write`.
fn written(lead_bits: u32, write: impl Fn(&mut BufWriterOwned)) -> (Vec<u8>, (usize, u8)) {
    let mut wr = BufWriterOwned::new();
    for _ in 0..lead_bits {
        wr.write_bool(true).unwrap();
    }
    write(&mut wr);
    let pos = wr.pos();
    wr.write_bool(true).unwrap();
    wr.write_u8(0xA5).unwrap();
    (wr.finish_and_take().unwrap(), pos)
}

fn same_as_a_write_per_element<T>(values: &[T])
where
    T: SerializeShrinkWrapOwned + for<'i> DeserializeShrinkWrap<'i> + Clone,
{
    let name = std::any::type_name::<T>();
    for lead_bits in [0, 1, 4, 7, 8, 9] {
        for len in [0, 1, 2, values.len()] {
            let items = &values[..len];
            let at = format!("{len} of {name} after {lead_bits} bits");
            let want = written(lead_bits, |wr| {
                wr.write_rev_len(len).unwrap();
                for item in items {
                    wr.write(item).unwrap();
                }
            });
            let owned = written(lead_bits, |wr| wr.write(&items.to_vec()).unwrap());
            assert_eq!(owned, want, "Vec, {at}");
            let slice = RefVec::Slice { slice: items };
            let from_slice = written(lead_bits, |wr| wr.write(&slice).unwrap());
            assert_eq!(from_slice, want, "RefVec of a slice, {at}");

            // read back from its bytes, then written again
            let bytes = items.to_vec().to_ww_bytes_owned().unwrap();
            let read: RefVec<'_, T> = BufReader::new(&bytes).read().unwrap();
            let from_bytes = written(lead_bits, |wr| wr.write(&read).unwrap());
            assert_eq!(from_bytes, want, "RefVec of bytes, {at}");
        }
    }
}

macro_rules! check {
    ($($t:ty),*) => {
        $(same_as_a_write_per_element::<$t>(
            &(0..40u8).map(|i| <$t>::MAX / (i + 1) as $t).collect::<Vec<_>>(),
        );)*
    };
}

#[test]
fn integers() {
    check!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);
}

/// The bits of every float are kept, those of a NaN too.
#[test]
fn floats() {
    check!(f32, f64);
    same_as_a_write_per_element(&[f32::from_bits(0x7FC0_1234), -0.0, f32::INFINITY]);
    same_as_a_write_per_element(&[f64::from_bits(0x7FF8_0000_0000_1234), -0.0, f64::MIN]);
}

/// Elements that are not plain keep a write each: bits packed, strings with their sizes.
#[test]
fn other_elements() {
    same_as_a_write_per_element(&[true, false, true]);
    let texts = vec![String::from("a"), String::from("bcd")];
    let bytes = texts.to_ww_bytes_owned().unwrap();
    let read = Vec::<String>::from_ww_bytes_owned(&bytes).unwrap();
    assert_eq!(read, texts);
}
