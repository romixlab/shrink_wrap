//! "Messages and checks"

#[cfg(feature = "std")]
mod display {
    use shrink_wrap::prelude::*;

    // --8<-- [start:display]
    #[derive_shrink_wrap(
        owned(feature = "std"),
        derive(Debug, PartialEq, Eq, Clone),
        display,
        ww_repr = unib32
    )]
    pub enum IoError<'i> {
        /// Not supported by this device.
        Unsupported,
        /// In use by {by}.
        InUse { by: &'i str },
        /// Hardware fault {code:#x}.
        Fault { code: u32 },
        #[display("wrapping: {0}")]
        Wrapped(u8),
    }

    fn display_message() {
        assert_eq!(
            IoError::Unsupported.to_string(),
            "Not supported by this device"
        );
        assert_eq!(
            IoError::InUse { by: "USART2" }.to_string(),
            "In use by USART2"
        );
        assert_eq!(
            IoError::Fault { code: 0xBEEF }.to_string(),
            "Hardware fault 0xbeef"
        );
        assert_eq!(IoError::Wrapped(7).to_string(), "wrapping: 7");
        // the owned side gets it too
        assert_eq!(
            IoErrorOwned::Unsupported.to_string(),
            "Not supported by this device"
        );
    }
    // --8<-- [end:display]

    #[test]
    fn messages_come_from_the_doc_lines() {
        display_message();
    }
}

mod validate {
    use shrink_wrap::prelude::*;

    // --8<-- [start:validate]
    #[derive_shrink_wrap(borrowed, self_describing, validate = Year::validate)]
    pub struct Year {
        shifted: UNib32,
    }

    impl Year {
        fn validate(&self) -> Result<(), shrink_wrap::Error> {
            // the largest year this type takes
            if self.shifted.0 > 9999 {
                return Err(shrink_wrap::Error::SubtypeOutOfRange);
            }
            Ok(())
        }
    }
    // --8<-- [end:validate]

    #[test]
    fn a_refused_value_is_a_failed_read() {
        let mut buf = [0u8; 8];
        let year = Year {
            shifted: UNib32(9999),
        };
        let bytes = year.to_ww_bytes(&mut buf).unwrap();
        assert!(Year::from_ww_bytes(bytes).is_ok());
        let year = Year {
            shifted: UNib32(10000),
        };
        let bytes = year.to_ww_bytes(&mut buf).unwrap();
        assert_eq!(
            Year::from_ww_bytes(bytes).err(),
            Some(shrink_wrap::Error::SubtypeOutOfRange)
        );
    }
}

#[cfg(feature = "std")]
mod refused {
    use shrink_wrap::prelude::*;

    // --8<-- [start:refused]
    use shrink_wrap::refused::{Refused, RefusedNum};

    #[derive_shrink_wrap(owned, transparent, validate = Percent::validate)]
    pub struct Percent(u8);

    impl Percent {
        fn validate(&self) -> Result<(), Refused> {
            match self.0 {
                0..=100 => Ok(()),
                v => Err(Refused::out_of(
                    RefusedNum::Int(v.into()),
                    RefusedNum::Int(0),
                    RefusedNum::Int(100),
                )),
            }
        }
    }
    // --8<-- [end:refused]

    #[test]
    fn the_refusal_names_the_value_and_the_range() {
        // --8<-- [start:refused_read]
        let Err(err) = Percent::from_ww_bytes_explained(&[101]) else {
            panic!("101 is not a percent");
        };
        assert_eq!(err.to_string(), "101 is out of 0..=100");
        // --8<-- [end:refused_read]
        assert!(Percent::from_ww_bytes_owned(&[100]).is_ok());
    }
}
