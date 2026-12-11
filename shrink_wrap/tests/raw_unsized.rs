//! `RawUnsized` in place of an `Unsized` type parameter reads and writes the bytes the type would (SW-89), and
//! `Infallible` as the parameter's default.

use core::convert::Infallible;
use shrink_wrap::prelude::*;
use shrink_wrap::{DeserializeShrinkWrapOwned, Error, SerializeShrinkWrapOwned};

/// A text or a value of the user's own type, as a common error's detail.
#[derive_shrink_wrap(owned, ww_repr = unib32, derive(Clone, Debug, PartialEq))]
enum Detail<'i, D> {
    Text(&'i str),
    Typed(D),
}

/// A detail between other fields, so that the parent's length FIFO holds lengths before and after it.
#[derive_shrink_wrap(owned, derive(Clone, Debug, PartialEq))]
struct Refusal<'i, D> {
    code: u8,
    name: &'i str,
    detail: Detail<'i, D>,
    tail: &'i str,
    flag: bool,
}

/// A user's own detail: a unit variant, one with a number, one with a string and a list (lengths of its own).
#[derive_shrink_wrap(owned, ww_repr = unib32, derive(Clone, Debug, PartialEq))]
enum PinDetail<'i> {
    OwnUsb,
    Led { index: u8 },
    Holder { name: &'i str, pins: RefVec<'i, u8> },
}

/// A user's detail that is a struct.
#[derive_shrink_wrap(owned, derive(Clone, Debug, PartialEq))]
struct Range<'i> {
    min: u16,
    max: u32,
    label: &'i str,
}

/// The bytes of a borrowed value, which has no owned writer.
fn borrowed_bytes<T: SerializeShrinkWrap>(value: &T) -> Vec<u8> {
    let mut buf = [0u8; 128];
    value.to_ww_bytes(&mut buf).unwrap().to_vec()
}

fn pin_details() -> [PinDetailOwned; 3] {
    [
        PinDetailOwned::OwnUsb,
        PinDetailOwned::Led { index: 3 },
        PinDetailOwned::Holder {
            name: "uart2".into(),
            pins: vec![4, 5, 17],
        },
    ]
}

/// Typed bytes read as raw and written back are the same bytes, and the raw value decodes as the type.
#[test]
fn raw_in_place_of_a_typed_enum() {
    for value in pin_details() {
        let typed = RefusalOwned {
            code: 7,
            name: "gpio".into(),
            detail: DetailOwned::Typed(value.clone()),
            tail: "x".into(),
            flag: true,
        };
        let bytes = typed.to_ww_bytes_owned().unwrap();

        let raw = Refusal::<RawUnsized>::from_ww_bytes(&bytes).unwrap();
        assert_eq!(raw.code, 7);
        assert_eq!(raw.name, "gpio");
        assert_eq!(raw.tail, "x");
        assert!(raw.flag);
        let Detail::Typed(r) = &raw.detail else {
            panic!("not typed: {raw:?}");
        };
        let decoded = r.decode::<PinDetail>().unwrap();
        assert_eq!(borrowed_bytes(&decoded), value.to_ww_bytes_owned().unwrap());
        assert_eq!(
            r.make_owned().decode_owned::<PinDetailOwned>().unwrap(),
            value
        );

        let mut buf = [0u8; 64];
        assert_eq!(raw.to_ww_bytes(&mut buf).unwrap(), &bytes[..]);

        let owned = RefusalOwned::<RawUnsizedOwned>::from_ww_bytes_owned(&bytes).unwrap();
        assert_eq!(owned.to_ww_bytes_owned().unwrap(), bytes);
    }
}

#[test]
fn raw_in_place_of_a_typed_struct() {
    let value = RangeOwned {
        min: 100,
        max: 3000,
        label: "mA".into(),
    };
    let typed = DetailOwned::Typed(value.clone());
    let bytes = typed.to_ww_bytes_owned().unwrap();
    let raw = Detail::<RawUnsized>::from_ww_bytes(&bytes).unwrap();
    let Detail::Typed(r) = raw else {
        panic!("not typed: {raw:?}");
    };
    assert_eq!(r.make_owned().decode_owned::<RangeOwned>().unwrap(), value);
    let mut buf = [0u8; 32];
    assert_eq!(raw.to_ww_bytes(&mut buf).unwrap(), &bytes[..]);
}

/// The raw bytes are those of the value written alone, so a writer can build them without the holder.
#[test]
fn encode_is_the_value_alone() {
    let value = PinDetailOwned::Led { index: 9 };
    let mut buf = [0u8; 32];
    let raw = RawUnsized::encode(&PinDetail::Led { index: 9 }, &mut buf).unwrap();
    assert_eq!(raw.as_slice(), &value.to_ww_bytes_owned().unwrap()[..]);
    assert_eq!(RawUnsizedOwned::encode(&value).unwrap().as_raw(), raw);

    let with_raw = borrowed_bytes(&Detail::Typed(raw));
    let with_typed = DetailOwned::Typed(value).to_ww_bytes_owned().unwrap();
    assert_eq!(with_raw, with_typed);
}

#[test]
fn text_is_unchanged_by_the_parameter() {
    let bytes = borrowed_bytes(&Detail::<Infallible>::Text("our own USB"));
    assert_eq!(
        borrowed_bytes(&Detail::<RawUnsized>::Text("our own USB")),
        bytes
    );
    assert_eq!(
        Detail::<Infallible>::from_ww_bytes(&bytes).unwrap(),
        Detail::Text("our own USB")
    );
    assert_eq!(
        DetailOwned::<Infallible>::from_ww_bytes_owned(&bytes).unwrap(),
        DetailOwned::Text("our own USB".into())
    );
}

/// A reader built without a detail type refuses a typed detail as a value of a later version.
#[test]
fn infallible_refuses_a_typed_value() {
    let bytes = DetailOwned::Typed(PinDetailOwned::OwnUsb)
        .to_ww_bytes_owned()
        .unwrap();
    assert_eq!(
        Detail::<Infallible>::from_ww_bytes(&bytes),
        Err(Error::EnumFutureVersionOrMalformedData)
    );
    assert_eq!(
        DetailOwned::<Infallible>::from_ww_bytes_owned(&bytes),
        Err(Error::EnumFutureVersionOrMalformedData)
    );
}

#[test]
fn infallible_adds_nothing_to_the_max_size() {
    assert_eq!(
        <Infallible as SerializeShrinkWrap>::MAX_SIZE,
        Some(MaxSize::bytes(0))
    );
    assert!(matches!(
        <Infallible as SerializeShrinkWrap>::ELEMENT_SIZE,
        ElementSize::Unsized
    ));
}

#[test]
fn debug_shows_the_bytes() {
    assert_eq!(format!("{:?}", RawUnsized(&[1, 0xab])), "raw(2:[01, ab])");
    assert_eq!(
        format!("{:?}", RawUnsizedOwned(vec![1, 0xab])),
        "raw(2:[01, ab])"
    );
}
