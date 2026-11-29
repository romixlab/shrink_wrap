//! `docs/size_assumptions.md`

use crate::figure::{Kind, Strip, byte_strips};
use shrink_wrap::ElementSize;
use shrink_wrap::prelude::*;

// --8<-- [start:types]
#[derive_shrink_wrap(borrowed, derive(Debug, PartialEq), ww_repr = u2)]
enum SpeedUnsized {
    Slow,
    Medium,
    Fast,
    Turbo,
}

#[derive_shrink_wrap(borrowed, derive(Debug, PartialEq), ww_repr = u2, sized)]
enum SpeedSized {
    Slow,
    Medium,
    Fast,
    Turbo,
}

// A `sized` field: its 2 bits are known up front, so the next field packs into the same byte.
#[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
struct PayloadWithSized {
    speed: SpeedSized,
    after: bool,
}

// An evolvable field: the struct stores a length for it, and the next field starts on a fresh byte.
#[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
struct PayloadWithUnsized {
    speed: SpeedUnsized,
    after: bool,
}
// --8<-- [end:types]

fn bytes(value: &impl SerializeShrinkWrap) -> Vec<u8> {
    let mut buf = [0u8; 8];
    value.to_ww_bytes(&mut buf).unwrap().to_vec()
}

#[test]
fn compact_and_not() {
    // --8<-- [start:bytes]
    // Two `sized` values pack into 2 + 2 bits of one byte.
    assert_eq!(bytes(&(SpeedSized::Slow, SpeedSized::Turbo)), [0x30]);

    // An evolvable value on its own needs no length, since nothing follows it.
    assert_eq!(bytes(&SpeedUnsized::Turbo), [0xC0]);

    // 0b11_1_00000: `Turbo` (11), then `after` (1), then padding.
    let packed = PayloadWithSized {
        speed: SpeedSized::Turbo,
        after: true,
    };
    assert_eq!(bytes(&packed), [0xE0]);

    // `speed` is padded to its own byte. `after` starts the next one and shares it
    // with the length of `speed` (1), which leaves 3 bits unused.
    let evolvable = PayloadWithUnsized {
        speed: SpeedUnsized::Turbo,
        after: true,
    };
    assert_eq!(bytes(&evolvable), [0xC0, 0x81]);
    // --8<-- [end:bytes]
}

#[test]
fn element_sizes() {
    assert_eq!(
        <SpeedSized as SerializeShrinkWrap>::ELEMENT_SIZE,
        ElementSize::Sized { size_bits: 2 }
    );
    assert_eq!(
        <SpeedUnsized as SerializeShrinkWrap>::ELEMENT_SIZE,
        ElementSize::Unsized
    );
}

#[test]
fn book_output_figure() {
    let packed = PayloadWithSized {
        speed: SpeedSized::Turbo,
        after: true,
    };
    let evolvable = PayloadWithUnsized {
        speed: SpeedUnsized::Turbo,
        after: true,
    };
    let svg = byte_strips(
        "A sized and an evolvable field",
        "With a sized enum, the two bits of the enum and the flag after it share one byte, E0. With an evolvable \
         enum, the first byte, C0, holds the enum padded to a byte, and the second, 81, holds the flag and a nibble \
         with the length 1.",
        &[
            Strip {
                name: "sized",
                bytes: bytes(&packed),
                fields: &[
                    (2, Kind::Value, "speed"),
                    (1, Kind::Other, "after"),
                    (5, Kind::Padding, "padding"),
                ],
            },
            Strip {
                name: "evolvable",
                bytes: bytes(&evolvable),
                fields: &[
                    (2, Kind::Value, "speed"),
                    (6, Kind::Padding, "padding"),
                    (1, Kind::Other, "after"),
                    (3, Kind::Padding, "unused"),
                    (4, Kind::Format, "length of speed"),
                ],
            },
        ],
    );
    book_outputs::check("size_assumptions/fields.svg", &svg);
}
