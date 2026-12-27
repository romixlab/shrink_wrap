//! `custom_wire_hash`: a wire hash written by hand.

use shrink_wrap::prelude::*;

// --8<-- [start:custom_wire_hash]
use shrink_wrap::wire_hash::{WireHash, mix, named};
use std::marker::PhantomData;

trait Unit {
    const SYMBOL: &'static str;
}

#[derive_shrink_wrap(borrowed, self_describing, custom_wire_hash)]
struct Reading<U: Unit> {
    value: u16,
    unit: PhantomData<U>,
}

impl<U: Unit, L> WireHash<L> for Reading<U> {
    const WIRE_HASH: Option<u64> = mix(named("Reading(value: u16)"), named(U::SYMBOL));
}
// --8<-- [end:custom_wire_hash]

struct Volt;
impl Unit for Volt {
    const SYMBOL: &'static str = "V";
}
struct Ampere;
impl Unit for Ampere {
    const SYMBOL: &'static str = "A";
}

#[test]
fn the_unit_is_part_of_the_hash() {
    let volts = <Reading<Volt> as WireHash>::WIRE_HASH;
    assert!(volts.is_some());
    assert_ne!(volts, <Reading<Ampere> as WireHash>::WIRE_HASH);
}
