#![no_main]

//! `RefVec<T>` of plain numbers finds its end without decoding the elements (SW-37): for any bytes and any
//! reader state, the result and the reader afterwards are the ones of the decode pass it replaces.
//!
//! A list that was read is written back (SW-94), of plain numbers and of other elements: wherever it goes, the bytes
//! are the ones of its elements decoded and written one by one.

use libfuzzer_sys::fuzz_target;
use shrink_wrap::prelude::*;
use shrink_wrap::{BufReader, BufWriter, Error};

/// The decode pass, as `RefVec<T>` does it for every other `T`, one nesting level down as `read` reads it there.
fn pass<'i, T: DeserializeShrinkWrap<'i>>(
    rd: &mut BufReader<'i>,
) -> Result<(BufReader<'i>, usize), Error> {
    let count = rd.read_rev_len()?;
    let start = rd.with_max_depth(rd.depth_left() - 1);
    for _ in 0..count {
        let _item: T = rd.read()?;
    }
    Ok((start, count))
}

fn check<'i, T: DeserializeShrinkWrap<'i> + Clone + 'i>(rd: BufReader<'i>) {
    assert!(T::PLAIN_BYTES.is_some());
    let mut rd_skip = rd;
    let mut rd_pass = rd;
    let skip = rd_skip.read::<RefVec<'i, T>>().map(|list| match list {
        RefVec::Buf(list) => (list.reader(), list.elements_count()),
        RefVec::Slice { .. } => unreachable!(),
    });
    assert_eq!(skip, pass::<T>(&mut rd_pass));
    assert_eq!(rd_skip, rd_pass);
    if let Ok((start, count)) = skip {
        let mut walk = start;
        for _ in 0..count {
            walk.read::<T>().expect("element of a decoded list");
        }
        assert_eq!(walk.pos(), rd_skip.pos());
    }
}

/// `lead_bits` bits and a length, then what `write` writes. The bytes, or the first error.
fn written(
    lead_bits: usize,
    buf: &mut [u8],
    write: impl FnOnce(&mut BufWriter) -> Result<(), Error>,
) -> Result<Vec<u8>, Error> {
    let mut wr = BufWriter::new(buf);
    for _ in 0..lead_bits {
        wr.write_bool(true)?;
    }
    wr.write_rev_len(lead_bits)?;
    write(&mut wr)?;
    Ok(wr.finish_and_take()?.to_vec())
}

fn check_write_back<'i, T>(mut rd: BufReader<'i>)
where
    T: SerializeShrinkWrap + DeserializeShrinkWrap<'i> + Clone + 'i,
{
    let Ok(list) = rd.read::<RefVec<'i, T>>() else {
        return;
    };
    let mut buf = [0u8; 16384];
    for lead_bits in [0, 3, 7] {
        let back = written(lead_bits, &mut buf, |wr| list.ser_shrink_wrap(wr));
        let each = written(lead_bits, &mut buf, |wr| {
            wr.write_rev_len(list.len())?;
            for item in list.iter() {
                wr.write(&item?)?;
            }
            Ok(())
        });
        // which error a full buffer gives depends on the size of the write
        assert_eq!(back.is_ok(), each.is_ok());
        if let (Ok(back), Ok(each)) = (back, each) {
            assert_eq!(back, each);
        }
    }
}

/// A value in a box: read, it is copied, and that is the value encoded again. The bytes may be of any other type.
fn check_box<'i, T>(mut rd: BufReader<'i>)
where
    T: SerializeShrinkWrap + DeserializeShrinkWrap<'i> + 'i,
{
    // any bytes in a box: written, the reader of the copy gets them and nothing else
    let bytes = rd;
    let value = rd.read::<T>();
    let (mut buf, mut again) = ([0u8; 16384], [0u8; 16384]);
    if let Ok(first) = &value
        && let Ok(canonical) = RefBox::new(first).to_ww_bytes(&mut buf)
    {
        let read = RefBox::<T>::Buf {
            buf: BufReader::new(canonical),
        };
        for lead_bits in [0, 1, 4, 7] {
            let copied = written(lead_bits, &mut again, |wr| wr.write(&read));
            let encoded = written(lead_bits, &mut again, |wr| {
                wr.write(&RefBox::Ref { value: first })
            });
            assert_eq!(copied, encoded);
        }
    }
    let raw = RefBox::<T>::Buf { buf: bytes };
    let whole = bytes.pos().1 == 7;
    let copy = written(0, &mut again, |wr| wr.write(&raw));
    if !whole {
        assert!(copy.is_err());
    } else if let Ok(copy) = copy {
        let mut back = BufReader::new(&copy);
        assert_eq!(back.read_rev_len(), Ok(0));
        let Ok(RefBox::Buf { buf }) = back.read::<RefBox<'_, u8>>() else {
            panic!("the size of the copy is written with it");
        };
        assert_eq!(buf.bytes_left(), bytes.bytes_left());
    }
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
    check::<u8>(rd);
    check::<u16>(rd);
    check::<u32>(rd);
    check::<u64>(rd);
    check::<u128>(rd);
    check::<i8>(rd);
    check::<i16>(rd);
    check::<i32>(rd);
    check::<i64>(rd);
    check::<i128>(rd);
    check::<f32>(rd);
    check::<f64>(rd);
    check_write_back::<u8>(rd);
    check_write_back::<u32>(rd);
    check_write_back::<f64>(rd);
    check_write_back::<bool>(rd);
    check_write_back::<U3>(rd);
    check_write_back::<(bool, u8)>(rd);
    check_write_back::<Option<UNib32>>(rd);
    check_write_back::<&str>(rd);
    check_write_back::<RefVec<'_, &str>>(rd);
    check_box::<bool>(rd);
    check_box::<Nibble>(rd);
    check_box::<Option<UNib32>>(rd);
    check_box::<&str>(rd);
    check_box::<(bool, u8, &str)>(rd);
    check_box::<RefVec<'_, u8>>(rd);
    check_box::<RefVec<'_, &str>>(rd);
    check_box::<RefVec<'_, Option<RefBox<'_, (bool, &str)>>>>(rd);
});
