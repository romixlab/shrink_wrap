//! `docs/sparse_slots.md`

use crate::figure::{Kind, Strip, byte_strips};
use either::Either;
use hex_literal::hex;
use shrink_wrap::either_any_vec::EitherAnyVecWriter;
use shrink_wrap::option_any_vec::{
    OptionAnyVec, OptionAnyVecBuilder, OptionAnyVecWriter, PresenceMode,
};
use shrink_wrap::prelude::*;

fn three_slots(buf: &mut [u8]) -> &[u8] {
    // --8<-- [start:write]
    // The slots that are present are given first, in increasing order.
    let mut wr = OptionAnyVecWriter::new(buf, [0, 2, 3]).unwrap();
    wr.write(0, &0x2A_u8).unwrap();
    wr.write(2, &"hi").unwrap();
    wr.write(3, &true).unwrap();
    let bytes = wr.finish_and_take().unwrap();
    // --8<-- [end:write]
    bytes
}

#[test]
fn write_and_read() {
    let mut buf = [0; 64];
    let bytes = three_slots(&mut buf);
    // --8<-- [start:read]
    assert_eq!(bytes, hex!("14 b0 2a 68 69 82"));

    let vec = OptionAnyVec::new(bytes).unwrap(); // checks the header
    let mut slots = vec.iter();
    assert_eq!(slots.next::<u8>(), Ok(Some(0x2A)));
    assert_eq!(slots.next::<u16>(), Ok(None));
    assert_eq!(slots.next::<&str>(), Ok(Some("hi")));
    assert_eq!(slots.next::<bool>(), Ok(Some(true)));
    // Every slot after the last one the writer knows is absent.
    assert_eq!(slots.next::<u8>(), Ok(None));
    // --8<-- [end:read]
}

#[test]
fn nested_in_place() {
    let mut buf = [0; 64];
    // --8<-- [start:nested]
    let mut wr = BufWriter::new(&mut buf);
    let mut parent = OptionAnyVecBuilder::new(&mut wr, [0, 1]).unwrap();
    parent.write(0, &7_u8, &mut wr).unwrap();

    // Slot 1 holds a vector of its own.
    parent.start_slot(1).unwrap();
    let mut child = OptionAnyVecBuilder::new_nested(&mut wr, [2]).unwrap();
    child.write(2, &0x1234_u16, &mut wr).unwrap();
    child.finish(&mut wr).unwrap();
    parent.finish(&mut wr).unwrap();

    let bytes = wr.finish_and_take().unwrap();
    assert_eq!(bytes, hex!("02 07 13 20 34 12 04"));
    // --8<-- [end:nested]

    // --8<-- [start:nested_read]
    let parent = OptionAnyVec::new(bytes).unwrap();
    let mut slots = parent.iter();
    assert_eq!(slots.next::<u8>(), Ok(Some(7)));
    let child = slots.next::<OptionAnyVec>().unwrap().unwrap();
    assert_eq!(child.present().collect::<Vec<_>>(), [2]);
    assert_eq!(child.iter().read_slot::<u16>(2), Ok(Some(0x1234)));
    // --8<-- [end:nested_read]
}

/// The bytes of an `OptionAnyVec` of `slots` with `value` in each, in `mode` or in the smallest one.
fn option_len<T: SerializeShrinkWrap>(
    slots: &[u32],
    value: &T,
    mode: Option<PresenceMode>,
) -> usize {
    let mut buf = [0; 256];
    let present = slots.iter().copied();
    let mut wr = match mode {
        Some(mode) => OptionAnyVecWriter::new_with_mode(&mut buf, present, mode),
        None => OptionAnyVecWriter::new(&mut buf, present),
    }
    .unwrap();
    for &slot in slots {
        wr.write(slot, value).unwrap();
    }
    wr.finish_and_take().unwrap().len()
}

/// The bytes of an `EitherAnyVec` of `count` slots, of which `slots` hold `value`.
fn either_len<T: SerializeShrinkWrap>(count: u32, slots: &[u32], value: &T) -> usize {
    let mut buf = [0; 256];
    let mut wr = EitherAnyVecWriter::new(&mut buf).unwrap();
    for slot in 0..count {
        let element = if slots.contains(&slot) {
            Either::Right(value)
        } else {
            Either::Left(())
        };
        wr.write(element).unwrap();
    }
    wr.finish_and_take().unwrap().len()
}

#[test]
fn sizes_of_three_changed_properties() {
    let changed = [3, 17, 30];
    // The mode the writer picks for them, then the two others.
    assert_eq!(option_len(&changed, &1.0_f32, None), 16);
    assert_eq!(
        option_len(&changed, &1.0_f32, Some(PresenceMode::IndexList)),
        16
    );
    assert_eq!(
        option_len(&changed, &1.0_f32, Some(PresenceMode::TwoLevel)),
        17
    );
    assert_eq!(
        option_len(&changed, &1.0_f32, Some(PresenceMode::Dense)),
        18
    );
    assert_eq!(either_len(32, &changed, &1.0_f32), 16);

    // The headers of the three modes, ahead of the 12 bytes of values.
    let header = |mode| {
        let mut buf = [0; 64];
        let mut wr = OptionAnyVecWriter::new_with_mode(&mut buf, changed, mode).unwrap();
        for slot in changed {
            wr.write(slot, &0.0_f32).unwrap();
        }
        let bytes = wr.finish_and_take().unwrap();
        bytes[..bytes.len() - 12].to_vec()
    };
    assert_eq!(header(PresenceMode::TwoLevel), hex!("24 b1 04 00 20"));
    assert_eq!(header(PresenceMode::Dense), hex!("1f 31 00 04 00 20"));

    let mut buf = [0; 64];
    let mut wr = OptionAnyVecWriter::new(&mut buf, changed).unwrap();
    wr.write(3, &1.0_f32).unwrap();
    wr.write(17, &2.5_f32).unwrap();
    wr.write(30, &-3.0_f32).unwrap();
    assert_eq!(
        wr.finish_and_take().unwrap(),
        hex!("33 3d 1c 10 00 00 80 3f 00 00 20 40 00 00 40 c0")
    );
}

#[test]
fn sizes_of_other_sets() {
    let value = 1.0_f32;
    assert_eq!(option_len(&[0, 1, 2], &value, None), 13);
    assert_eq!(option_len(&[29, 30, 31], &value, None), 15);
    assert_eq!(option_len(&[3], &value, None), 6);
    assert_eq!(either_len(32, &[0, 1, 2], &value), 16);
    assert_eq!(either_len(32, &[29, 30, 31], &value), 16);
    assert_eq!(either_len(32, &[3], &value), 8);

    let wide = [3, 70, 120];
    assert_eq!(option_len(&wide, &value, None), 16);
    assert_eq!(option_len(&wide, &value, Some(PresenceMode::Dense)), 30);
    assert_eq!(either_len(128, &wide, &value), 28);

    assert_eq!(option_len(&[3, 17, 30], &true, None), 4);
    assert_eq!(either_len(32, &[3, 17, 30], &true), 7);

    let all: Vec<u32> = (0..32).collect();
    assert_eq!(option_len(&all, &value, None), 130);
}

#[test]
fn book_output_figure() {
    let mut buf = [0; 64];
    let svg = byte_strips(
        "Three present slots in an OptionAnyVec",
        "Six bytes: a header nibble with the mode and one with the number of slots, four bits that mark slots 0, 2 \
         and 3, padding, the value of slot 0, the two letters of slot 2, the bit of slot 3, padding, and the length \
         of the text in the last nibble.",
        &[Strip {
            name: "slots 0, 2, 3",
            bytes: three_slots(&mut buf).to_vec(),
            fields: &[
                (4, Kind::Format, "mode"),
                (4, Kind::Format, "slots"),
                (4, Kind::Format, "present"),
                (4, Kind::Padding, "padding"),
                (8, Kind::Value, "slot 0"),
                (16, Kind::Other, "slot 2"),
                (1, Kind::Value, "slot 3"),
                (3, Kind::Padding, "padding"),
                (4, Kind::Format, "length"),
            ],
        }],
    );
    book_outputs::check("sparse_slots/three_slots.svg", &svg);
}
