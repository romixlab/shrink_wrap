//! `docs/wire_format.md`

use crate::figure::{Kind, Strip, byte_strips};
use hex_literal::hex;
use shrink_wrap::prelude::*;

#[test]
fn book_output_fifo_lengths() {
    let mut buf = [0u8; 16];
    // Reusing the exact bytes of the FIFO example in `docs/showcase_flags.md#lengths-at-the-back`.
    let bytes = ("abc", "de").to_ww_bytes(&mut buf).unwrap();
    assert_eq!(bytes, hex!("61 62 63 64 65 23"));
    let svg = byte_strips(
        "The FIFO of lengths",
        "Two strings written to one buffer. \"abc\" and \"de\" are written from the front, in order; their \
         lengths are written from the back, in reverse order of writing, as two nibbles sharing the last byte.",
        &[Strip {
            name: "bytes",
            bytes: bytes.to_vec(),
            fields: &[
                (24, Kind::Value, "\"abc\""),
                (16, Kind::Other, "\"de\""),
                (4, Kind::Format, "length of \"de\""),
                (4, Kind::Format, "length of \"abc\""),
            ],
        }],
    );
    book_outputs::check("wire_format/fifo_lengths.svg", &svg);
}

// --8<-- [start:simple_wr]
#[test]
fn simple_wr() {
    let mut buf = [0u8; 256];
    let mut wr = BufWriter::new(&mut buf);
    wr.write_bool(true).unwrap();
    wr.write_u8(0xaa).unwrap();
    let bytes = wr.finish().unwrap();
    assert_eq!(bytes, &[0x80, 0xaa]);
}
// --8<-- [end:simple_wr]

// --8<-- [start:simple_rd]
#[test]
fn simple_rd() {
    let bytes = [0x80u8, 0xaa];
    let mut rd = BufReader::new(&bytes);
    assert!(rd.read_bool().unwrap());
    assert_eq!(rd.read_u8().unwrap(), 0xaa);
}
// --8<-- [end:simple_rd]

// --8<-- [start:version1]
#[test]
fn version1() {
    let mut buf = [0u8; 8];
    let mut wr = BufWriter::new(&mut buf[..]);
    wr.write_bool(true).unwrap();
    wr.write_u8(0xAA).unwrap();
    let bytes = wr.finish_and_take().unwrap();
    assert_eq!(bytes, &[0x80, 0xAA]);
}
// --8<-- [end:version1]

// A later version, while the older one is still in use, adds an `Option<U6>` in the free bits.
// --8<-- [start:version1_1]
#[test]
fn version1_1() {
    let mut buf = [0u8; 8];
    let mut wr = BufWriter::new(&mut buf[..]);
    wr.write_bool(true).unwrap();
    wr.write(&Some(U6::new(5).unwrap())).unwrap();
    wr.write_u8(0xAA).unwrap();
    let bytes = wr.finish_and_take().unwrap();
    assert_eq!(bytes, &[0xC5, 0xAA]);
}
// --8<-- [end:version1_1]
