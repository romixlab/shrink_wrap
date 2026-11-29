//! `docs/in_place_lists.md`

use crate::figure::{Kind, Strip, byte_strips};
use hex_literal::hex;
use shrink_wrap::prelude::*;

// --8<-- [start:sample]
/// Stands in for a 12-bit analog-to-digital converter.
fn read_channel(channel: u16) -> U12 {
    U12::new(0x023 + channel * 0x100).expect("12 bits")
}
// --8<-- [end:sample]

fn three_samples(buf: &mut [u8]) -> &[u8] {
    // --8<-- [start:samples]
    let mut wr = BufWriter::new(buf);
    wr.write_u8(7).unwrap();

    let mut samples = RefVecBuilder::<U12>::new(&mut wr).unwrap();
    for channel in 0..3 {
        samples.push(&mut wr, &read_channel(channel)).unwrap();
    }
    samples.finish(&mut wr).unwrap();

    wr.write_bool(true).unwrap();
    let bytes = wr.finish_and_take().unwrap();
    // --8<-- [end:samples]
    bytes
}

#[test]
fn bit_packed_samples() {
    let mut buf = [0; 16];
    let bytes = three_samples(&mut buf);
    // --8<-- [start:samples_bytes]
    assert_eq!(bytes, hex!("07 02 31 23 22 38 03"));
    // --8<-- [end:samples_bytes]
}

#[test]
fn nested_lists() {
    let mut buf = [0; 32];
    let mut wr = BufWriter::new(&mut buf);
    // --8<-- [start:nested]
    let groups: [&[&str]; 2] = [&["a", "bc"], &["d"]];

    let mut outer = RefVecBuilder::<RefVec<&str>>::new(&mut wr).unwrap();
    for group in groups {
        outer
            .push_with(&mut wr, |wr| {
                let mut inner = RefVecBuilder::<&str>::new(wr)?;
                inner.extend(wr, group)?;
                inner.finish(wr)
            })
            .unwrap();
    }
    outer.finish(&mut wr).unwrap();

    assert_eq!(wr.finish_and_take().unwrap(), hex!("61 62 63 64 11 21 22"));
    // --8<-- [end:nested]
}

#[test]
fn byte_blob() {
    let mut buf = [0; 32];
    let mut wr = BufWriter::new(&mut buf);
    // --8<-- [start:blob]
    let mut blob = RefVecBuilder::<u8>::new(&mut wr).unwrap();
    blob.write_bytes_with(&mut wr, |wr| {
        wr.write(&"hi")?;
        wr.write_u8(0x42)
    })
    .unwrap();
    blob.finish(&mut wr).unwrap();
    wr.write_u8(0x99).unwrap();

    assert_eq!(wr.finish_and_take().unwrap(), hex!("68 69 42 02 99 04"));
    // --8<-- [end:blob]
}

#[test]
fn book_output_figure() {
    let mut buf = [0; 16];
    let svg = byte_strips(
        "A list of three 12-bit samples written in place",
        "Seven bytes: the number 7, the samples 023, 123 and 223 packed bit after bit, the flag, padding, and the \
         count of the list, 3, in the last nibble.",
        &[Strip {
            name: "message",
            bytes: three_samples(&mut buf).to_vec(),
            fields: &[
                (8, Kind::Value, "7"),
                (12, Kind::Other, "sample 0"),
                (12, Kind::Value, "sample 1"),
                (12, Kind::Other, "sample 2"),
                (1, Kind::Value, "flag"),
                (3, Kind::Padding, "padding"),
                (4, Kind::Padding, "padding"),
                (4, Kind::Format, "count"),
            ],
        }],
    );
    book_outputs::check("in_place_lists/samples.svg", &svg);
}
