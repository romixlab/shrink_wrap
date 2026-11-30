//! "Attributes on the generated types"

mod derives {
    use shrink_wrap::prelude::*;

    // --8<-- [start:derives]
    #[derive_shrink_wrap(
        owned(feature = "std"),
        derive(Debug, PartialEq),
        derive_borrowed(Copy, Clone),
        final_structure
    )]
    struct Version<'i> {
        pub major: u8,
        pub minor: u8,
        pub patch: u8,
        pub label: Option<&'i str>,
    }

    fn borrowed_is_copy() {
        let v = Version {
            major: 1,
            minor: 2,
            patch: 3,
            label: None,
        };
        let v2 = v; // fine, `Version` is `Copy` (via `derive_borrowed`)
        let _ = v; // still usable
        let _ = v2;
    }
    // --8<-- [end:derives]

    #[test]
    fn the_borrowed_type_is_copy() {
        borrowed_is_copy();
        let v = Version {
            major: 1,
            minor: 2,
            patch: 3,
            label: Some("rc"),
        };
        let mut buf = [0u8; 16];
        let bytes = v.to_ww_bytes(&mut buf).unwrap();
        #[cfg(feature = "std")]
        assert_eq!(
            VersionOwned::from_ww_bytes_owned(bytes).unwrap().label,
            Some("rc".into())
        );
        assert_eq!(Version::from_ww_bytes(bytes), Ok(v));
    }
}

mod outer {
    use shrink_wrap::prelude::*;

    // --8<-- [start:outer]
    #[cfg_attr(
        feature = "shrink_wrap",
        derive_shrink_wrap(
            borrowed,
            owned(feature = "std"),
            derive_owned(Clone, Debug, PartialEq),
            final_structure
        )
    )]
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    #[cfg_attr(feature = "defmt", derive(defmt::Format))]
    pub struct Counted<'i> {
        pub name: &'i str,
        pub exp: i8,
    }
    // --8<-- [end:outer]

    #[cfg(all(feature = "shrink_wrap", feature = "std"))]
    #[test]
    fn the_outer_derives_stay_on_the_type_with_the_item_name() {
        let counted = Counted { name: "m", exp: -3 };
        let copy = counted;
        assert_eq!(counted, copy);
        let mut buf = [0u8; 8];
        let bytes = counted.to_ww_bytes(&mut buf).unwrap();
        let owned = CountedOwned::from_ww_bytes_owned(bytes).unwrap();
        assert_eq!(owned.clone(), owned);
        assert_eq!((owned.name.as_str(), owned.exp), ("m", -3));
    }
}

mod cfg_attr {
    use shrink_wrap::prelude::*;

    // --8<-- [start:cfg_attr]
    #[derive_shrink_wrap(
        owned(feature = "std"),
        derive(Debug, PartialEq, Eq),
        cfg_attr_borrowed(feature = "defmt", derive(defmt::Format)),
        cfg_attr_owned(
            feature = "serde",
            derive(serde::Serialize, serde::Deserialize)
        ),
        ww_repr = nib
    )]
    pub enum Level<'i> {
        Low,
        High,
        Custom(&'i str),
    }
    // --8<-- [end:cfg_attr]

    #[test]
    fn both_types_write_the_same_bytes() {
        let mut buf = [0u8; 8];
        let bytes = Level::High.to_ww_bytes(&mut buf).unwrap();
        assert_eq!(Level::from_ww_bytes(bytes), Ok(Level::High));
        #[cfg(feature = "std")]
        {
            assert_eq!(
                LevelOwned::from_ww_bytes_owned(bytes).unwrap(),
                LevelOwned::High
            );
            let low = LevelOwned::Low.to_ww_bytes_owned().unwrap();
            assert_eq!(Level::from_ww_bytes(&low), Ok(Level::Low));
        }
        let custom = Level::Custom("x");
        let bytes = custom.to_ww_bytes(&mut buf).unwrap();
        assert_eq!(Level::from_ww_bytes(bytes), Ok(custom));
    }
}
