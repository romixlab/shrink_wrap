//! "`crate_path(<path>)`" and "`#[wire(W)]` field attribute"

mod path {
    use shrink_wrap::prelude::*;

    /// A crate that re-exports `shrink_wrap`.
    mod my_framework {
        pub use shrink_wrap;
    }

    // --8<-- [start:crate_path]
    #[derive_shrink_wrap(borrowed, crate_path(my_framework::shrink_wrap))]
    struct Point {
        x: u8,
        y: u8,
    }
    // --8<-- [end:crate_path]

    #[test]
    fn the_given_path_is_used() {
        let mut buf = [0u8; 4];
        assert_eq!(Point { x: 1, y: 2 }.to_ww_bytes(&mut buf).unwrap(), [1, 2]);
    }
}

mod wired {
    use shrink_wrap::prelude::*;

    // --8<-- [start:wired]
    #[derive_shrink_wrap(borrowed, owned)]
    pub struct Wired {
        #[wire(I4)]
        pub small: i8,
        #[wire(UNib32)]
        pub count: u64,
        #[wire(U12)]
        pub raw: u16,
        pub last: bool,
    }
    // --8<-- [end:wired]

    #[test]
    fn the_bytes_are_those_of_the_wire_types() {
        let mut value = Wired {
            small: -7,
            count: 300,
            raw: 0xABC,
            last: true,
        };
        let mut buf = [0u8; 16];
        assert_eq!(
            value.to_ww_bytes(&mut buf).unwrap(),
            [0x9c, 0xd4, 0xab, 0xc8]
        );
        value.small = 9;
        assert_eq!(
            value.to_ww_bytes(&mut buf),
            Err(shrink_wrap::Error::SubtypeOutOfRange)
        );
    }
}

mod handle {
    // --8<-- [start:handle]
    use shrink_wrap::{Error, prelude::*};

    #[derive_shrink_wrap(
        borrowed,
        owned,
        self_describing,
        derive(Debug, PartialEq, Clone, Copy)
    )]
    pub struct Scale {
        num: u32,
        den: u32,
    }

    static SCALES: [Scale; 2] = [Scale { num: 1, den: 1 }, Scale { num: 1, den: 65535 }];

    #[derive(Debug, PartialEq, Clone, Copy)]
    pub struct ScaleId(u8);

    impl WireAs<ScaleId> for Scale {
        fn from_plain(id: ScaleId) -> Result<Self, Error> {
            SCALES
                .get(usize::from(id.0))
                .copied()
                .ok_or(Error::SubtypeOutOfRange)
        }
        fn into_plain(self) -> Result<ScaleId, Error> {
            let i = SCALES
                .iter()
                .position(|s| *s == self)
                .ok_or(Error::SubtypeOutOfRange)?;
            Ok(ScaleId(i as u8))
        }
    }

    #[derive_shrink_wrap(borrowed, owned, derive(Debug, PartialEq))]
    struct Reading {
        #[wire(UNib32)]
        count: u64,
        #[wire(Scale)]
        scale: ScaleId,
    }
    // --8<-- [end:handle]

    #[test]
    fn a_handle_is_written_as_its_value() {
        let reading = Reading {
            count: 5,
            scale: ScaleId(1),
        };
        let mut buf = [0u8; 16];
        let bytes = reading.to_ww_bytes(&mut buf).unwrap();
        assert_eq!(Reading::from_ww_bytes(bytes), Ok(reading));
        assert!(Scale::from_plain(ScaleId(2)).is_err());
    }
}
