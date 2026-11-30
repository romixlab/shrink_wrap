//! "Enums"

mod repr {
    use shrink_wrap::prelude::*;

    // --8<-- [start:repr]
    // Fits in 2 bits (up to 4 variants): a fifth variant would be a breaking change.
    #[derive_shrink_wrap(borrowed, derive(Debug), ww_repr = u2, sized)]
    enum Pull {
        None,
        Up,
        Down,
        UpDown,
    }

    // Variable length: room to grow past the initial variant count without a repr change.
    #[derive_shrink_wrap(borrowed, derive(Debug), ww_repr = unib32, self_describing)]
    enum ErrorCode {
        NotFound,
        Timeout, /* ... */
    }
    // --8<-- [end:repr]

    #[test]
    fn the_repr_sets_the_discriminant() {
        for (i, pull) in [Pull::None, Pull::Up, Pull::Down, Pull::UpDown]
            .into_iter()
            .enumerate()
        {
            assert_eq!(usize::from(pull.discriminant()), i);
        }
        assert_eq!(ErrorCode::NotFound.discriminant(), 0);
        assert_eq!(ErrorCode::Timeout.discriminant(), 1);
    }
}

mod future {
    use shrink_wrap::prelude::*;

    // --8<-- [start:future]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq), ww_repr = u2, no_future_version)]
    enum Parity {
        None,
        Even,
        Odd,
    }

    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq), ww_repr = u8, future_version = Newer)]
    enum Reason {
        Unknown,
        User,
        // Newer(u32) is added
    }
    // --8<-- [end:future]

    #[test]
    fn a_newer_variant_is_read_under_the_chosen_name() {
        assert_eq!(Reason::from_ww_bytes(&[7]), Ok(Reason::Newer(7)));
        let mut buf = [0u8; 1];
        assert_eq!(Reason::Newer(7).to_ww_bytes(&mut buf).unwrap(), [7]);
        for reason in [Reason::Unknown, Reason::User] {
            let bytes = reason.to_ww_bytes(&mut buf).unwrap();
            assert_eq!(Reason::from_ww_bytes(bytes), Ok(reason));
        }
        // `Parity` has the fourth value of its two bits to spare, and fails on it
        assert!(Parity::from_ww_bytes(&[0xC0]).is_err());
        for parity in [Parity::None, Parity::Even, Parity::Odd] {
            let bytes = parity.to_ww_bytes(&mut buf).unwrap();
            assert_eq!(Parity::from_ww_bytes(bytes), Ok(parity));
        }
    }
}

mod niche {
    use core::mem::size_of;
    use shrink_wrap::prelude::*;

    // --8<-- [start:niche]
    // a one-byte handle with spare values
    #[derive_shrink_wrap(borrowed, sized, ww_repr = u4)]
    enum Handle {
        A,
        B,
        C,
    }

    #[derive_shrink_wrap(borrowed, self_describing, ww_repr = unib32, niche)]
    enum Prefix {
        Unit,
        Milli,
        Kilo,
        Exact(Handle),
    }
    // --8<-- [end:niche]

    #[test]
    fn the_tag_lives_in_the_niche_of_the_handle() {
        // --8<-- [start:niche_size]
        // without `niche`: a u32 tag and the handle, 8 bytes
        assert_eq!(size_of::<Prefix>(), 1);
        // --8<-- [end:niche_size]
        for (prefix, discriminant) in [
            (Prefix::Unit, 0),
            (Prefix::Milli, 1),
            (Prefix::Kilo, 2),
            (Prefix::Exact(Handle::A), 3),
        ] {
            assert_eq!(prefix.discriminant(), discriminant);
        }
        assert_eq!(Handle::B.discriminant() + 1, Handle::C.discriminant());
    }
}

mod discriminants {
    use shrink_wrap::prelude::*;

    // --8<-- [start:discriminants]
    #[derive_shrink_wrap(borrowed, derive(Debug, PartialEq, Eq), ww_repr = nib, discriminants)]
    enum EventKind<'i> {
        Value { data: RefVec<'i, u8> },
        Written,
    }

    fn discriminant_ahead_of_time() {
        // `EventKindDiscriminants` can be produced (and its wire discriminant read) without ever
        // constructing an `EventKind::Value`'s `data` field.
        let placeholder = EventKindDiscriminants::Value;
        let full = EventKind::Value {
            data: RefVec::new_bytes(&[1, 2, 3]),
        };
        assert_eq!(placeholder.discriminant(), full.discriminant());
    }
    // --8<-- [end:discriminants]

    #[test]
    fn a_discriminant_is_known_before_the_payload() {
        discriminant_ahead_of_time();
        assert_eq!(
            EventKindDiscriminants::Written.discriminant(),
            EventKind::Written.discriminant()
        );
    }
}

mod compiled_out {
    use core::mem::size_of;
    use shrink_wrap::prelude::*;

    // --8<-- [start:cfg_variants]
    #[derive_shrink_wrap(borrowed, non_exhaustive, self_describing, ww_repr = unib32)]
    pub enum Number {
        U8(u8),
        #[cfg(feature = "f32")]
        F32(f32),
        #[cfg(feature = "u128")]
        U128(u128),
    }
    // --8<-- [end:cfg_variants]

    #[test]
    fn variants_keep_their_discriminants_and_their_size() {
        assert_eq!(Number::U8(1).discriminant(), 0);
        #[cfg(feature = "f32")]
        assert_eq!(Number::F32(1.0).discriminant(), 1);
        #[cfg(feature = "u128")]
        {
            assert_eq!(Number::U128(1).discriminant(), 2);
            assert_eq!(size_of::<Number>(), 32);
        }
        #[cfg(all(feature = "f32", not(feature = "u128")))]
        assert_eq!(size_of::<Number>(), 8);
    }
}
