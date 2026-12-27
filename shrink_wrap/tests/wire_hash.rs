//! The wire hash (DER-27): one change to a type is another hash, and what can't change its bytes is none.

use shrink_wrap::prelude::*;
use shrink_wrap::wire_hash::{WireHash, mix, named};
use std::marker::PhantomData;

fn hash<T: WireHash>() -> u64 {
    T::WIRE_HASH.expect("the type has a hash")
}

/// One item per module, all named `Item`, so that only the change under test tells them apart.
macro_rules! variants_of_item {
    ($($module:ident { $($item:item)* })*) => {
        $(mod $module {
            #[allow(unused_imports)]
            use super::*;
            $($item)*
        })*
    };
}

variants_of_item! {
    base { #[derive_shrink_wrap(borrowed, self_describing)] pub struct Item { pub a: u8, pub b: Inner } }
    doc {
        /// Documented.
        #[derive_shrink_wrap(borrowed, self_describing)]
        #[derive(Clone)]
        pub struct Item {
            /// Documented.
            pub a: u8,
            pub b: Inner,
        }
    }
    added { #[derive_shrink_wrap(borrowed, self_describing)] pub struct Item { pub a: u8, pub b: Inner, pub c: u8 } }
    reordered { #[derive_shrink_wrap(borrowed, self_describing)] pub struct Item { pub b: Inner, pub a: u8 } }
    renamed { #[derive_shrink_wrap(borrowed, self_describing)] pub struct Item { pub x: u8, pub b: Inner } }
    wider { #[derive_shrink_wrap(borrowed, self_describing)] pub struct Item { pub a: u16, pub b: Inner } }
    signed { #[derive_shrink_wrap(borrowed, self_describing)] pub struct Item { pub a: i8, pub b: Inner } }
    directive { #[derive_shrink_wrap(borrowed, final_structure)] pub struct Item { pub a: u8, pub b: Inner } }
    wired { #[derive_shrink_wrap(borrowed, self_describing)] pub struct Item { #[wire(U4)] pub a: u8, pub b: Inner } }
    optional { #[derive_shrink_wrap(borrowed, self_describing)] pub struct Item { pub a: Option<u8>, pub b: Inner } }
}

#[derive_shrink_wrap(borrowed, self_describing)]
#[derive(Clone)]
pub struct Inner {
    a: u8,
}

#[test]
fn one_change_to_a_struct_is_another_hash() {
    let hashes = [
        ("base", hash::<base::Item>()),
        ("added", hash::<added::Item>()),
        ("reordered", hash::<reordered::Item>()),
        ("renamed", hash::<renamed::Item>()),
        ("wider", hash::<wider::Item>()),
        ("signed", hash::<signed::Item>()),
        ("directive", hash::<directive::Item>()),
        ("wired", hash::<wired::Item>()),
        ("optional", hash::<optional::Item>()),
    ];
    for (i, (a, hash_a)) in hashes.iter().enumerate() {
        for (b, hash_b) in &hashes[i + 1..] {
            assert_ne!(hash_a, hash_b, "{a} and {b}");
        }
    }
}

#[test]
fn docs_and_derives_leave_the_hash() {
    assert_eq!(hash::<base::Item>(), hash::<doc::Item>());
}

/// The same source built twice, as with and without a feature: `on` holds in one module only.
macro_rules! two_builds {
    ($($module:ident: $on:meta),*) => {
        $(mod $module {
            use super::*;

            #[derive_shrink_wrap(borrowed, self_describing, ww_repr = u4)]
            pub enum Choice {
                One,
                #[cfg($on)]
                Two(u8),
                Three,
            }

            #[cfg($on)]
            #[derive_shrink_wrap(borrowed, self_describing)]
            pub struct Leaf { a: u8, b: u8 }
            #[cfg(not($on))]
            #[derive_shrink_wrap(borrowed, self_describing)]
            pub struct Leaf { a: u8 }

            #[cfg($on)]
            const LEN: usize = 3;
            #[cfg(not($on))]
            const LEN: usize = 2;
            #[cfg($on)]
            type Number = u16;
            #[cfg(not($on))]
            type Number = i16;

            #[derive_shrink_wrap(borrowed, self_describing)]
            pub struct Middle { leaf: Leaf }
            #[derive_shrink_wrap(borrowed, self_describing)]
            pub struct Top { middle: Option<Middle> }
            #[derive_shrink_wrap(borrowed)]
            pub struct Listed<'i> { list: RefVec<'i, (u8, Middle)> }
            #[derive_shrink_wrap(borrowed, self_describing)]
            pub struct Len { list: [u8; LEN] }
            #[derive_shrink_wrap(borrowed, self_describing)]
            pub struct Alias { number: Number }
            #[derive_shrink_wrap(borrowed, self_describing)]
            pub struct Same { number: u8 }
        })*
    };
}

two_builds!(with: all(), without: any());

#[test]
fn a_feature_inside_changes_every_type_around_it() {
    assert_ne!(hash::<with::Choice>(), hash::<without::Choice>(), "variant");
    assert_ne!(hash::<with::Leaf>(), hash::<without::Leaf>(), "field");
    assert_ne!(
        hash::<with::Top>(),
        hash::<without::Top>(),
        "two levels down"
    );
    assert_ne!(
        hash::<with::Listed>(),
        hash::<without::Listed>(),
        "in a list"
    );
    assert_ne!(hash::<with::Len>(), hash::<without::Len>(), "array length");
    assert_ne!(
        hash::<with::Alias>(),
        hash::<without::Alias>(),
        "type alias"
    );
    assert_eq!(hash::<with::Same>(), hash::<without::Same>());
}

mod numbered {
    use super::*;
    #[derive_shrink_wrap(borrowed, self_describing, ww_repr = u4)]
    pub enum Choice {
        One,
        Three = 3,
    }
}
mod renumbered {
    use super::*;
    #[derive_shrink_wrap(borrowed, self_describing, ww_repr = u4)]
    pub enum Choice {
        One,
        Three = 4,
    }
}

#[test]
fn a_variants_number_counts() {
    assert_ne!(hash::<numbered::Choice>(), hash::<renumbered::Choice>());
}

struct Volt;
struct Ampere;
impl<L> WireHash<L> for Volt {
    const WIRE_HASH: Option<u64> = named("Volt");
}
impl<L> WireHash<L> for Ampere {
    const WIRE_HASH: Option<u64> = named("Ampere");
}

#[derive_shrink_wrap(borrowed, transparent)]
struct Amount<U, T, const STEP: u16> {
    value: T,
    unit: PhantomData<U>,
}

#[test]
fn parameters_count_in_the_type_only_too() {
    let base = hash::<Amount<Volt, u16, 1>>();
    assert_ne!(base, hash::<Amount<Ampere, u16, 1>>());
    assert_ne!(base, hash::<Amount<Volt, u8, 1>>());
    assert_ne!(base, hash::<Amount<Volt, u16, 10>>());
}

#[derive_shrink_wrap]
struct Tree<'i> {
    value: u8,
    children: RefVec<'i, Tree<'i>>,
    left: Option<RefBox<'i, Tree<'i>>>,
}

#[test]
fn a_type_that_contains_itself_has_a_hash() {
    assert_ne!(hash::<Tree>(), hash::<Inner>());
}

struct ByHand;

impl SerializeShrinkWrap for ByHand {
    const ELEMENT_SIZE: ElementSize = ElementSize::Sized { size_bits: 8 };

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), ShrinkWrapError> {
        wr.write_u8(1)
    }
}

impl<'i> DeserializeShrinkWrap<'i> for ByHand {
    const ELEMENT_SIZE: ElementSize = ElementSize::Sized { size_bits: 8 };

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, ShrinkWrapError> {
        rd.read_u8().map(|_| ByHand)
    }
}

#[derive_shrink_wrap(borrowed)]
struct AroundByHand<'i> {
    list: RefVec<'i, ByHand>,
}

#[derive_shrink_wrap(borrowed)]
struct TwoAround<'i> {
    inner: AroundByHand<'i>,
}

#[test]
fn a_hand_written_encoder_inside_leaves_no_hash() {
    assert_eq!(<AroundByHand as WireHash>::WIRE_HASH, None);
    assert_eq!(<TwoAround as WireHash>::WIRE_HASH, None);
}

#[derive_shrink_wrap(borrowed, self_describing, custom_wire_hash)]
struct Custom {
    value: u8,
}

impl<L> WireHash<L> for Custom {
    const WIRE_HASH: Option<u64> = mix(named("Custom"), Some(7));
}

#[derive_shrink_wrap(borrowed)]
struct AroundCustom {
    custom: Custom,
}

#[test]
fn a_crate_can_say_its_own_hash() {
    assert!(<AroundCustom as WireHash>::WIRE_HASH.is_some());
}

#[derive_shrink_wrap]
struct Left<'i> {
    right: Option<RefBox<'i, Right<'i>>>,
}

#[derive_shrink_wrap]
struct Right<'i> {
    left: Option<RefBox<'i, Left<'i>>>,
}

#[test]
fn types_that_contain_each_other_build() {
    let left = Left { right: None };
    let right = Right {
        left: Some(RefBox::Ref { value: &left }),
    };
    let mut buf = [0; 8];
    assert!(right.to_ww_bytes(&mut buf).is_ok());
}

#[test]
fn the_hash_is_the_same_on_every_target() {
    // `size_bench/fw` checks the same number on a Cortex-M0
    assert_eq!(
        hash::<Option<(u8, [U4; 3], &str)>>(),
        9_456_930_824_899_395_118
    );
}
