use hex_literal::hex;
use shrink_wrap::prelude::*;

#[test]
fn tuple() {
    let mut scratch = [0u8; 8];

    let bytes = (0xAA_u8, 0xBBCC_u16).to_ww_bytes(&mut scratch).unwrap();
    assert_eq!(bytes, hex!("AA CC BB"));

    let x: (u8, u16) = DeserializeShrinkWrap::from_ww_bytes(bytes).unwrap();
    assert_eq!(x.0, 0xAA);
    assert_eq!(x.1, 0xBBCC);
}

#[test]
fn tuple_of_bits() {
    let mut scratch = [0u8; 8];

    let bytes = (true, false, true, false, true, true, false, false)
        .to_ww_bytes(&mut scratch)
        .unwrap();
    assert_eq!(bytes.len(), 1);
    assert_eq!(bytes[0], 0b10101100);

    let x: (bool, bool, bool, bool, bool, bool, bool, bool) =
        DeserializeShrinkWrap::from_ww_bytes(bytes).unwrap();
    assert!(x.0);
    assert!(!x.1);
    assert!(x.2);
    assert!(!x.3);
    assert!(x.4);
    assert!(x.5);
    assert!(!x.6);
    assert!(!x.7);
}

// the buffer and the numbers are those of 2-byte length slots
#[cfg(not(feature = "len32"))]
#[test]
fn tuple_of_strings() {
    let mut scratch = [0u8; 9];

    let bytes = ("abc", "de").to_ww_bytes(&mut scratch).unwrap();
    assert_eq!(bytes, hex!("61 62 63 64 65 23"));

    let x: (&str, &str) = DeserializeShrinkWrap::from_ww_bytes(bytes).unwrap();
    assert_eq!(x.0, "abc");
    assert_eq!(x.1, "de");
}

#[test]
fn array() {
    let mut scratch = [0u8; 8];

    let bytes = [1u8, 2, 3, 4, 5].to_ww_bytes(&mut scratch).unwrap();
    assert_eq!(bytes, &[1, 2, 3, 4, 5]);

    let x: [u8; 5] = DeserializeShrinkWrap::from_ww_bytes(bytes).unwrap();
    assert_eq!(x, [1, 2, 3, 4, 5]);
}

#[test]
fn unit() {
    let _unit: () = DeserializeShrinkWrap::from_ww_bytes(&[]).unwrap();
}

#[test]
fn uvlq32_field() {
    #[derive_shrink_wrap(borrowed, final_structure, derive(Debug, PartialEq))]
    struct S {
        flag: bool,
        len: UVlq32,
    }

    let mut scratch = [0u8; 8];
    let s = S {
        flag: true,
        len: UVlq32(0x80),
    };
    let bytes = s.to_ww_bytes(&mut scratch).unwrap();
    assert_eq!(bytes, hex!("80 81 00"));
    assert_eq!(S::from_ww_bytes(bytes).unwrap(), s);
}

#[test]
fn uvlq64_field() {
    #[derive_shrink_wrap(borrowed, final_structure, derive(Debug, PartialEq))]
    struct S {
        flag: bool,
        len: UVlq64,
    }

    let mut scratch = [0u8; 16];
    let s = S {
        flag: true,
        len: UVlq64(u64::MAX),
    };
    let bytes = s.to_ww_bytes(&mut scratch).unwrap();
    assert_eq!(bytes, hex!("80 81 ff ff ff ff ff ff ff ff 7f"));
    assert_eq!(S::from_ww_bytes(bytes).unwrap(), s);
}

#[test]
fn ivlq_fields() {
    #[derive_shrink_wrap(borrowed, final_structure, derive(Debug, PartialEq))]
    struct S {
        flag: bool,
        delta: IVlq32,
        offset: IVlq64,
    }

    let mut scratch = [0u8; 16];
    let s = S {
        flag: true,
        delta: IVlq32(-65),
        offset: IVlq64(i64::MIN),
    };
    let bytes = s.to_ww_bytes(&mut scratch).unwrap();
    // zigzag(-65) = 129, zigzag(i64::MIN) = u64::MAX: the bytes of UVlq32(129) and UVlq64(u64::MAX)
    assert_eq!(bytes, hex!("80 81 01 81 ff ff ff ff ff ff ff ff 7f"));
    assert_eq!(S::from_ww_bytes(bytes).unwrap(), s);
}

#[test]
fn char_fields() {
    #[derive_shrink_wrap(borrowed, final_structure, derive(Debug, PartialEq))]
    struct S {
        flag: bool,
        letter: char,
        alpha: char,
    }

    let mut scratch = [0u8; 8];
    let s = S {
        flag: true,
        letter: 'a',
        alpha: '\u{3b1}',
    };
    let bytes = s.to_ww_bytes(&mut scratch).unwrap();
    // the flag, 3 bits of padding to the nibble, then UNib32(0o141) and UNib32(0o1661)
    assert_eq!(bytes, hex!("89 c1 9e e1"));
    assert_eq!(S::from_ww_bytes(bytes).unwrap(), s);

    // a surrogate where `alpha` is: the whole read fails, nothing is replaced
    let bad = hex!("89 c1 88 8c d1");
    assert_eq!(S::from_ww_bytes(&bad), Err(ShrinkWrapError::InvalidChar));
}

#[test]
fn char_in_option_and_list() {
    #[derive_shrink_wrap(owned(feature = "std"), derive(Debug, PartialEq))]
    struct S<'i> {
        maybe: Option<char>,
        text: RefVec<'i, char>,
    }

    let s = SOwned {
        maybe: Some('\u{1f600}'),
        text: vec!['a', '\u{4e2d}', '\u{10ffff}'],
    };
    let bytes = s.to_ww_bytes_owned().unwrap();
    assert_eq!(SOwned::from_ww_bytes_owned(&bytes).unwrap(), s);
    let borrowed = S::from_ww_bytes(&bytes).unwrap();
    assert_eq!(borrowed.maybe, Some('\u{1f600}'));
    let text: Vec<char> = borrowed.text.iter().map(|c| c.unwrap()).collect();
    assert_eq!(text, s.text);
}

#[test]
fn uvlq32_backfill_first_field() {
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
    struct Message<'i> {
        seq: UVlq32Backfill,
        payload: &'i str,
    }

    let mut scratch = [0u8; 16];
    let bytes = Message {
        seq: UVlq32Backfill(0),
        payload: "ab",
    }
    .to_ww_bytes(&mut scratch)
    .unwrap();
    assert_eq!(bytes, hex!("80 80 80 80 00 61 62 02"));
    let len = bytes.len();
    let bytes = UVlq32Backfill::backfill(&mut scratch[..len], 300).unwrap();
    assert_eq!(bytes, hex!("82 2c 61 62 02"));
    assert_eq!(
        Message::from_ww_bytes(bytes).unwrap(),
        Message {
            seq: UVlq32Backfill(300),
            payload: "ab"
        }
    );
    assert_eq!(scratch[..len], hex!("80 80 80 82 2c 61 62 02"));
    assert_eq!(
        Message::from_ww_bytes(&scratch[..len]).unwrap().seq,
        UVlq32Backfill(300)
    );
}
