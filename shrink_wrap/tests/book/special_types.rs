//! `docs/special_types.md`

use hex_literal::hex;
use shrink_wrap::prelude::*;

mod tail_size {
    use super::*;

    // --8<-- [start:tail_size]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
    pub struct Header<'i> {
        pub magic: u16,
        // The writer fills this in: whatever you put here is ignored.
        pub size: TailSize<2>,
        pub name: &'i str,
        pub count: u32,
    }
    // --8<-- [end:tail_size]

    #[test]
    fn the_slot_bounds_the_value() {
        // --8<-- [start:tail_size_read]
        // A region that is longer than the value, such as a record at a fixed offset.
        let mut region = [0xFF; 64];
        let header = Header {
            magic: 0xABCD,
            size: TailSize(0),
            name: "ab",
            count: 7,
        };
        let len = header.to_ww_bytes(&mut region).unwrap().len();

        // The reader stops where the slot says, and never looks at the 0xFF bytes.
        let read = Header::from_ww_bytes(&region).unwrap();
        assert_eq!(
            read,
            Header {
                size: TailSize(7),
                ..header
            }
        );

        // A cut-off value is an error.
        let cut = Header::from_ww_bytes(&region[..len - 1]);
        assert_eq!(cut, Err(ShrinkWrapError::OutOfBoundsSplit));
        // --8<-- [end:tail_size_read]

        // --8<-- [start:tail_size_bytes]
        assert_eq!(region[..len], hex!("CD AB 80 07 61 62 07 00 00 00 02"));
        // --8<-- [end:tail_size_bytes]
    }

    // --8<-- [start:nested]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
    pub struct Inner<'i> {
        pub a: u8,
        pub size: TailSize<1>,
        pub s: &'i str,
    }

    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
    pub struct Outer<'i> {
        pub size: TailSize,
        pub inner: Inner<'i>,
        pub after: u8,
    }
    // --8<-- [end:nested]

    #[test]
    fn every_value_has_its_own_slot() {
        let mut buf = [0; 32];
        // --8<-- [start:nested_bytes]
        let outer = Outer {
            size: TailSize(0),
            inner: Inner {
                a: 1,
                size: TailSize(0),
                s: "xyz",
            },
            after: 9,
        };
        assert_eq!(
            outer.to_ww_bytes(&mut buf).unwrap(),
            hex!("80 80 80 80 08 01 04 78 79 7A 03 09 06")
        );
        // --8<-- [end:nested_bytes]
    }
}

#[test]
fn array_string() {
    // --8<-- [start:array_string]
    let mut name = ArrayString::<8>::new();
    name.push_str("abc").unwrap();
    assert_eq!(name.as_str(), "abc");

    // The same bytes as a `&str`.
    let mut owned = [0; 16];
    let mut borrowed = [0; 16];
    assert_eq!(
        name.to_ww_bytes(&mut owned).unwrap(),
        "abc".to_ww_bytes(&mut borrowed).unwrap()
    );

    // A value that doesn't fit is refused, never cut.
    assert_eq!(
        name.push_str("defghi"),
        Err(ShrinkWrapError::MaxLenExceeded)
    );
    assert_eq!(name.as_str(), "abc");
    // --8<-- [end:array_string]
}

#[test]
fn array_vec() {
    // --8<-- [start:array_vec]
    let mut samples = ArrayVec::<u16, 3>::new();
    for sample in [10, 20, 30] {
        samples.push(sample).unwrap();
    }
    // It reads as a slice.
    assert_eq!(samples.iter().sum::<u16>(), 60);
    assert_eq!(ArrayVec::<u16, 3>::CAPACITY, 3);
    assert_eq!(samples.push(40), Err(ShrinkWrapError::MaxLenExceeded));

    // The same bytes as a list of `u16`.
    let mut owned = [0; 16];
    let mut borrowed = [0; 16];
    let list = RefVec::Slice {
        slice: &[10_u16, 20, 30],
    };
    assert_eq!(
        samples.to_ww_bytes(&mut owned).unwrap(),
        list.to_ww_bytes(&mut borrowed).unwrap()
    );
    // --8<-- [end:array_vec]
}
