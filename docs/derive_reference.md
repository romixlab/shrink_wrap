---
level: advanced
---

# Derive reference

This page lists every directive that `#[derive_shrink_wrap(..)]` accepts, and the attributes it reads on fields and
variants. Start with [Derive](derive.md) for the basics.

The order of directives doesn't matter to the parser. The codebase and the examples write them in this order:

```text
borrowed, owned, cfg_attr*, derive*, non_exhaustive, final_structure|self_describing|sized|sparse|transparent,
elide_defaults, ww_repr,
discriminants, display, validate, series|series(no_store)|series(cells), no_future_version|future_version
```

| Directive                                          | Section                                                                     |
|----------------------------------------------------|-----------------------------------------------------------------------------|
| `borrowed`, `owned`                                 | [Generated types](#generated-types)                                          |
| `cfg_attr..`, `derive..`, `non_exhaustive`          | [Attributes on the generated types](#attributes-on-the-generated-types)      |
| `final_structure`, `self_describing`, `sized`       | [Size assumptions](size_assumptions.md)                                      |
| `fixed_layout`, `head_tail`, `sparse`               | [Fixed and sparse layouts](layouts.md)                                       |
| `transparent`                                       | [`transparent`](#transparent)                                                |
| `elide_defaults`                                    | [`elide_defaults`](#elide_defaults)                                          |
| `ww_repr`, `discriminants`, `no_future_version`, `future_version` | [Enums](#enums)                                               |
| `display`, `validate`                               | [Messages and checks](#messages-and-checks)                                  |
| `series`, `series(no_store)`, `series(cells)`       | [`series`](#series)                                                          |
| generics (`struct Timed<T>`, `Buf<const N: usize>`) | [Generics](#generics)                                                        |
| `crate_path`                                        | [`crate_path`](#crate_pathpath)                                              |
| `#[wire(W)]` on a field                             | [`#[wire(W)]` field attribute](#wirew-field-attribute)                      |
| `#[default]`, `#[flag]`, `#[slot]`, `#[future_version]`, `#[cfg]` | [Field and variant attributes](#field-and-variant-attributes) |
| `#[attr_owned(..)]`, `#[attr_borrowed(..)]` on a field or variant | [Attributes for one generated type](#attributes-for-one-generated-type) |

## Generated types

Which types the macro generates follows from the fields: see
[borrowed, owned, or both?](../basic/borrowed_and_owned.md#which-types-the-derive-makes).

### `borrowed`, `borrowed(<cfg predicate>)`

`borrowed` asks for the [[borrowed]] type. An
[ambiguous](../basic/borrowed_and_owned.md#which-types-the-derive-makes) type needs it, since the derive doesn't
generate a borrowed type for it otherwise. A type that is borrowed anyway uses `borrowed(..)` to gate it behind a
`cfg` predicate:

```rust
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
```

### `owned`, `owned(<cfg predicate>)`

`owned` generates the [[owned]] type, which turns [[borrowed]] fields into their owned equivalents (see the
[type mapping](derive.md#type-mapping)). Bare `owned` generates it always, and `owned(<cfg predicate>)` gates it,
usually behind a feature:

```rust
#[derive_shrink_wrap(owned(feature = "std"), derive(Debug))]
pub struct FullVersion<'i> {
    pub crate_id: &'i str,
}
```

With `feature = "std"`, this additionally generates

```rust
#[cfg(feature = "std")]
#[derive(Debug)]
pub struct FullVersionOwned {
    pub crate_id: String,
}
```

along with `SerializeShrinkWrapOwned` / `DeserializeShrinkWrapOwned` impls that produce and consume the exact same
bytes as the borrowed side. The borrowed type has a `MAX_SIZE`, the worst-case serialized size, which is `Some` when
every field is bounded (see [`MaxLen`](../advanced/bounded_values.md#worst-case-size-at-compile-time)). The owned
type doesn't have it yet.

## Attributes on the generated types

### `derive(..)`, `derive_owned(..)`, `derive_borrowed(..)`

These directives add derives to the generated types, as Rust's own `#[derive(..)]` does; paths such as
`core::fmt::Debug` work too. `derive(..)` applies to every generated type. `derive_owned` and `derive_borrowed` apply
to the [[owned]] or the [[borrowed]] type only, for a trait that only makes sense or compiles on one side. `Copy` is
an example, which an owned type with a `String` can never implement:

```rust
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
    let v = Version { major: 1, minor: 2, patch: 3, label: None };
    let v2 = v; // fine, `Version` is `Copy` (via `derive_borrowed`)
    let _ = v; // still usable
    let _ = v2;
}
```

### Outer attributes

Attributes written next to `#[derive_shrink_wrap(..)]`, such as `#[derive(..)]`, `#[cfg_attr(..)]` or
`#[allow(..)]`, stay on the generated type with the item's own name. That is the [[borrowed]] type for `Type<'i>`, and
`TypeOwned` when the item is written as `TypeOwned`. The [[owned]] mirror of a borrowed type gets its derives through
`derive_owned(..)`. So the derive can sit behind an optional feature, with the plain derives written once:

```rust
#[cfg_attr(
    feature = "shrink_wrap",
    derive_shrink_wrap(borrowed, owned(feature = "std"), derive_owned(Clone, Debug, PartialEq), final_structure)
)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Counted<'i> {
    pub name: &'i str,
    pub exp: i8,
}
```

On an enum, `#[repr(..)]` is left out: `ww_repr` sets the enum's representation.

### `cfg_attr(..)`, `cfg_attr_owned(..)`, `cfg_attr_borrowed(..)`

These directives copy a `#[cfg_attr(condition, attr, ..)]` as written onto every generated type, the [[owned]] type
only or the [[borrowed]] type only. Each may appear more than once. The macro doesn't interpret the contents, so any
valid `cfg_attr` body works, such as one for optional trait impls:

```rust
#[derive_shrink_wrap(
    borrowed,
    owned(feature = "std"),
    derive(Debug, PartialEq, Eq),
    cfg_attr_borrowed(feature = "defmt", derive(defmt::Format)),
    cfg_attr_owned(feature = "serde", derive(serde::Serialize, serde::Deserialize)),
    ww_repr = nib,
    sized
)]
pub enum Level {
    Low,
    High,
}
```

`defmt::Format` ends up only on `Level`, and only with the `defmt` feature. `serde`'s traits end up only on
`LevelOwned`, and only with `feature = "serde"`.

### `non_exhaustive`

Puts `#[non_exhaustive]` on the generated types, so a `match` outside the defining crate needs a `_` arm. Use it
together with [`#[cfg]` on variants](#cfg-on-enum-variants).

## Enums

### `ww_repr = <repr>` (enums only)

`ww_repr` sets the wire representation of an enum's [[discriminant]]. Every enum needs it, and a struct must not set
it.

| `ww_repr`              | Discriminant                                 |
|------------------------|----------------------------------------------|
| `u1`..`u31`, `ub1`..`ub32` | that many bits, bit-aligned              |
| `nib`                  | a 4-bit nibble                               |
| `u8`, `u16`, `u32`     | byte-aligned                                 |
| `unib32`               | `UNib32`, variable length, 1 or more nibbles |

Pick the smallest one that fits the number of variants you will ever need. It sets the discriminant's size and, with
`sized`, the size of the whole enum:

```rust
// Fits in 2 bits (up to 4 variants): a fifth variant would be a breaking change.
#[derive_shrink_wrap(borrowed, derive(Debug), ww_repr = u2, sized)]
enum Pull { None, Up, Down, UpDown }

// Variable length: room to grow past the initial variant count without a repr change.
#[derive_shrink_wrap(borrowed, derive(Debug), ww_repr = unib32, self_describing)]
enum ErrorCode { NotFound, Timeout, /* ... */ }
```

Every generated enum gets an inherent `fn discriminant(&self) -> <repr's native type>`, whether or not
[`discriminants`](#discriminants-enums-only) is used. The [showcase](showcase_flags.md#the-width-of-a-discriminant)
explains how to pick a width, and when an `Option<bool>` beats an enum.

### `no_future_version`, `future_version = <Name>` (enums only)

An [[evolvable]] enum gets `Unknown(u32)` for [[discriminant|discriminants]] from a newer version (see
[enum variants from a newer version](derive.md#enum-variants-from-a-newer-version)). The table shows which enums get
it:

| Enum                                                                       | Gets the variant                                                                       |
|----------------------------------------------------------------------------|----------------------------------------------------------------------------------------|
| `Unsized` (the default) with a free discriminant in its `ww_repr`           | yes, as `Unknown(u32)`                                                                 |
| `no_future_version`                                                        | no: complete by nature (`Level`, `Parity`), or its readers must fail on a newer value |
| `future_version = Newer`                                                   | yes, as `Newer(u32)`: needed when `Unknown` is a variant of its own                    |
| every discriminant of the repr taken (`ww_repr = u1` with two variants)    | no                                                                                     |
| `final_structure`, `self_describing`, `sized`                              | only when written: they can't skip a newer variant's fields                            |
| written `#[future_version] X(u8)`, `X(u16)` or `X(u32)`                     | as written                                                                             |

`no_future_version` leaves it out. It suits an enum that is complete by nature. It also suits one whose readers must
fail on a value they don't know, such as a [[request]] kind that a device can't act on. `future_version = <Name>`
names the variant, when `Unknown` is taken:

```rust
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
```

The variant, written or generated, follows these rules:

- The variant is last. It has one `u8`, `u16` or `u32` field, which holds the discriminant, and has no discriminant
  of its own and no `#[cfg]` (DER-25).
- A smaller field keeps a small enum small: with `niche`, `Prefix`'s `Unknown(u16)` makes it 4 bytes instead of 8. A
  known discriminant beyond the field's type is a compile error. A discriminant read from the data beyond it fails
  with `Error::EnumFutureVersionOrMalformedData`, as without the variant.
- The enum's bytes, `ELEMENT_SIZE` and `MAX_SIZE` are the same as without the variant.
- New variants may carry data only in an `Unsized` enum, whose size slot skips their fields. A `sized` or
  `self_describing` enum has no size slot, so a reader can only read past new unit variants.
- Writing `Unknown(d)` writes the discriminant `d` without fields, so a newer reader gets the variant back if it has
  no fields. A `d` that doesn't fit `ww_repr`, or that is a known variant's, gives `Error::SubtypeOutOfRange`. A
  `Series` doesn't write it at all (`Error::EnumFutureVersionOrMalformedData`), because the walk can't know its
  fields.

Either directive is an error next to a written `#[future_version]` variant. `future_version = <Name>` is also an
error on an enum that can't get one: one that isn't `Unsized`, or whose discriminants are all taken.

### `niche` (enums only)

The generated enum gets no `#[repr]`, so Rust is free to keep the tag in a niche of a variant's field. Without it,
the derive sets the enum's repr to the native type of its `ww_repr` (`u32` for `unib32`), which makes the tag that
wide in memory. The bytes on the wire are the same either way, and so is `discriminant()` (a `match` instead of a
read of the tag):

```rust
// a one-byte handle with spare values
#[derive_shrink_wrap(borrowed, sized, ww_repr = u4)]
enum Handle { A, B, C }

#[derive_shrink_wrap(borrowed, self_describing, ww_repr = unib32, niche)]
enum Prefix { Unit, Milli, Kilo, Exact(Handle) }

// without `niche`: a u32 tag and the handle, 8 bytes
assert_eq!(size_of::<Prefix>(), 1);
```

Rust fills a niche when one variant carries data and the others don't. It also does when the data of all of them fits
around the same niche. Otherwise the enum is as large as a tagged one, never larger. Variants have no explicit
[[discriminant]] values in Rust, so `as` casts don't compile; use `discriminant()` instead. `exact_units::Prefix`
uses `niche` to hold a scale chosen at run time in one byte, and `tests/niche.rs` tests it.

### `discriminants` (enums only)

`discriminants` also generates a fieldless `{Name}Discriminants` enum. It has only the variants, without payloads,
and a `.discriminant()` function of its own. It lets you commit to the variant you are writing before you build its
payload. A streaming or builder API uses it to reserve space for the [[discriminant]], keep writing, and decide the
final variant afterwards:

```rust
#[derive_shrink_wrap(borrowed, derive(Debug, PartialEq, Eq), ww_repr = nib, discriminants)]
enum EventKind<'i> {
    Value { data: RefVec<'i, u8> },
    Written,
}

fn discriminant_ahead_of_time() {
    // `EventKindDiscriminants` can be produced (and its wire discriminant read) without ever
    // constructing an `EventKind::Value`'s `data` field.
    let placeholder = EventKindDiscriminants::Value;
    let full = EventKind::Value { data: RefVec::new_bytes(&[1, 2, 3]) };
    assert_eq!(placeholder.discriminant(), full.discriminant());
}
```

This is how `ww_client_server`'s response builder writes a placeholder discriminant up front, then patches it once
the actual variant is known (see the
[showcase](showcase_borrow.md#choosing-the-variant-after-the-payload)).

### `#[cfg(..)]` on enum variants

A variant can be compiled out, usually behind a cargo feature, when only some targets need it. A firmware enables the
few variants it uses, and a host enables all of them.

```rust
#[derive_shrink_wrap(borrowed, non_exhaustive, self_describing, ww_repr = unib32)]
pub enum Number {
    U8(u8),
    #[cfg(feature = "f32")]
    F32(f32),
    #[cfg(feature = "u128")]
    U128(u128),
}
```

- **The [[wire format]] does not depend on it.** [[discriminant|Discriminants]] are numbered over all variants.
  `U128` is 2 with or without `f32`, so two builds with different features agree on every variant they share.
- The variant, its code and its part of the size exist only where the predicate holds. Without `u128` the enum above
  is 8 bytes in memory instead of 32, and no 128-bit code is linked.
- Reading a compiled-out variant gives the
  [`#[future_version]`](#no_future_version-future_version-name-enums-only) variant with its discriminant, such as
  `Unknown(1)`, as a variant from a newer version would. Without that variant it gives `Error::EnumVariantDisabled`;
  an unknown number is still `EnumFutureVersionOrMalformedData`.
- Writing `Unknown(d)` of a discriminant compiled out here is allowed and gives the same bytes back.
  `ww_client_server`'s `RequestKind` relies on it. A firmware without the `multi` feature reads a multi [[request]]
  as `Unknown(1)` and answers that it doesn't support it.
- [[introspection|Introspection]], API [[snapshot|snapshots]] and type signatures list every variant whatever
  features are on. They come from the source, not from the compiled type. A firmware built with a few
  variants and a host built with all of them have the same definition and connect (`tests/cfg_variants`). A call
  with a variant that the device lacks fails there with `ArgsDesFailed`.
- A `sized` enum needs at least one variant without `#[cfg]`, so its size can't change with features.
- Cargo unifies features across a build. A crate that matches such an enum without a `_` arm stops compiling when
  another crate enables one more variant. [`non_exhaustive`](#non_exhaustive) makes the `_` arm mandatory outside the
  defining crate.

`ww_numeric::NumericValue` uses `#[cfg]` on its variants. The derive doesn't support `#[cfg]` on fields: it would
change the bytes.

## Messages and checks

### `display`

`display` implements `core::fmt::Display` and `core::error::Error` for every generated type, [[borrowed]] or
[[owned]] (DER-12). The `Error` impl is bare, without `source()`. The message is the first doc line: a struct's own,
or each variant's own for an enum.

- The derive drops the trailing period, as Rust's convention for error messages asks, so the message reads well
  inside a longer one. It keeps a trailing `...`.
- The derive fills in `{field}` from the type's own field of that name, and format specs work too (`{field:#x}`). A
  tuple struct's or tuple variant's fields are `{0}`, `{1}`, and so on.
- `#[display("..")]` replaces the doc line and is used as written. It serves a tuple variant's fields, or a doc line
  that should say more than the message, as in the error enums of APIs ([Errors](../api/errors.md)).

```rust
#[derive_shrink_wrap(owned(feature = "std"), derive(Debug, PartialEq, Eq, Clone), display, ww_repr = unib32)]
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
    assert_eq!(IoError::Unsupported.to_string(), "Not supported by this device");
    assert_eq!(IoError::InUse { by: "USART2" }.to_string(), "In use by USART2");
    assert_eq!(IoError::Fault { code: 0xBEEF }.to_string(), "Hardware fault 0xbeef");
    assert_eq!(IoError::Wrapped(7).to_string(), "wrapping: 7");
    // the owned side gets it too
    assert_eq!(IoErrorOwned::Unsupported.to_string(), "Not supported by this device");
}
```

A variant with neither a doc comment nor `#[display("..")]` is a compile error that names it, so a message is never
silently missing. The `#[future_version]` variant always has one, written or not. A field that the message doesn't
mention stays unused. On a device, `display` costs nothing while nothing calls it, because the linker drops it.
Turning it on for an API's error types therefore has no `no_std` downside.

### `validate = path`

`validate` applies to structs only, not to `sparse`, `fixed_layout` or `head_tail` ones (SW-58). `path` names a
function `fn(&T) -> Result<(), shrink_wrap::Error>`. The reader calls it on every value it has just read, before
returning the value, and its error becomes the result of the read. That includes every item read from a `Series`
(with `series`).

Use it for a range or invariant that the field types can't express. The type stays the derived one, which the API
model describes to [[dynamic client|dynamic clients]] (`ww introspect`). With both a [[borrowed]] and an [[owned]]
type generated, the reader calls the function with each, so it must accept both. A type that is the same on both
sides, like `ww_date_time::Year`, needs one function. The API model parser ignores the directive.

```rust
#[derive_shrink_wrap(self_describing, validate = Year::validate)]
pub struct Year { shifted: UNib32 }

impl Year {
    fn validate(&self) -> Result<(), shrink_wrap::Error> { /* ... */ }
}
```

The function may return `Result<(), shrink_wrap::refused::Refused>` instead (SW-76). A `Refused` holds the stored
number that the function refused and the rule it broke: `Rule::Range { low, high }`, `NotNan`, `Finite`, `NotZero` or
`NoValue`. The read still fails with `Error::SubtypeOutOfRange`. So `Error` stays a fieldless `u32`, and a firmware's
`Result`s stay a register wide.

With the `refused` feature, which `std` turns on, `from_ww_bytes_explained` returns a `ReadError { error, refused }`
with the numbers. Its `Display` reads `101 is out of 0..=100`, also for a value nested at any depth, read latched or
in a list. The first refusal of a read is the one explained. In a latched struct the fields after an error read 0,
and a hook that refuses that 0 (an `IndexFrom1`) keeps nothing. So `{ timeout: 6000, channel: 2 }` reads
`6000 is out of 1..=5000`.

The reader holds a pointer to the caller's `refused::Slot` (`BufReader::new(buf).with_refusal_slot(&slot)`), and
every reader split off it shares the slot. A reader made with `BufReader::new` has no slot, so a decode inside a hook
or another read on the same thread never mixes in. The slot makes the reader one pointer larger, 40 to 48 B on a
64-bit host. Without the feature, as on firmware, the reader doesn't grow and the numbers are dropped where they are
made.

For a [[borrowed]] type, `from_ww_bytes_explained(buf, &slot)` takes the slot, as the value may keep a reader of the
bytes. The numbers are the value's stored ones, without its type or unit: the caller knows which type it read. A
`Series` item refused this way fails with the plain error.

```rust
use shrink_wrap::refused::{Refused, RefusedNum};

#[derive_shrink_wrap(owned, transparent, validate = Percent::validate)]
pub struct Percent(u8);

impl Percent {
    fn validate(&self) -> Result<(), Refused> {
        match self.0 {
            0..=100 => Ok(()),
            v => Err(Refused::out_of(RefusedNum::Int(v.into()), RefusedNum::Int(0), RefusedNum::Int(100))),
        }
    }
}

let err = Percent::from_ww_bytes_explained(&[101]).unwrap_err();
assert_eq!(err.to_string(), "101 is out of 0..=100");
```

## `series`

`series` implements `shrink_wrap::series::SeriesColumns` for the [[borrowed]] and the [[owned]] type (SW-60). The
type can then be the item of a `Series<T>`, a list written column by column, or a field of one. A struct's fields are
columns in declaration order. An enum is a run of its tags and then each data variant's fields. Fields of user types
need `series` on their type too.

```rust
#[derive_shrink_wrap(borrowed, owned, series, final_structure)]
pub struct Volt { pub prefix: Prefix, pub value: NumericValue }
```

What a `Series` doesn't take in its first version is a compile error naming the field: `RefBox` (recursive types),
`Result`, lists other than of `u8`, ranges, `TailSize`; `sparse` and tuple structs, `head_tail`. `#[series(opaque)]`
on a named field writes it as an opaque run of its own bytes instead, so any serializable type fits. Such a field
needs `PartialEq`, because a value is written again where it changed.

`series` also implements `shrink_wrap::series::SeriesStore` (SW-62), room for `N` items as an array per leaf field
([collecting items on a device](series_store.md)). It adds the size bounds `MAX_ITEM_BITS` and `MAX_FIXED_BITS`
([sizes of series](series_sizes.md#the-most-a-batch-can-take)). `series(no_store)` leaves the store out, for a type
with a store written by hand or with a field whose type has none. A type with a `#[series(opaque)]` field gets no
store anyway. `series(cells)` also implements `SeriesCells`, the store as atomics for a writer in an interrupt
([cells](series_store.md#cells-a-store-shared-with-an-interrupt)); every field type needs it too.

## `transparent`

`transparent` makes a struct exactly its one field on the wire (DER-18). The struct has one field that isn't zero
bits; any others are `PhantomData<..>` or `()`. It is a new type that adds meaning, such as a unit, an index or a
checked range, for free. Its `ELEMENT_SIZE`, `PUSHES_LEN` and `MAX_SIZE` are the field's, and serializing and
deserializing call the field's own. The bytes are therefore the plain field's wherever the struct is: in an
[[evolvable]] or `sized` parent, in a `Vec`, `Option`, array or `Series`, or alone.

```rust
#[derive_shrink_wrap(borrowed, owned, transparent, series, derive(Debug, PartialEq, Clone, Copy))]
pub struct Count(pub u64);

#[derive_shrink_wrap(borrowed, owned, transparent, series, derive(Debug, PartialEq, Clone, Copy))]
pub struct Volts<U> { pub value: f32, pub _unit: PhantomData<U> }

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Ac; // a unit marker, no serdes

#[derive_shrink_wrap(borrowed, owned, sized, derive(Debug, PartialEq, Clone, Copy))]
pub struct Reading { pub on: bool, pub count: Count, pub volts: Volts<Ac> }
```

`Count` is `Sized { size_bits: 64 }` like a `u64`, so `Reading` can be `sized`, and `Count(u64::MAX)` alone is
`ff ff ff ff ff ff ff ff`. Without `transparent` a one-field struct is evolvable (`Unsized`, a length stored in its
parent), and `final_structure` keeps its size class `UnsizedFinalStructure` even around a `u64`. The
[conformance corpus](conformance.md) has every position (`transparent.*` cases), each with the bytes of its plain
twin.

- It works with [[borrowed]] and [[owned]] types: `Label<'i>(&'i str)` gets `LabelOwned(String)`. Generics work
  too, and a parameter used only in `PhantomData` gets no bounds, as [Generics](#generics) explains. Tuple and named
  structs, `validate` (a check of the value just read, such as a range) and `display` go with it as well. A
  `#[repr(transparent)]` on the struct stays.
- With `series` / `series(cells)` the struct forwards `SeriesColumns`, `SeriesStore` and `SeriesCells` to the field:
  the same columns, store and cells, and a wrapped enum keeps its tag. The field's type needs `series` (or
  `series(cells)`) too.
- A compile error names the type in these cases: no field or two fields that aren't zero bits, or `sparse`,
  `fixed_layout`, `head_tail` or an enum. A size assumption (`sized`, `final_structure`, `self_describing`) is an
  error too, since the size is the field's. So is `#[default]` or `#[series(opaque)]` on the field.
- As a field of a derived type, a wrapper costs what its plain field costs (DER-20). The derive writes and reads it
  on the field's own latched path (`write_le32_latch`, one `latched()` per type for a `u32`). The code is therefore
  the plain field's; see [code size](code_size_bytes.md#transparent-fields). A wrapper with `validate` is latched
  too: a value out of range is kept as the error, and the type returns the first error as before.
- `transparent` is part of the type's wire contract, like a [size assumption](size_assumptions.md). Turning it on or
  off for a released type changes its bytes wherever the type isn't already `sized`.
- The API model records the flag (`ww_self::ItemStructExtra::transparent`), and the [[dynamic client]], Python and
  the `ww` CLI read it the same way. A reader built before the flag existed sees a struct of one field. It reads the
  same bytes inside a parent. It can't read a wrapper around an evolvable (`Unsized`) type on its own, though,
  because it expects a length that the derive doesn't write.

## `elide_defaults`

With `elide_defaults`, an [[evolvable]] struct leaves its trailing `#[default = ..]` fields off the wire while they
hold their default (SW-85).
The bytes are then those of the struct without these fields, which readers already read as the defaults (see
[evolving types](derive.md#evolving-types)). Adding a new trailing `#[default = ..]` field then never changes the
bytes of a value that doesn't use it:

```rust
#[derive_shrink_wrap(borrowed, derive(Debug, PartialEq))]
struct MetaV1 {
    id: u16,
    kind: u8,
}

#[derive_shrink_wrap(borrowed, owned, elide_defaults, derive(Debug, PartialEq))]
struct Meta<'i> {
    id: u16,
    kind: u8,
    #[default = None]
    effects: Option<&'i str>,
    #[default = None]
    track: Option<u8>,
}
```

| Value of `Meta`                                     | Bytes                            | Without `elide_defaults`         |
|-----------------------------------------------------|----------------------------------|----------------------------------|
| `{ id: 7, kind: 1, effects: None, track: None }`    | `07 00 01`, the bytes of `MetaV1` | `07 00 01 00`                    |
| `{ .., effects: Some("blink"), track: None }`       | `07 00 01 80 62 6c 69 6e 6b 05`  | the same                         |
| `{ .., effects: None, track: Some(3) }`             | `07 00 01 40 03`                 | the same                         |

These rules hold for both the [[borrowed]] and the [[owned]] type:

- The writer leaves off the longest run of fields at the end of the struct in which every field qualifies. A field
  qualifies when it has `#[default = ..]`, holds its default and reads back as that default from the end of the
  data. Every field before the run is written, a field at its default too: `effects: None, track: Some(3)` writes
  `effects`.
- A field holds its default when `PartialEq` says it equals the `#[default = ..]` expression, evaluated where the
  value is written (no allocation for defaults like `None`, `0`, `""`, `String::new()` or `Vec::new()`). The types
  of these fields need `PartialEq`; type parameters of the struct get `PartialEq` and the deserialize trait as
  bounds of the writer too.
- A field missing from the data reads as its default when its read runs out of data
  ([evolving types](derive.md#evolving-types)). A read can also take the zero bits at the end of the last byte, or
  the free nibble next to the lengths. The writer therefore also reads the field from a single zero byte. It
  leaves the field off only when that read gives the default or runs out of data.
- A `bool` with `#[default = true]` after a `bool`, or `#[default = "none"]` on a string, is written even at its
  default. `None`, `false`, `0`, an empty string or list and any default of a byte-aligned number are left off. The
  value read back is always the one written.
- An old reader skips nothing, and a new reader of old data reads the defaults, as with any evolved struct. Nested in
  a parent, the struct's size slot counts only what it wrote. `MAX_SIZE` is the same as without the directive, a
  bound for every value.
- The directive is a compile error on an enum and on a struct with a size assumption (`sized`, `final_structure`,
  `self_describing`), whose readers expect every field. It is also an error with `sparse`, `transparent`,
  `fixed_layout`, `head_tail` or `series`, which lay out every field themselves. A struct without `#[default = ..]`
  fields can't take it either, nor can a defaulted `Option` or `Result` whose flag `#[flag]` moves.
- Turning `elide_defaults` on changes the bytes of values that hold the defaults. They become the bytes that an older
  version of the type, without the defaulted fields, wrote. Readers of every version read them.

## Generics

Structs and enums can have type and const parameters, defaults and a where clause, next to their lifetime (DER-14):

```rust
#[derive_shrink_wrap(borrowed, owned, series, final_structure)]
pub struct Timed<V, Tm = DeviceMicros<u32>> { pub t: Tm, pub value: V }

#[derive_shrink_wrap(borrowed, owned)]
pub struct Label<'i, const N: usize> { pub text: MaxLen<&'i str, N> }

#[derive_shrink_wrap(owned, ww_repr = u8)]
pub enum Packet<T, const N: usize> where T: Copy + Default { Data([T; N]), Empty }
```

- Each generated impl bounds the type parameters by its own trait. The [[borrowed]] side uses
  `T: SerializeShrinkWrap + DeserializeShrinkWrap<'i>`, the [[owned]] side the owned traits, and `series` adds
  `SeriesColumns<'i>`. The derive carries the bounds next to the parameters and the where clause into the definition
  and every impl as written. What a field needs beyond that is yours to add: an array `[T; N]` is read into a
  default one, so it needs `T: Default`.
- A type parameter that the fields use only inside `PhantomData<..>` gets none of these bounds (DER-15), so a
  [[unit marker]] needs no impls of its own. `PhantomData<T>` is zero bits (`Sized { size_bits: 0 }`, like `()`)
  and has no column in a `Series`. A `Quantity<Volt>` writes the same bytes as the struct without the field:

    ```rust
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Volt; // a marker: no serdes, no SeriesColumns

    #[derive_shrink_wrap(borrowed, owned, series, final_structure, derive(Clone, Copy, Debug, PartialEq))]
    pub struct Quantity<U> { pub value: i32, pub _unit: PhantomData<U> }
    ```

    A parameter that a field also uses outside `PhantomData` keeps its bounds. A use that the derive doesn't look into
    counts as a real one: inside a macro, a qualified path `<T as Tr>::X` or a function pointer. The derive's own
    `derive(Clone, Copy, ..)` is Rust's and still asks `U: Clone, Copy`, which the unit marker derives anyway.
- The size of `T` and `N` is part of the type's: `Timed<u32>` is `final_structure`, `Timed` of an [[evolvable]]
  struct holds an `Unsized` field, and a `sized` `Buf<const N: usize> { len: u8, data: [u8; N] }` is `8 + 8 * N`
  bits. A `sized` enum's variants must be one size for the arguments it is used with
  (`enum Either<T> { Left(T), Right(T) }` always is). The const asserts that check a `sized` or `final_structure`
  type next to its definition can't name a generic type. The derive leaves them out, and the check happens where the
  size is used.
- Const parameters can be of any type Rust takes (integers, `bool`, `char`) and go wherever a const goes: array
  lengths, `MaxLen<T, N>`, `TailSize<N>`, arguments of other types (`Buf<N>`).
- With a lifetime, `Tagged<'i, T>` gets the owned `TaggedOwned<T>`. A bound or where clause that names `'i` only
  fits the borrowed side; keep those on types that are only `borrowed`.
- `display` works on generic types: a field the message prints needs a `Display` bound, and `Error` is implemented
  where the type is `Debug`. `validate` takes a generic function (`validate = Ordered::check` with an
  `impl<T: PartialOrd> Ordered<T>`). The `discriminants` enum has unit variants only, so no parameters.
- `fixed_layout`, `head_tail` and `sparse` lay out one concrete type, and reject generics with an error naming the
  type.
- In an API (API-43), a generic type is used with its arguments, as in `fn sum(window: Window<4>)`, and the API model
  holds it once with its parameters. Const parameters there are integers or `bool` (`usize` is `u64`); a `char` one
  is an error naming the type. See [generic types in an API](../advanced/generic_types.md#generic-types-in-an-api).

## `crate_path(<path>)`

Generated code refers to `shrink_wrap` items by path, so the macro needs no import. The names it uses, such as
`BufReader`, `Error` and `ElementSize`, never clash with the names in your code. The macro finds the crate in
`Cargo.toml`: `::shrink_wrap` (or whatever it is renamed to), or `::wire_weaver::shrink_wrap` when only
`wire_weaver` is a dependency. `crate_path(..)` overrides that, for a crate that reaches `shrink_wrap` through some
other re-export:

```rust
#[derive_shrink_wrap(borrowed, crate_path(my_framework::shrink_wrap))]
struct Point { x: u8, y: u8 }
```

When neither crate is a dependency and nothing is given, the names are left unqualified and
`use shrink_wrap::prelude::*` is needed.

## `#[wire(W)]` field attribute

With `#[wire(W)]`, a field keeps a plain Rust integer and is written as the wire type `W`, a narrower bit-sized one
or a variable-length one (DER-19). The code that uses the struct sees `i8` and `u64`, the bytes are those of `I4` and
`UNib32`:

```rust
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
```

`Wired { small: -7, count: 300, raw: 0xABC, last: true }` is the 4 bytes `9c d4 ab c8` (conformance case
`wire.struct`), where plain fields would take 12. These are the same bytes as a struct with fields of type `I4`,
`UNib32`, `U12` and `bool`. A type can therefore move between the two forms without a wire change.

On write, the derive checks the value against `W`'s range: `small: 9` is `Err(Error::SubtypeOutOfRange)`, never a
cut or wrapped value, and never a panic. On read, it widens `W` back to the field's type. A value of `W` that doesn't
fit the field, such as an `UNib32` above `u16::MAX` read into a `#[wire(UNib32)] u16`, is `Error::SubtypeOutOfRange`
too.

The conversion is the runtime trait `shrink_wrap::WireAs<T>`: `from_plain` when the value is written, `into_plain`
when it is read. It comes in three forms:

| Form | The field | `W` |
|---|---|---|
| An integer as a narrower or variable-length integer | A plain integer: `u8`..`u128`, `i8`..`i128`, `usize`, `isize`. | An integer of 64 bits or less with the same signedness: `u8`..`u64`, `i8`..`i64`, `Nibble`, `U1`..`U64`, `I2`..`I64`, `UNib32`, `UVlq32`, `UVlq64`, `INib32`, `IVlq32` or `IVlq64`. `shrink_wrap` implements `WireAs` for these pairs. |
| A handle as the value it stands for (DER-23) | Any type `T`, cloned to be written (free for a `Copy` handle). | A user type without a lifetime that implements `WireAs<T>` for the field's type: a one-byte index in Rust that writes the full value it stands for (example below). |
| A checked type as an integer (DER-23) | A user type `T` without a lifetime, with `impl WireAs<T> for W`. | An integer type of the first form. `exact_units::Prefix::Pow10(#[wire(i8)] Pow10Exp)` writes a plain `i8` and turns an exponent that isn't allowed (an SI prefix's) into `Error::SubtypeOutOfRange` when it is read. |

Any other pair is a compile error naming the field. The attribute behaves the same in these places:

- It works on struct fields, tuple struct fields and enum variant fields, with `#[default = ..]`, and in `sized` and
  `final_structure` types, where the size is `W`'s.
- `#[cfg_attr(pred, wire(W))]` writes the field as `W` only where `pred` holds. That would change the bytes between
  builds, so the derive adds a `compile_error!` for builds where `pred` doesn't hold. Use it to keep `shrink_wrap` an
  optional dependency of a type crate (`cfg_attr(feature = "shrink_wrap", wire(I4))`), not to switch formats. The
  `wire(..)` must be alone in its `cfg_attr`.
- In a `series` type, an integer `W` is a column of `W` (`shrink_wrap::series::Wired<W, T>`). A user `W` is an
  opaque run of its bytes (`series::WiredOpaque<W, T>`), the same bytes as a `#[series(opaque)]` field of type `W`.
  The writer builds each changed value with `from_plain`. The API model marks the field series-opaque, so the
  [[dynamic client]] reads it the same way.
- Both forms keep `T` in a store and in cells (`SeriesStore`, and `SeriesCells` for `series(cells)`), so a one-byte
  handle stays one byte per row. `T` needs `Clone + PartialEq`, and `W` needs no `series` of its own. A value out of
  `W`'s range fails when the series is written.
- The API model (`ww_self`) records `W` as the field's type. The dynamic client, `wire_weaver_py` and the C generator
  therefore read and write it as `W` with nothing of their own. The walker also finds `wire(W)` inside `cfg_attr`.
- `#[wire(W)]` doesn't work yet inside `Option`, arrays and lists, or in `fixed_layout` and `head_tail` types, which
  reject it with a compile error (DER-21).

A handle written as the value it stands for (DER-23):

```rust
use shrink_wrap::{Error, prelude::*};

#[derive_shrink_wrap(borrowed, owned, self_describing, derive(Debug, PartialEq, Clone, Copy))]
pub struct Scale { num: u32, den: u32 }

static SCALES: [Scale; 2] = [Scale { num: 1, den: 1 }, Scale { num: 1, den: 65535 }];

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct ScaleId(u8);

impl WireAs<ScaleId> for Scale {
    fn from_plain(id: ScaleId) -> Result<Self, Error> {
        Ok(SCALES[id.0 as usize])
    }
    fn into_plain(self) -> Result<ScaleId, Error> {
        let i = SCALES.iter().position(|s| *s == self).ok_or(Error::SubtypeOutOfRange)?;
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
```

When the handles stand for only small `W` values, the impl says so with `const PLAIN_MAX_SIZE: Option<MaxSize>`,
which defaults to `None` (`W::MAX_SIZE`). The field's `MAX_SIZE` and its series bound (`Series::max_bytes`) then
follow it, not the largest `W`. In `shrink_wrap/tests/wire_as_user.rs`, a handle to one of a few scales promises 7 B.
The impl's tests check the promise: a value past it doesn't fit a buffer sized by it (`Error::OutOfBounds`).

## Field and variant attributes

| Attribute               | On                       | What it does                                                                                                     |
|-------------------------|--------------------------|------------------------------------------------------------------------------------------------------------------|
| `#[default = expr]`     | struct fields            | added in a later version, read as `expr` from older data, also by a derived `serde::Deserialize` ([evolving types](derive.md#evolving-types)); on method and stream function arguments too, see [methods](../api/methods.md#arguments-that-evolve) |
| `#[flag]`               | a `bool` field           | moves the presence flag of the later `Option` / `Result` field of the same name here, to pack it with other small fields ([showcase](showcase_flags.md#moving-a-flag-next-to-other-small-fields)) |
| `#[slot = N]`           | fields of a `sparse` struct | places the field at slot `N` ([sparse](sparse.md))                       |
| `#[future_version]`     | the last enum variant    | holds discriminants from a newer version ([above](#no_future_version-future_version-name-enums-only))            |
| `#[cfg(..)]`            | enum variants            | compiles the variant out ([above](#cfg-on-enum-variants))                                                        |
| `#[display("..")]`      | variants, with `display` | the message instead of the doc line ([above](#display))                                                          |
| `#[series(opaque)]`     | named fields, with `series` | the field is an opaque run of its own bytes in a `Series` ([above](#series))                                  |
| `#[wire(W)]`            | struct and variant fields | the field keeps its Rust type, the bytes are `W`'s ([above](#wirew-field-attribute))                                |
| `#[attr_owned(..)]`, `#[attr_borrowed(..)]` | fields and variants | the attributes inside go on the owned or the borrowed type only ([below](#attributes-for-one-generated-type)) |

### Behind `cfg_attr`, and attributes the derive doesn't read

rustc hands the item to the macro before it expands the `cfg_attr`s on its fields and variants, and a macro can't
evaluate a `cfg`. So:

- The derive reads `#[cfg_attr(pred, default = expr)]` as if `pred` holds; the same goes for `flag`, `slot`,
  `since`, `display`, `common`, `future_version`, `series(..)` and `wire(W)`. It adds a `compile_error!` for builds
  where `pred` doesn't hold, so the bytes never change with a `cfg` the derive couldn't see. This is for a type crate
  that keeps `shrink_wrap` optional, with the derive under the same feature:
  `#[cfg_attr(feature = "shrink_wrap", derive_shrink_wrap(..))]` on the type and
  `#[cfg_attr(feature = "shrink_wrap", default = 1)]` on a field. These attributes go in a `cfg_attr` of their own;
  mixing them with other attributes is an error.
- Any other attribute on a field, a variant or a tuple variant's field stays as written in the generated code, where
  rustc expands it. Examples are `#[serde(rename = "r")]`,
  `#[cfg_attr(feature = "defmt", defmt(Debug2Format))]` and a `cfg_attr` of those. Like the item's own `derive`s, it
  goes only on the type with the item's own name: the [[borrowed]] `Type<'i>`, or `TypeOwned` when that is what is
  written. The [[owned]] mirror may not derive what the attribute belongs to. `serde` attributes and
  `#[attr_owned(..)]` / `#[attr_borrowed(..)]` go elsewhere, see [below](#attributes-for-one-generated-type).
- A name the derive doesn't know is a compile error from rustc ("cannot find attribute"), never silently nothing.

### Attributes for one generated type

`#[attr_owned(attr, ..)]` puts the attributes inside on the [[owned]] type only, and `#[attr_borrowed(attr, ..)]` on
the [[borrowed]] type only. They are the field form of `cfg_attr_owned(..)` and `cfg_attr_borrowed(..)`. They work on
struct fields, on variants and on their fields, named or not. An
[ambiguous](../basic/borrowed_and_owned.md#which-types-the-derive-makes) type with both sides is one type and takes
both. A condition goes inside, `#[attr_owned(cfg_attr(feature = "x", serde(..)))]`.

A `#[serde(..)]`, or a `#[cfg_attr(pred, serde(..))]` holding only `serde` attributes, needs no marking. It goes on
every generated type that derives `Serialize` or `Deserialize`, under the condition of any `cfg_attr` that names
them. The derive may come from `derive(..)`, `derive_owned(..)`, `derive_borrowed(..)` or the item's own outer
`#[derive(..)]`, which applies to the type with its name. When no generated type visibly derives them, the attribute
stays on the type with the item's name. So a type whose owned side alone has serde takes a unit's `with` attribute
as written:

```rust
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
```

Both types read and write the same [[ShrinkWrap|shrink_wrap]] bytes; the attributes change nothing on the wire
(`shrink_wrap/tests/one_side_attrs.rs`).

The macro handles two special field types itself. [`TailSize<N>`](tail_size.md) is filled in with the size of the
rest of the value, the same on the borrowed and the owned side. Only types without a size assumption can hold it.
`MaxLen<T, N>` is checked on serialize and deserialize (see
[bounded lists and strings](../advanced/bounded_values.md#bounded-lists-and-strings-maxlent-n)).
