//! "`series`" and "`transparent`"

mod series {
    use shrink_wrap::prelude::*;
    use shrink_wrap::series::{Series, SeriesOwned};

    /// Stand-ins for the types of a quantity crate.
    #[derive_shrink_wrap(
        borrowed,
        owned,
        series,
        final_structure,
        derive(Debug, PartialEq, Clone)
    )]
    pub struct Prefix {
        pub exponent: i8,
    }

    #[derive_shrink_wrap(
        borrowed,
        owned,
        series,
        final_structure,
        derive(Debug, PartialEq, Clone)
    )]
    pub struct NumericValue {
        pub raw: u32,
    }

    // --8<-- [start:series]
    #[derive_shrink_wrap(borrowed, owned, series, final_structure)]
    pub struct Volt {
        pub prefix: Prefix,
        pub value: NumericValue,
    }
    // --8<-- [end:series]

    #[test]
    fn a_type_with_series_is_the_item_of_a_series() {
        let volts = [3, 4].map(|raw| Volt {
            prefix: Prefix { exponent: -3 },
            value: NumericValue { raw },
        });
        let mut buf = [0u8; 64];
        let bytes = Series::new(&volts).to_ww_bytes(&mut buf).unwrap();
        let read = SeriesOwned::<Volt>::from_ww_bytes_owned(bytes).unwrap();
        let raw: Vec<u32> = read.0.iter().map(|v| v.value.raw).collect();
        assert_eq!(raw, [3, 4]);
    }
}

mod transparent {
    use core::marker::PhantomData;
    use shrink_wrap::ElementSize;
    use shrink_wrap::prelude::*;

    // --8<-- [start:transparent]
    #[derive_shrink_wrap(
        borrowed,
        owned,
        transparent,
        series,
        derive(Debug, PartialEq, Clone, Copy)
    )]
    pub struct Count(pub u64);

    #[derive_shrink_wrap(
        borrowed,
        owned,
        transparent,
        series,
        derive(Debug, PartialEq, Clone, Copy)
    )]
    pub struct Volts<U> {
        pub value: f32,
        pub _unit: PhantomData<U>,
    }

    #[derive(Debug, PartialEq, Clone, Copy)]
    pub struct Ac; // a unit marker, no serdes

    #[derive_shrink_wrap(borrowed, owned, sized, derive(Debug, PartialEq, Clone, Copy))]
    pub struct Reading {
        pub on: bool,
        pub count: Count,
        pub volts: Volts<Ac>,
    }
    // --8<-- [end:transparent]

    #[test]
    fn a_wrapper_is_its_field_on_the_wire() {
        assert_eq!(
            <Count as SerializeShrinkWrap>::ELEMENT_SIZE,
            ElementSize::Sized { size_bits: 64 }
        );
        let mut buf = [0u8; 16];
        assert_eq!(Count(u64::MAX).to_ww_bytes(&mut buf).unwrap(), [0xff; 8]);
        let reading = Reading {
            on: true,
            count: Count(1),
            volts: Volts {
                value: 1.5,
                _unit: PhantomData,
            },
        };
        let bytes = reading.to_ww_bytes(&mut buf).unwrap();
        assert_eq!(Reading::from_ww_bytes(bytes), Ok(reading));
    }
}
