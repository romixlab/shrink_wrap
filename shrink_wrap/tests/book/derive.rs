//! `docs/derive.md`

use crate::figure::{Kind, Strip, byte_strips};
use shrink_wrap::prelude::*;

fn bytes(value: &impl SerializeShrinkWrap) -> Vec<u8> {
    let mut buf = [0u8; 32];
    value.to_ww_bytes(&mut buf).unwrap().to_vec()
}

mod tuple_and_unit {
    use super::*;

    // --8<-- [start:tuple_structs]
    #[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq))]
    pub struct Celsius(pub f32);

    #[derive_shrink_wrap(borrowed, owned, sized, derive(Debug, Clone, Copy, PartialEq))]
    pub struct Rgb(pub u8, pub u8, pub u8);

    // Also generates `PairOwned(u8, String)`.
    #[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq))]
    pub struct Pair<'i>(pub u8, pub &'i str);

    #[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq))]
    pub struct Marker;
    // --8<-- [end:tuple_structs]

    #[test]
    fn bytes_of_tuple_and_unit_structs() {
        // --8<-- [start:tuple_bytes]
        // The same bytes as an `f32`, and as three `u8`.
        assert_eq!(bytes(&Celsius(21.5)), [0x00, 0x00, 0xAC, 0x41]);
        assert_eq!(bytes(&Rgb(1, 2, 3)), [1, 2, 3]);

        // A unit struct has no fields. Between two numbers it still records a length of 0...
        assert_eq!(bytes(&(1u8, Marker, 2u8)), [0x01, 0x02, 0x00]);
        // ...and as a whole message it takes no bytes at all.
        assert_eq!(bytes(&Marker), [0u8; 0]);
        // --8<-- [end:tuple_bytes]
        assert_eq!(bytes(&Pair(7, "hi")), [0x07, b'h', b'i', 0x02]);
    }

    #[test]
    fn book_output_figure() {
        let svg = byte_strips(
            "A unit struct between two numbers",
            "The bytes 01, 02 and 00: the first number, the second number, then a nibble of padding and the nibble \
             at the back of the message that holds the length of the unit struct, 0.",
            &[Strip {
                name: "(1, Marker, 2)",
                bytes: bytes(&(1u8, Marker, 2u8)),
                fields: &[
                    (8, Kind::Value, "first number"),
                    (8, Kind::Other, "second number"),
                    (4, Kind::Padding, "padding"),
                    (4, Kind::Format, "length of Marker"),
                ],
            }],
        );
        book_outputs::check("derive/unit_struct.svg", &svg);
    }
}

mod newer_variants {
    use super::*;

    // --8<-- [start:unknown]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq), ww_repr = unib32)]
    pub enum IoError {
        InUse,
        Refused,
    }

    // A newer version of the same type, with one variant more.
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq), ww_repr = unib32)]
    pub enum IoErrorV2 {
        InUse,
        Refused,
        NoIoLevel,
    }
    // --8<-- [end:unknown]

    #[test]
    fn an_older_reader_keeps_the_discriminant() {
        // --8<-- [start:unknown_read]
        let from_newer_device = bytes(&IoErrorV2::NoIoLevel);
        let read = IoError::from_ww_bytes(&from_newer_device).unwrap();
        assert_eq!(read, IoError::Unknown(2));
        assert_eq!(read.discriminant(), 2);

        // Writing it again passes the discriminant on.
        assert_eq!(bytes(&read), from_newer_device);
        // --8<-- [end:unknown_read]
    }
}

mod generics {
    use super::*;

    // --8<-- [start:generics]
    #[derive_shrink_wrap(borrowed, owned, final_structure, derive(Debug, PartialEq))]
    pub struct Timed<T> {
        pub t: u32,
        pub value: T,
    }

    #[derive_shrink_wrap(owned, sized, derive(Debug, PartialEq))]
    pub struct Buf<const N: usize> {
        pub len: u8,
        pub data: [u8; N],
    }

    #[derive_shrink_wrap(borrowed, owned, ww_repr = u4, derive(Debug, PartialEq))]
    pub enum Reading<'i, T: Copy> {
        Value(T),
        Missing,
        Labeled { label: &'i str, value: T },
    }
    // --8<-- [end:generics]

    #[test]
    fn parameters_are_part_of_the_size() {
        // --8<-- [start:generics_bytes]
        let buf = Buf {
            len: 2,
            data: [1, 2, 3],
        };
        assert_eq!(buf.to_ww_bytes_owned().unwrap(), [0x02, 0x01, 0x02, 0x03]);
        // --8<-- [end:generics_bytes]
    }
}
