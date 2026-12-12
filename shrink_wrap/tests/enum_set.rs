//! `EnumSet<E>` as a built-in type (SW-91): the UNib32 of its mask, bit n the variant with discriminant n.
#![cfg(feature = "enumset")]

use enumset::{EnumSet, EnumSetType, enum_set};
use shrink_wrap::enum_set::EnumSetWithUnknown;
use shrink_wrap::prelude::*;
use shrink_wrap::{MaxSize, UNib32, write_max_size};

#[derive(EnumSetType, Debug)]
enum Old {
    A,
    B,
    C,
}

/// `Old` of a newer version, with a variant added at the end.
#[derive(EnumSetType, Debug)]
enum New {
    A,
    B,
    C,
    D,
}

#[derive(EnumSetType, Debug)]
enum Sparse {
    A = 0,
    B = 5,
    C = 31,
}

fn bytes<T: SerializeShrinkWrap>(value: &T) -> Vec<u8> {
    let mut buf = [0u8; 64];
    value.to_ww_bytes(&mut buf).expect("writes").to_vec()
}

fn read<'i, T: DeserializeShrinkWrap<'i>>(bytes: &'i [u8]) -> T {
    T::from_ww_bytes(bytes).expect("reads")
}

#[test]
fn round_trip() {
    for set in [
        EnumSet::empty(),
        enum_set!(Old::A),
        enum_set!(Old::B | Old::C),
        EnumSet::all(),
    ] {
        assert_eq!(read::<EnumSet<Old>>(&bytes(&set)), set);
        assert_eq!(
            EnumSet::<Old>::from_ww_bytes_owned(&set.to_ww_bytes_owned().expect("writes")),
            Ok(set)
        );
    }
}

#[test]
fn the_bytes_are_the_unib32_of_the_mask() {
    // --8<-- [start:bytes]
    let set = enum_set!(Old::A | Old::C); // bits 0 and 2
    assert_eq!(bytes(&set), bytes(&UNib32(0b101)));
    assert_eq!(bytes(&set), [0x50]);
    assert_eq!(bytes(&EnumSet::<Old>::empty()), [0x00]);
    // --8<-- [end:bytes]
}

#[test]
fn a_mask_is_shorter_than_a_count_and_bits_up_to_24_variants() {
    // every bit of 8 variants: 3 nibbles, where a count of 8 and 8 bits take 2 nibbles and a byte
    assert_eq!(UNib32(0xff).len_nibbles(), 3);
    assert_eq!(UNib32(8).len_nibbles(), 2);
    // 24 variants: 8 nibbles either way; 32 variants: 11 nibbles against 2 nibbles and 4 bytes
    assert_eq!(UNib32(0xff_ffff).len_nibbles(), 8);
    assert_eq!(UNib32(24).len_nibbles() * 4 + 24, 8 * 4);
    assert_eq!(UNib32(u32::MAX).len_nibbles(), 11);
    assert_eq!(UNib32(32).len_nibbles(), 2);
}

#[test]
fn empty_set_is_one_nibble() {
    assert_eq!(bytes(&EnumSet::<Old>::empty()), [0x00]);
    assert_eq!(bytes(&EnumSet::<Old>::empty()), bytes(&UNib32(0)));
}

#[test]
fn all_bits() {
    assert_eq!(bytes(&EnumSet::<Old>::all()), bytes(&UNib32(0b111)));
    let sparse = EnumSet::<Sparse>::all();
    assert_eq!(bytes(&sparse), bytes(&UNib32(1 | 1 << 5 | 1 << 31)));
    assert_eq!(read::<EnumSet<Sparse>>(&bytes(&sparse)), sparse);
}

#[test]
fn bit_n_is_the_variant_with_discriminant_n() {
    assert_eq!(bytes(&enum_set!(Sparse::B)), bytes(&UNib32(1 << 5)));
    assert_eq!(bytes(&enum_set!(Sparse::C)), bytes(&UNib32(1 << 31)));
}

#[test]
fn a_newer_writers_extra_bit_is_dropped_by_an_older_enum() {
    // --8<-- [start:newer]
    let newer = bytes(&enum_set!(New::A | New::D));
    assert_eq!(read::<EnumSet<Old>>(&newer), enum_set!(Old::A));

    let kept: EnumSetWithUnknown<Old> = read(&newer);
    assert_eq!(kept.set, enum_set!(Old::A));
    assert_eq!(kept.unknown, 1 << 3);
    assert!(kept.has_unknown());
    // forwarded, the unknown bit goes back on the wire
    assert_eq!(bytes(&kept), newer);
    assert_eq!(
        read::<EnumSet<New>>(&bytes(&kept)),
        enum_set!(New::A | New::D)
    );
    // --8<-- [end:newer]
}

#[test]
fn an_older_writers_set_reads_into_a_newer_enum() {
    let older = bytes(&enum_set!(Old::B | Old::C));
    assert_eq!(read::<EnumSet<New>>(&older), enum_set!(New::B | New::C));
    let kept: EnumSetWithUnknown<New> = read(&older);
    assert!(!kept.has_unknown());
}

#[test]
fn max_size_is_the_mask_of_every_variant() {
    assert_eq!(
        write_max_size::<EnumSet<Old>>(),
        Some(MaxSize::nibbles(UNib32(0b111).len_nibbles()))
    );
    assert_eq!(
        write_max_size::<EnumSet<Sparse>>(),
        Some(MaxSize::nibbles(UNib32(u32::MAX).len_nibbles()))
    );
}

#[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
struct Settings {
    enabled: EnumSet<Old>,
    flag: bool,
    later: Option<EnumSet<New>>,
}

#[test]
fn in_a_struct_and_an_option() {
    let value = Settings {
        enabled: enum_set!(Old::A | Old::B),
        flag: true,
        later: Some(enum_set!(New::D)),
    };
    let bytes = bytes(&value);
    assert_eq!(read::<Settings>(&bytes), value);
}
