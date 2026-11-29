//! `docs/layouts.md`, `docs/fixed_layout.md`, `docs/head_tail.md` and `docs/sparse.md`

use crate::figure::{Kind, Strip, byte_strips};
use hex_literal::hex;
use shrink_wrap::fixed_layout::FixedLayout;
use shrink_wrap::head_tail::List;
use shrink_wrap::prelude::*;

mod fixed {
    use super::*;

    // --8<-- [start:fixed]
    #[derive_shrink_wrap(borrowed, fixed_layout, derive(Clone, Copy, Debug, PartialEq))]
    pub struct Inner {
        pub id: u8,
    }

    #[derive_shrink_wrap(borrowed, fixed_layout, derive(Clone, Copy, Debug, PartialEq))]
    pub struct Header {
        pub urgent: bool,
        pub retries: U3,
        pub count: u16,
        pub inner: Inner,
        // Only the last field may have a length that varies.
        pub extra: Option<u16>,
    }
    // --8<-- [end:fixed]

    pub fn header() -> Header {
        Header {
            urgent: true,
            retries: U3::new(5).unwrap(),
            count: 0x1234,
            inner: Inner { id: 9 },
            extra: Some(0xBEEF),
        }
    }

    #[test]
    fn offsets() {
        // --8<-- [start:offsets]
        assert_eq!(Header::URGENT_BIT_OFFSET, 0);
        assert_eq!(Header::RETRIES_BIT_OFFSET, 1);
        assert_eq!(Header::COUNT_OFFSET, 1);
        assert_eq!(Header::INNER_OFFSET, 3);
        assert_eq!(Header::MIN_LEN, 5);
        assert_eq!(Header::ENCODED_LEN, 7);
        // --8<-- [end:offsets]
    }

    #[test]
    fn same_bytes_both_ways() {
        let mut buf = [0; 16];
        // --8<-- [start:both_ways]
        let value = header();
        let bytes = value.to_ww_bytes(&mut buf).unwrap();

        // The fast path reads at constant offsets, the regular one field after field.
        assert_eq!(Header::from_fixed(bytes), Ok(value));
        assert_eq!(Header::from_ww_bytes(bytes), Ok(value));
        assert_eq!(value.fixed_len(), bytes.len());
        // --8<-- [end:both_ways]
        assert_eq!(bytes, hex!("d0 34 12 09 80 ef be"));
    }

    #[test]
    fn book_output_c_reader() {
        let mut reader = String::new();
        Header::write_c("demo_", &mut reader).unwrap();
        // The page shows the constants; each also has a function that reads the field.
        let constants: String = reader
            .lines()
            .filter(|line| line.starts_with("#define"))
            .map(|line| format!("{line}\n"))
            .collect();
        book_outputs::check("fixed_layout/header_constants.h", &constants);
    }

    #[test]
    fn book_output_figure() {
        let mut buf = [0; 16];
        let svg = byte_strips(
            "A header with a fixed layout",
            "Seven bytes: the urgent bit and the three bits of retries with padding, the count 1234, the id 9 of the \
             inner type, the presence bit of extra with padding, and the number BEEF.",
            &[Strip {
                name: "Header",
                bytes: header().to_ww_bytes(&mut buf).unwrap().to_vec(),
                fields: &[
                    (1, Kind::Value, "urgent"),
                    (3, Kind::Other, "retries"),
                    (4, Kind::Padding, "padding"),
                    (16, Kind::Value, "count"),
                    (8, Kind::Other, "inner.id"),
                    (1, Kind::Format, "extra?"),
                    (7, Kind::Padding, "padding"),
                    (16, Kind::Value, "extra"),
                ],
            }],
        );
        book_outputs::check("fixed_layout/header.svg", &svg);
    }
}

mod head_and_tail {
    use super::*;

    // --8<-- [start:head_tail]
    #[derive_shrink_wrap(borrowed, fixed_layout, derive(Clone, Copy, Debug, PartialEq))]
    pub struct Wave {
        pub line: u8,
        pub delay: u16,
    }

    #[derive_shrink_wrap(head_tail, derive(Clone, Copy, Debug, PartialEq))]
    pub struct Transmit<'i> {
        pub channel: u8,
        pub glitch: Option<Wave>,
        pub errors: List<'i, u16>,
        pub name: &'i str,
        pub defer: bool,
    }
    // --8<-- [end:head_tail]

    fn transmit(errors: &[u16]) -> Transmit<'_> {
        Transmit {
            channel: 7,
            glitch: Some(Wave {
                line: 1,
                delay: 0x0304,
            }),
            errors: List::new(errors),
            name: "tx",
            defer: true,
        }
    }

    #[test]
    fn head_then_tail() {
        let mut buf = [0; 32];
        // --8<-- [start:head_tail_round_trip]
        let value = transmit(&[0x0A0B]);
        let written = value.to_head_tail(&mut buf).unwrap();
        let bytes = &buf[..written];
        assert_eq!(Transmit::from_head_tail(bytes), Ok(value));
        // --8<-- [end:head_tail_round_trip]
        // --8<-- [start:head_tail_bytes]
        assert_eq!(
            bytes,
            // head: channel, glitch present, 1 error, 2 bytes of name, defer
            hex!("07 80 01 00 02 00 80" "01 04 03 0b 0a 74 78")
        );
        // --8<-- [end:head_tail_bytes]
    }

    #[test]
    fn view_reads_in_place() {
        let mut buf = [0; 32];
        let written = transmit(&[0x0A0B]).to_head_tail(&mut buf).unwrap();
        // --8<-- [start:view]
        let view = Transmit::view(&buf[..written]).unwrap();
        assert_eq!(view.channel(), 7);
        assert!(view.defer());
        assert_eq!(view.errors().iter().next(), Some(Ok(0x0A0B)));
        assert_eq!(view.name(), "tx");
        // --8<-- [end:view]
    }

    #[test]
    fn book_output_figure() {
        let mut buf = [0; 32];
        let written = transmit(&[0x0A0B]).to_head_tail(&mut buf).unwrap();
        let svg = byte_strips(
            "A head of constant length and the tail after it",
            "The head is seven bytes: the channel, the bit that says glitch is present, the count of errors, the \
             length of the name and the defer bit. The tail holds the glitch, the error 0A0B and the two letters \
             of the name.",
            &[Strip {
                name: "Transmit",
                bytes: buf[..written].to_vec(),
                fields: &[
                    (8, Kind::Value, "channel"),
                    (1, Kind::Format, "glitch?"),
                    (7, Kind::Padding, "padding"),
                    (16, Kind::Format, "errors"),
                    (16, Kind::Format, "name length"),
                    (1, Kind::Other, "defer"),
                    (7, Kind::Padding, "padding"),
                    (24, Kind::Value, "glitch"),
                    (16, Kind::Other, "error"),
                    (16, Kind::Value, "name"),
                ],
            }],
        );
        book_outputs::check("head_tail/transmit.svg", &svg);
    }
}

mod sparse {
    use super::*;

    // --8<-- [start:sparse]
    #[derive_shrink_wrap(owned, derive(Debug, PartialEq, Default), sparse)]
    pub struct MotorUpdate<'i> {
        pub speed: Option<u16>,    // slot 0
        pub name: Option<&'i str>, // slot 1
        #[slot = 5]
        pub current: Option<f32>, // slot 5: slots 2 to 4 are never present
        pub on: Option<bool>,      // slot 6
    }
    // --8<-- [end:sparse]

    fn bytes(value: &MotorUpdateOwned) -> Vec<u8> {
        value.to_ww_bytes_owned().unwrap()
    }

    #[test]
    fn only_present_fields_are_written() {
        // --8<-- [start:sparse_bytes]
        let two = MotorUpdateOwned {
            speed: Some(1500),
            on: Some(true),
            ..Default::default()
        };
        assert_eq!(bytes(&two), hex!("17 82 dc 05 80"));

        let all = MotorUpdateOwned {
            speed: Some(1500),
            name: Some("L".into()),
            current: Some(1.5),
            on: Some(true),
        };
        assert_eq!(bytes(&all), hex!("17 c6 dc 05 4c 00 00 c0 3f 81"));

        let one = MotorUpdateOwned {
            speed: Some(1500),
            ..Default::default()
        };
        assert_eq!(bytes(&one), hex!("01 dc 05"));
        assert_eq!(bytes(&MotorUpdateOwned::default()), [0u8; 0]);
        // --8<-- [end:sparse_bytes]
    }

    #[test]
    fn book_output_figure() {
        let two = MotorUpdateOwned {
            speed: Some(1500),
            on: Some(true),
            ..Default::default()
        };
        let svg = byte_strips(
            "A sparse struct with two fields present",
            "Five bytes: the mode and the number of slots, a presence bit for each of the seven slots and a padding \
             bit, the speed 1500, and the bit of the on field.",
            &[Strip {
                name: "speed and on",
                bytes: bytes(&two),
                fields: &[
                    (4, Kind::Format, "mode"),
                    (4, Kind::Format, "slots"),
                    (7, Kind::Format, "present"),
                    (1, Kind::Padding, ""),
                    (16, Kind::Value, "speed"),
                    (1, Kind::Other, "on"),
                    (7, Kind::Padding, "padding"),
                ],
            }],
        );
        book_outputs::check("sparse/motor.svg", &svg);
    }
}

mod niche {
    use super::*;

    // --8<-- [start:niche]
    #[derive_shrink_wrap(borrowed, sized, ww_repr = u4, derive(Debug, PartialEq))]
    pub enum Handle {
        A,
        B,
    }

    #[derive_shrink_wrap(borrowed, self_describing, ww_repr = unib32, derive(Debug, PartialEq))]
    pub enum Tagged {
        Unit,
        Exact(Handle),
    }

    #[derive_shrink_wrap(borrowed, self_describing, ww_repr = unib32, niche, derive(Debug, PartialEq))]
    pub enum Packed {
        Unit,
        Exact(Handle),
    }
    // --8<-- [end:niche]

    #[test]
    fn the_tag_moves_into_the_spare_values() {
        // --8<-- [start:niche_sizes]
        assert_eq!(size_of::<Tagged>(), 8);
        assert_eq!(size_of::<Packed>(), 1);

        // The bytes are the same.
        let mut tagged = [0; 4];
        let mut packed = [0; 4];
        assert_eq!(
            Tagged::Exact(Handle::B).to_ww_bytes(&mut tagged).unwrap(),
            Packed::Exact(Handle::B).to_ww_bytes(&mut packed).unwrap()
        );
        // --8<-- [end:niche_sizes]
    }
}
