//! `docs/showcase.md`, `docs/showcase_flags.md` and `docs/showcase_borrow.md`

use crate::figure::{Kind, Strip, byte_strips};
use hex_literal::hex;
use shrink_wrap::Error;
use shrink_wrap::buf_writer::BufWriterState;
use shrink_wrap::prelude::*;
use shrink_wrap::tail_bytes::TailBytes;

mod bits {
    use super::*;

    #[test]
    fn bits_share_a_byte() {
        let mut buf = [0u8; 8];
        // --8<-- [start:bits]
        let mut wr = BufWriter::new(&mut buf);
        wr.write_bool(true).unwrap(); // 1 bit
        wr.write(&U2::new(3).unwrap()).unwrap(); // 2 bits
        wr.write(&U1::new(1).unwrap()).unwrap(); // 1 bit
        let bytes = wr.finish().unwrap();
        // 1, 11 and 1 use four bits, and the rest is padding.
        assert_eq!(bytes, [0b1111_0000]);
        // --8<-- [end:bits]

        // --8<-- [start:eight_bools]
        let flags = (true, false, true, false, true, true, false, false);
        assert_eq!(flags.to_ww_bytes(&mut buf).unwrap(), [0b1010_1100]);
        // --8<-- [end:eight_bools]
    }

    // --8<-- [start:i2c]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq, Eq, Copy, Clone), ww_repr = u1, self_describing)]
    pub enum I2cAddress {
        Seven(U7),
        Ten(U10),
    }
    // --8<-- [end:i2c]

    #[test]
    fn i2c_address() {
        let mut buf = [0u8; 8];
        // --8<-- [start:i2c_bytes]
        let seven = I2cAddress::Seven(U7::new(0x50).unwrap());
        // 0 1010000: 8 bits
        assert_eq!(seven.to_ww_bytes(&mut buf).unwrap(), [0x50]);
        let ten = I2cAddress::Ten(U10::new(0x3ff).unwrap());
        // 1 1111111111 00000: 11 bits and padding
        assert_eq!(ten.to_ww_bytes(&mut buf).unwrap(), [0xff, 0xe0]);
        // --8<-- [end:i2c_bytes]
    }

    // --8<-- [start:frame]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq, Clone, Copy), ww_repr = u1, sized)]
    pub enum Offset {
        Up(U7),
        Signed(I7),
    }

    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq, Clone, Copy), ww_repr = u2, sized)]
    pub enum Reg {
        Wide { addr: U10, write: bool, len: U3 },
        Narrow { addr: U12, bank: I2 },
        Idle(U14),
    }

    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq, Clone, Copy), sized)]
    pub struct Frame {
        pub kind: U3,
        pub offset: Offset,
        pub reg: Reg,
        pub tail: I5,
    }
    // --8<-- [end:frame]

    #[test]
    fn book_output_figure() {
        let mut buf = [0u8; 8];
        let frame = Frame {
            kind: U3::new(0b101).unwrap(),
            offset: Offset::Signed(I7::minus_one()),
            reg: Reg::Wide {
                addr: U10::new(0x2aa).unwrap(),
                write: true,
                len: U3::new(5).unwrap(),
            },
            tail: I5::new(-16).unwrap(),
        };
        let svg = byte_strips(
            "A frame of 32 bits",
            "Four bytes: three bits of kind, the offset with its tag bit and seven bits, the register with its two \
             tag bits, ten bits of address, a write bit and three bits of length, and five bits of tail.",
            &[Strip {
                name: "Frame",
                bytes: frame.to_ww_bytes(&mut buf).unwrap().to_vec(),
                fields: &[
                    (3, Kind::Value, "kind"),
                    (1, Kind::Format, "tag"),
                    (7, Kind::Other, "offset"),
                    (2, Kind::Format, "tag"),
                    (10, Kind::Value, "addr"),
                    (1, Kind::Other, "write"),
                    (3, Kind::Value, "len"),
                    (5, Kind::Other, "tail"),
                ],
            }],
        );
        book_outputs::check("showcase/frame.svg", &svg);
    }

    #[test]
    fn a_frame_of_32_bits() {
        let mut buf = [0u8; 8];
        // --8<-- [start:frame_bytes]
        let frame = Frame {
            kind: U3::new(0b101).unwrap(),
            offset: Offset::Signed(I7::minus_one()),
            reg: Reg::Wide {
                addr: U10::new(0x2aa).unwrap(),
                write: true,
                len: U3::new(5).unwrap(),
            },
            tail: I5::new(-16).unwrap(),
        };
        // 101 1 1111111 00 1010101010 1 101 10000
        assert_eq!(
            frame.to_ww_bytes(&mut buf).unwrap(),
            [0xbf, 0xe5, 0x55, 0xb0]
        );
        // --8<-- [end:frame_bytes]
    }
}

mod numbers {
    use super::*;

    #[test]
    fn nibble_numbers() {
        let mut buf = [0u8; 16];
        // --8<-- [start:unib]
        assert_eq!(UNib32(0).to_ww_bytes(&mut buf).unwrap(), [0x00]); // 1 nibble
        assert_eq!(UNib32(7).to_ww_bytes(&mut buf).unwrap(), [0x70]); // 1 nibble, the most
        assert_eq!(UNib32(8).to_ww_bytes(&mut buf).unwrap(), [0x81]); // 2 nibbles
        assert_eq!(UNib32(0o777).to_ww_bytes(&mut buf).unwrap(), [0xff, 0x70]); // 3 nibbles
        // --8<-- [end:unib]
        // --8<-- [start:inib]
        assert_eq!(INib32(0).to_ww_bytes(&mut buf).unwrap(), [0x00]);
        assert_eq!(INib32(-1).to_ww_bytes(&mut buf).unwrap(), [0x10]);
        assert_eq!(INib32(1).to_ww_bytes(&mut buf).unwrap(), [0x20]);
        assert_eq!(INib32(-4).to_ww_bytes(&mut buf).unwrap(), [0x70]); // the most for 1 nibble
        assert_eq!(INib32(4).to_ww_bytes(&mut buf).unwrap(), [0x81]); // 2 nibbles
        // --8<-- [end:inib]
        // --8<-- [start:char]
        assert_eq!('a'.to_ww_bytes(&mut buf).unwrap(), [0x9c, 0x10]); // U+0061, 3 nibbles
        assert_eq!('α'.to_ww_bytes(&mut buf).unwrap(), [0x9e, 0xe1]); // U+03B1, 4 nibbles
        assert_eq!('😀'.to_ww_bytes(&mut buf).unwrap(), [0x88, 0x8b, 0xf3]); // U+1F600, 6 nibbles
        // a surrogate is not a scalar value
        assert_eq!(
            char::from_ww_bytes(&[0x88, 0x8c, 0xd1]),
            Err(ShrinkWrapError::InvalidChar)
        );
        // --8<-- [end:char]
    }

    #[test]
    fn byte_numbers() {
        let mut buf = [0u8; 16];
        // --8<-- [start:uvlq]
        assert_eq!(UVlq32(0).to_ww_bytes(&mut buf).unwrap(), [0x00]);
        assert_eq!(UVlq32(127).to_ww_bytes(&mut buf).unwrap(), [0x7f]); // the most for 1 byte
        assert_eq!(UVlq32(128).to_ww_bytes(&mut buf).unwrap(), [0x81, 0x00]);
        assert_eq!(
            UVlq32(u32::MAX).to_ww_bytes(&mut buf).unwrap(),
            [0x8f, 0xff, 0xff, 0xff, 0x7f] // 5 bytes
        );
        // --8<-- [end:uvlq]
        // --8<-- [start:uvlq64]
        assert_eq!(
            UVlq64(u64::MAX).to_ww_bytes(&mut buf).unwrap(),
            [0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f] // 10 bytes
        );
        // --8<-- [end:uvlq64]
        // --8<-- [start:ivlq]
        assert_eq!(IVlq64(0).to_ww_bytes(&mut buf).unwrap(), [0x00]);
        assert_eq!(IVlq64(-1).to_ww_bytes(&mut buf).unwrap(), [0x01]);
        assert_eq!(IVlq64(63).to_ww_bytes(&mut buf).unwrap(), [0x7e]);
        assert_eq!(IVlq64(-64).to_ww_bytes(&mut buf).unwrap(), [0x7f]); // the most for 1 byte
        assert_eq!(IVlq64(64).to_ww_bytes(&mut buf).unwrap(), [0x81, 0x00]);
        // --8<-- [end:ivlq]
    }

    // --8<-- [start:backfill]
    #[derive_shrink_wrap(borrowed)]
    pub struct Message<'i> {
        // It has to be the first field, so that the bytes in front of it can be dropped.
        pub seq: UVlq32Backfill,
        pub payload: &'i str,
    }
    // --8<-- [end:backfill]

    #[test]
    fn backfill_a_number_known_late() {
        let mut buf = [0u8; 32];
        // --8<-- [start:backfill_bytes]
        let message = Message {
            seq: UVlq32Backfill(0),
            payload: "ab",
        };
        let len = message.to_ww_bytes(&mut buf).unwrap().len();
        // The number still takes 5 bytes: 80 80 80 80 00 61 62 02
        assert_eq!(&buf[..len], hex!("80 80 80 80 00 61 62 02"));

        // Once the number is known, it goes in and the unused bytes are dropped.
        let bytes = UVlq32Backfill::backfill(&mut buf[..len], 300).unwrap();
        assert_eq!(bytes, hex!("82 2c 61 62 02"));
        // --8<-- [end:backfill_bytes]
    }
}

mod flags {
    use super::*;

    #[test]
    fn option_is_a_flag_and_a_payload() {
        let mut buf = [0u8; 16];
        // --8<-- [start:stacked]
        let mut wr = BufWriter::new(&mut buf);
        wr.write_bool(true).unwrap(); // 1 bit
        wr.write(&Some(U6::new(5).unwrap())).unwrap(); // 1 bit of flag and 6 of value
        wr.write_u8(0xAA).unwrap(); // starts a fresh byte
        assert_eq!(wr.finish().unwrap(), [0xC5, 0xAA]);
        // --8<-- [end:stacked]
    }

    // --8<-- [start:speed]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq), ww_repr = u2, sized)]
    pub enum Speed3 {
        Slow,
        Medium,
        Fast,
    }
    // --8<-- [end:speed]

    #[test]
    fn discriminant_width() {
        let mut buf = [0u8; 8];
        // --8<-- [start:speed_bytes]
        assert_eq!(Speed3::Slow.to_ww_bytes(&mut buf).unwrap(), [0b00_000000]);
        assert_eq!(Speed3::Fast.to_ww_bytes(&mut buf).unwrap(), [0b10_000000]);
        // --8<-- [end:speed_bytes]
        // --8<-- [start:option_bool]
        // 1 bit
        assert_eq!(None::<bool>.to_ww_bytes(&mut buf).unwrap(), [0b0_0000000]);
        // 2 bits
        assert_eq!(Some(false).to_ww_bytes(&mut buf).unwrap(), [0b10_000000]);
        assert_eq!(Some(true).to_ww_bytes(&mut buf).unwrap(), [0b11_000000]);
        // --8<-- [end:option_bool]
    }

    // --8<-- [start:timezone]
    #[derive_shrink_wrap(borrowed, derive(Copy, Clone, Debug, PartialEq), ww_repr = u3, self_describing)]
    pub enum Offset {
        Plus1,
        Plus2,
        Minus5,
    }

    #[derive_shrink_wrap(borrowed, derive(Copy, Clone, Debug, PartialEq), self_describing, ww_repr = u1)]
    pub enum Timezone {
        Utc,           // costs 1 bit
        Other(Offset), // costs 1 bit and the bits of the offset
    }
    // --8<-- [end:timezone]

    #[test]
    fn a_default_case_costs_one_bit() {
        let mut buf = [0u8; 8];
        assert_eq!(Timezone::Utc.to_ww_bytes(&mut buf).unwrap(), [0b0_0000000]);
        assert_eq!(
            Timezone::Other(Offset::Minus5)
                .to_ww_bytes(&mut buf)
                .unwrap(),
            [0b1010_0000]
        );
    }

    // --8<-- [start:flag]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
    pub struct Release<'i> {
        pub major: UNib32,
        pub minor: UNib32,
        pub patch: UNib32,
        // The presence flag of the second `build` field is written here.
        #[flag]
        pub build: bool,
        pub pre: Option<&'i str>,
        pub build: Option<&'i str>,
    }
    // --8<-- [end:flag]

    #[test]
    fn flags_next_to_other_small_fields() {
        let mut buf = [0u8; 32];
        // --8<-- [start:flag_bytes]
        let plain = Release {
            major: UNib32(0),
            minor: UNib32(1),
            patch: UNib32(2),
            build: None,
            pre: None,
        };
        // Three nibbles and two flag bits, with padding.
        assert_eq!(plain.to_ww_bytes(&mut buf).unwrap(), hex!("01 20"));

        let full = Release {
            pre: Some("pre"),
            build: Some("build"),
            ..plain
        };
        // The nibbles and two flags, then the two strings, then their lengths.
        assert_eq!(
            full.to_ww_bytes(&mut buf).unwrap(),
            hex!("01 2C 707265 6275696C64 5 3")
        );
        // --8<-- [end:flag_bytes]
    }

    #[test]
    fn lengths_go_to_the_back() {
        let mut buf = [0u8; 16];
        // --8<-- [start:fifo]
        let bytes = ("abc", "de").to_ww_bytes(&mut buf).unwrap();
        // a b c d e, then the lengths of "de" and "abc" as nibbles
        assert_eq!(bytes, hex!("61 62 63 64 65 23"));
        // --8<-- [end:fifo]
    }
}

mod borrow {
    use super::*;

    #[test]
    fn zero_copy_list() {
        let mut buf = [0u8; 16];
        // --8<-- [start:ref_vec]
        let bytes = RefVec::new_bytes(&[0xAA, 0xBB, 0xCC])
            .to_ww_bytes(&mut buf)
            .unwrap();
        assert_eq!(bytes, [0xAA, 0xBB, 0xCC, 0x03]);

        // Reading keeps a reference into the buffer and decodes items as you iterate.
        let list = RefVec::<u8>::from_ww_bytes(bytes).unwrap();
        assert_eq!(
            list.iter().collect::<Result<Vec<_>, _>>().unwrap(),
            [0xAA, 0xBB, 0xCC]
        );
        // --8<-- [end:ref_vec]
    }

    // --8<-- [start:tail_bytes]
    #[derive_shrink_wrap(borrowed, derive(Debug))]
    pub struct Request<'i> {
        pub seq: u16,
        // The last field, so no length is written for it.
        pub arguments: TailBytes<'i>,
    }
    // --8<-- [end:tail_bytes]

    #[test]
    fn the_last_field_needs_no_length() {
        let mut buf = [0u8; 16];
        // --8<-- [start:tail_bytes_bytes]
        let request = Request {
            seq: 7,
            arguments: TailBytes(&[1, 2, 3]),
        };
        assert_eq!(
            request.to_ww_bytes(&mut buf).unwrap(),
            hex!("07 00 01 02 03")
        );
        // --8<-- [end:tail_bytes_bytes]
    }

    // --8<-- [start:ref_box]
    #[derive_shrink_wrap(owned(feature = "std"), derive(Debug, PartialEq, Clone))]
    pub struct Linked<'i> {
        pub a: u8,
        pub next: Option<RefBox<'i, Linked<'i>>>,
    }
    // --8<-- [end:ref_box]

    #[test]
    fn a_type_that_contains_itself() {
        let mut buf = [0u8; 16];
        // --8<-- [start:ref_box_bytes]
        let linked = Linked {
            a: 1,
            next: Some(RefBox::new(&Linked { a: 2, next: None })),
        };
        // a = 1, a flag that is set, a = 2, a flag that is not, and the length of the inner one
        assert_eq!(
            linked.to_ww_bytes(&mut buf).unwrap(),
            hex!("01 80 02 00 02")
        );
        // --8<-- [end:ref_box_bytes]
    }

    // --8<-- [start:ty]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq, Clone), ww_repr = nib)]
    pub enum Ty<'i> {
        U8,
        U32,
        Str,
        Vec(RefBox<'i, Ty<'i>>), // Vec<T>, with T described by the same type
        Option(RefBox<'i, Ty<'i>>), // Option<T>
        Tuple(RefVec<'i, Ty<'i>>), // a collection needs no RefBox
    }
    // --8<-- [end:ty]

    #[test]
    fn describing_types_with_types() {
        let mut buf = [0u8; 16];
        // --8<-- [start:ty_bytes]
        // The type `Vec<Option<u8>>`
        let inner = Ty::U8;
        let option = Ty::Option(RefBox::new(&inner));
        let vec_of_option = Ty::Vec(RefBox::new(&option));
        let bytes = vec_of_option.to_ww_bytes(&mut buf).unwrap();
        assert_eq!(bytes, [0x30, 0x40, 0x00, 0x01, 0x03]);

        // Nothing but the outer variant is decoded yet.
        let read = Ty::from_ww_bytes(bytes).unwrap();
        let Ty::Vec(element) = &read else {
            panic!("a vector")
        };
        // `read()` decodes one level at a time.
        assert_eq!(element.read().unwrap(), option);
        // --8<-- [end:ty_bytes]
    }

    // --8<-- [start:patch_types]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq), ww_repr = nib, discriminants)]
    pub enum Event<'i> {
        Started,
        Failed { code: u8 },
        Message(&'i str),
    }
    // --8<-- [end:patch_types]

    // --8<-- [start:patch]
    /// Writes the kind of an event after its payload.
    pub struct KindPatch {
        placeholder: BufWriterState,
    }

    impl KindPatch {
        pub fn new(wr: &mut BufWriter<'_>) -> Result<Self, Error> {
            // Remember where the discriminant goes and write a placeholder.
            let placeholder = wr.save_state();
            wr.write_nib_masked(0)?;
            Ok(Self { placeholder })
        }

        pub fn finish(self, kind: EventDiscriminants, wr: &mut BufWriter<'_>) -> Result<(), Error> {
            // Remember where the payload ended, patch the placeholder, and go back.
            let end = wr.save_state();
            wr.restore_state(self.placeholder);
            wr.write_nib_masked(kind.discriminant())?;
            wr.restore_state(end);
            Ok(())
        }
    }
    // --8<-- [end:patch]

    #[test]
    fn patch_a_discriminant_after_the_payload() {
        let mut buf = [0u8; 16];
        // --8<-- [start:patch_use]
        let mut wr = BufWriter::new(&mut buf);
        let patch = KindPatch::new(&mut wr).unwrap();
        // The payload is written before the kind is known.
        wr.write_u8(42).unwrap();
        patch.finish(EventDiscriminants::Failed, &mut wr).unwrap();
        let patched = wr.finish().unwrap().to_vec();

        // The same bytes as writing the whole event.
        let mut whole = [0u8; 16];
        let expected = Event::Failed { code: 42 }.to_ww_bytes(&mut whole).unwrap();
        assert_eq!(patched, expected);
        // --8<-- [end:patch_use]
    }
}
