//! "Generics"

mod parameters {
    use shrink_wrap::MaxLen;
    use shrink_wrap::prelude::*;

    /// A stand-in for the device timestamp of a quantity crate.
    #[derive_shrink_wrap(
        borrowed,
        owned,
        transparent,
        series,
        derive(Debug, PartialEq, Clone, Copy)
    )]
    pub struct DeviceMicros<T>(pub T);

    // --8<-- [start:generics]
    #[derive_shrink_wrap(borrowed, owned, series, final_structure)]
    pub struct Timed<V, Tm = DeviceMicros<u32>> {
        pub t: Tm,
        pub value: V,
    }

    #[derive_shrink_wrap(borrowed, owned)]
    pub struct Label<'i, const N: usize> {
        pub text: MaxLen<&'i str, N>,
    }

    #[derive_shrink_wrap(owned, ww_repr = u8)]
    pub enum Packet<T, const N: usize>
    where
        T: Copy + Default,
    {
        Data([T; N]),
        Empty,
    }
    // --8<-- [end:generics]

    #[test]
    fn parameters_go_into_every_generated_impl() {
        let timed: Timed<u8> = Timed {
            t: DeviceMicros(1),
            value: 2,
        };
        let mut buf = [0u8; 16];
        assert_eq!(timed.to_ww_bytes(&mut buf).unwrap(), [1, 0, 0, 0, 2]);
        let label: Label<'_, 4> = Label {
            text: MaxLen::new("ab").unwrap(),
        };
        assert_eq!(label.to_ww_bytes(&mut buf).unwrap(), [b'a', b'b', 2]);
        let packet = Packet::<u8, 2>::Data([5, 6]);
        let bytes = packet.to_ww_bytes_owned().unwrap();
        assert!(matches!(
            Packet::<u8, 2>::from_ww_bytes_owned(&bytes),
            Ok(Packet::Data([5, 6]))
        ));
        let empty = Packet::<u8, 2>::Empty.to_ww_bytes_owned().unwrap();
        assert!(matches!(
            Packet::<u8, 2>::from_ww_bytes_owned(&empty),
            Ok(Packet::Empty)
        ));
    }
}

mod phantom {
    use core::marker::PhantomData;
    use shrink_wrap::prelude::*;

    // --8<-- [start:phantom]
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Volt; // a marker: no serdes, no SeriesColumns

    #[derive_shrink_wrap(
        borrowed,
        owned,
        series,
        final_structure,
        derive(Clone, Copy, Debug, PartialEq)
    )]
    pub struct Quantity<U> {
        pub value: i32,
        pub _unit: PhantomData<U>,
    }
    // --8<-- [end:phantom]

    #[test]
    fn a_marker_adds_no_bytes() {
        let quantity = Quantity::<Volt> {
            value: 3,
            _unit: PhantomData,
        };
        let mut buf = [0u8; 8];
        assert_eq!(quantity.to_ww_bytes(&mut buf).unwrap(), 3i32.to_le_bytes());
    }
}
