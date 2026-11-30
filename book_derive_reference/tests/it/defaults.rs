//! "`elide_defaults`"

use shrink_wrap::prelude::*;

// --8<-- [start:elide_defaults]
#[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
struct MetaV1 {
    id: u16,
    kind: u8,
}

#[derive_shrink_wrap(borrowed, owned, elide_defaults, derive(Debug, PartialEq))]
struct Meta<'i> {
    id: u16,
    kind: u8,
    #[default = None]
    effects: Option<&'i str>,
    #[default = None]
    track: Option<u8>,
}
// --8<-- [end:elide_defaults]

fn bytes(value: &impl SerializeShrinkWrap) -> Vec<u8> {
    let mut buf = [0u8; 32];
    value.to_ww_bytes(&mut buf).unwrap().to_vec()
}

/// The rows of the page's table.
#[test]
fn trailing_fields_at_their_default_are_left_off() {
    let meta = |effects, track| Meta {
        id: 7,
        kind: 1,
        effects,
        track,
    };
    assert_eq!(bytes(&meta(None, None)), [0x07, 0x00, 0x01]);
    assert_eq!(bytes(&meta(None, None)), bytes(&MetaV1 { id: 7, kind: 1 }));
    assert_eq!(
        bytes(&meta(Some("blink"), None)),
        [0x07, 0x00, 0x01, 0x80, 0x62, 0x6c, 0x69, 0x6e, 0x6b, 0x05]
    );
    assert_eq!(bytes(&meta(None, Some(3))), [0x07, 0x00, 0x01, 0x40, 0x03]);
    let old = bytes(&MetaV1 { id: 7, kind: 1 });
    assert_eq!(Meta::from_ww_bytes(&old), Ok(meta(None, None)));
    #[cfg(feature = "std")]
    assert_eq!(MetaOwned::from_ww_bytes_owned(&old).unwrap().track, None);
}
