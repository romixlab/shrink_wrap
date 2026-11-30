//! "Attributes for one generated type"

use shrink_wrap::prelude::*;

/// A stand-in for a quantity crate: a quantity written as text.
mod exact_units {
    pub mod serde {
        pub mod with_unit {
            use super::super::super::Quantity;
            use ::serde::{Deserialize, Deserializer, Serializer, de::Error};

            pub fn serialize<S: Serializer>(q: &Quantity, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(&format!("{} ms", q.millis))
            }

            pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Quantity, D::Error> {
                let text = String::deserialize(d)?;
                let number = text
                    .strip_suffix(" ms")
                    .ok_or_else(|| D::Error::custom("no ms"))?;
                let millis = number.parse().map_err(D::Error::custom)?;
                Ok(Quantity { millis })
            }
        }
    }
}

#[derive_shrink_wrap(borrowed, owned, derive(Debug, PartialEq, Clone, Copy))]
pub struct Quantity {
    millis: u32,
}

// --8<-- [start:one_side]
#[derive_shrink_wrap(
    borrowed,
    owned,
    derive(Debug, PartialEq),
    derive_owned(Clone, serde::Serialize, serde::Deserialize)
)]
struct Settings<'i> {
    laugh_tokens: RefVec<'i, &'i str>,
    #[serde(with = "exact_units::serde::with_unit")] // on SettingsOwned only
    delay: Quantity,
    #[attr_owned(serde(rename = "lvl"))]
    #[attr_borrowed(allow(deprecated))]
    level: u8,
}
// --8<-- [end:one_side]

#[cfg(feature = "std")]
#[test]
fn serde_on_the_owned_type_and_the_same_bytes_on_both() {
    let owned = SettingsOwned {
        laugh_tokens: vec!["ha".into()],
        delay: Quantity { millis: 300 },
        level: 2,
    };
    let bytes = owned.to_ww_bytes_owned().unwrap();
    let borrowed = Settings {
        laugh_tokens: RefVec::Slice { slice: &["ha"] },
        delay: Quantity { millis: 300 },
        level: 2,
    };
    let mut buf = [0u8; 32];
    assert_eq!(borrowed.to_ww_bytes(&mut buf).unwrap(), bytes);
    assert_eq!(SettingsOwned::from_ww_bytes_owned(&bytes).unwrap(), owned);
}
