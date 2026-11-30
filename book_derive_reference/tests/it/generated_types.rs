//! "Generated types"

mod borrowed {
    use shrink_wrap::prelude::*;

    // --8<-- [start:borrowed]
    // Ambiguous type: `borrowed` is what makes generation happen at all.
    #[derive_shrink_wrap(borrowed)]
    struct Flags {
        a: bool,
        b: bool,
    }

    // Implied borrowed type: generated anyway; `borrowed(..)` restricts *when*.
    #[derive_shrink_wrap(borrowed(feature = "defmt"), owned(feature = "std"))]
    struct Name<'i> {
        value: &'i str,
    }
    // --8<-- [end:borrowed]

    #[test]
    fn both_types_are_generated() {
        let mut buf = [0u8; 4];
        let flags = Flags { a: true, b: false };
        assert_eq!(flags.to_ww_bytes(&mut buf).unwrap(), [0x80]);
        #[cfg(feature = "std")]
        assert_eq!(
            NameOwned { value: "a".into() }.to_ww_bytes_owned().unwrap(),
            [b'a', 1]
        );
        #[cfg(feature = "defmt")]
        assert_eq!(
            Name { value: "a" }.to_ww_bytes(&mut buf).unwrap(),
            [b'a', 1]
        );
    }
}

#[cfg(feature = "std")]
mod owned {
    use shrink_wrap::prelude::*;

    // --8<-- [start:owned]
    #[derive_shrink_wrap(owned(feature = "std"), derive(Debug))]
    pub struct FullVersion<'i> {
        pub crate_id: &'i str,
    }
    // --8<-- [end:owned]

    /// What the derive generates, written out.
    mod written_out {
        // --8<-- [start:full_version_owned]
        #[cfg(feature = "std")]
        #[derive(Debug)]
        pub struct FullVersionOwned {
            pub crate_id: String,
        }
        // --8<-- [end:full_version_owned]
    }

    #[test]
    fn the_owned_type_is_as_written_out_and_writes_the_same_bytes() {
        let owned = FullVersionOwned {
            crate_id: "ww".into(),
        };
        let bytes = owned.to_ww_bytes_owned().unwrap();
        let mut buf = [0u8; 8];
        let borrowed = FullVersion { crate_id: "ww" };
        assert_eq!(borrowed.to_ww_bytes(&mut buf).unwrap(), bytes);
        // every field of the generated type, by name and type
        let FullVersionOwned { crate_id } = owned;
        let written_out = written_out::FullVersionOwned { crate_id };
        assert_eq!(written_out.crate_id, borrowed.crate_id);
    }
}
