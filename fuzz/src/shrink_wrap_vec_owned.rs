#![no_main]

//! An owned `Vec<T>` of plain numbers is read with one bounds check and one copy (SW-92): for any bytes and any
//! reader state, the values (compared by their bytes) and the reader afterwards are the ones of the element by
//! element pass it replaces.

use libfuzzer_sys::fuzz_target;
use shrink_wrap::prelude::*;
use shrink_wrap::{BufReader, ElementSize, Error};

/// `Vec<T>` read as for every other `T`: the count, then every element.
struct PassVec<T>(Vec<T>);

impl<T: DeserializeShrinkWrapOwned> DeserializeShrinkWrapOwned for PassVec<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        let count = rd.read_rev_len()?;
        let mut items = vec![];
        for _ in 0..count {
            items.push(rd.read_owned()?);
        }
        Ok(PassVec(items))
    }
}

macro_rules! check {
    ($rd:expr, $($ty:ty),*) => {
        $({
            assert!(<$ty as DeserializeShrinkWrapOwned>::PLAIN_BYTES.is_some());
            let mut rd_fast = $rd;
            let mut rd_pass = $rd;
            let fast = rd_fast.read_owned::<Vec<$ty>>();
            let slow = rd_pass.read_owned::<PassVec<$ty>>().map(|v| v.0);
            let bytes = |v: Vec<$ty>| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
            assert_eq!(fast.map(bytes), slow.map(bytes));
            assert_eq!(rd_fast, rd_pass);
        })*
    };
}

fuzz_target!(|data: &[u8]| {
    // the first bytes pick what was read before the list, the rest is the buffer
    let Some((ops, buf)) = data.split_first_chunk::<4>() else {
        return;
    };
    let mut rd = BufReader::new(buf);
    for op in ops {
        match op % 8 {
            0 => drop(rd.read_bool()),
            1 => drop(rd.read_nib()),
            2 => drop(rd.read_u8()),
            3 => drop(rd.read_rev_len()),
            4 => drop(rd.read_un8(1 + (op >> 3) % 8)),
            5 => {
                if let Ok(split) = rd.split((op >> 3) as usize) {
                    rd = split;
                }
            }
            _ => {}
        }
    }
    check!(
        rd, u8, u16, u32, u64, u128, i8, i16, i32, i64, i128, f32, f64
    );
});
