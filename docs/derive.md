---
level: advanced
---

# Derive in depth

The Basic chapters teach `#[derive_shrink_wrap]` on a sensor packet. They cover
[the types it generates](../basic/borrowed_and_owned.md), [enums and their numbers](../basic/structs_and_enums.md)
and [new fields](../basic/types_that_change.md). This page covers what those chapters leave out:

- how every [[borrowed]] type maps to its [[owned]] twin;
- how a field with a default is read, and what serde makes of it;
- tuple and unit structs;
- the variant that stands for a newer version of an enum;
- generic types;
- the directives you meet most. The [derive reference](derive_reference.md) lists all of them.

## Type mapping

The derive makes the [[owned]] type by mapping the type of each field of the [[borrowed]] one. This is the whole mapping:

| Borrowed type              | Owned equivalent    |
|----------------------------|---------------------|
| `RefVec<'i, T>`            | `Vec<T>`            |
| `&'i str`                  | `String`            |
| `RefBox<'i, T>`            | `Box<T>`            |
| `MaxLen<RefVec<'i, T>, N>` | `MaxLen<Vec<T>, N>` |
| `MaxLen<&'i str, N>`       | `MaxLen<String, N>` |
| `Series<'i, T>`            | `SeriesOwned<T>`    |
| `UserType<'i>`             | `UserTypeOwned`     |
| `UserType<'i, T>`          | `UserTypeOwned<T>`  |

Generic arguments of your own type stay as written: `Twice<u8>` is `Twice<u8>` on both sides. Only a leading
lifetime changes: the borrowed type uses its own, and the owned type drops it. Everything else, such as numbers,
arrays, `Option` and `TailSize`, is the same on both sides.

## Evolving types

A field with `#[default = ..]` is a field that a later version added, as
[Types that change](../basic/types_that_change.md) shows. It works while the type stays [[evolvable]], which is the
default; [size assumptions](size_assumptions.md) are the alternatives.

Such a field reads as its default only when its read runs out of data, because the older writer ended the message
earlier. A field that starts with data left is read as usual. A truncated or malformed value is therefore an error,
and the default never replaces it. The default can be any expression of the field's type, such as `#[default = 7]`,
`#[default = Vec::new()]` or `#[default = Default::default()]`.

!!! note "Unused bits read as 0"
    The last byte of older data can have unused bits, such as the rest of a byte after a `bool`. The nibble next to a
    length at the back of the buffer can be unused too. A new field of a few bits there reads them as 0, and newer
    data packs it the same way. This applies to a `bool`, a nibble and the flag of an `Option` or `Result`.

    Give such a field its zero value as the default: `false` or `None`. An `Option` with `#[default = Some(..)]`
    reads as `None` or as the default, depending on where the old data ends.

A type that also derives `serde::Deserialize`, with `derive(..)` or `cfg_attr(cond, derive(..))`, gets
`#[serde(default = ..)]` on each such field. A JSON file saved before the field existed then reads it as its default.
Without the attribute, serde would fail with "missing field".

The [evolution rules](../evolution/rules.md) list every change that stays compatible, and the
[evolution checker](../evolution/checker_tool.md) verifies it across versions.

## Tuple and unit structs

A tuple struct and a unit struct take the same directives as a struct with named fields. They are written the same
way, field after field:

```rust
--8<-- "shrink_wrap/tests/book/derive.rs:tuple_structs"
```

These are their bytes:

```rust
--8<-- "shrink_wrap/tests/book/derive.rs:tuple_bytes"
```

A unit struct has no data, but inside a parent it records its length like any [[evolvable]] struct. That length is a
nibble, which usually shares a byte with a neighbor:

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/derive/unit_struct.svg"
<figcaption>A unit struct costs the nibble of its length.</figcaption>
</figure>

The length makes a unit struct useful as a return type in an API:
`fn arm() -> Armed` can later become `Armed { at: .. }`, and older code still reads it. The derive refuses a unit
struct with `sized`, `final_structure`, `self_describing` or `fixed_layout`, because it would be zero bits that can
never change. Leave the directive out, or give the struct reserved bits to grow into, such as a `U4` field.

Everything a struct with named fields can do works the same way: size assumptions, `fixed_layout`, `head_tail`,
`sparse`, `validate`, `display` (with `{0}` and `{1}`), and new fields with `#[default = ..]`, which go at the end.

- Where a field needs a name, such as a layout constant (`Rgb::_2_OFFSET`), a C name or an error message, the names
  are `_0`, `_1`, and so on.
- [`#[flag]`](showcase_flags.md#moving-a-flag-next-to-other-small-fields) needs named fields, because it pairs a flag with its
  field by name.
- Dynamic [[clients]] show the fields without names. Python shows a tuple struct as a tuple, a struct of one field as
  its value, and a unit struct as `None`.

## Enum variants from a newer version

A reader that gets a [[discriminant]] it doesn't know would fail with `Error::EnumFutureVersionOrMalformedData`. To
prevent that, every [[evolvable]] enum gets one more variant that you don't write: the derive adds `Unknown(u32)`, as if
it were written last. Take an error enum and a newer version of it:

```rust
--8<-- "shrink_wrap/tests/book/derive.rs:unknown"
```

A host that only knows `IoError` still reads what a newer device sends, and can pass the value on:

```rust
--8<-- "shrink_wrap/tests/book/derive.rs:unknown_read"
```

How such an error fits with the other errors of an API is described in [Errors](../api/errors.md). The variant
follows these rules:

- It takes no number of its own on the wire. The newer version adds `NoIoLevel` as number 2, and an older reader
  gets `Unknown(2)`.
- The bytes and sizes of the enum are the same as without it, so any version can add it.
- A new variant can carry data only in an evolvable enum. Its stored length lets older readers skip the fields.
- Writing `Unknown(d)` writes the discriminant `d` without fields.
- `discriminant()` returns the discriminant of the wire, also for `Unknown(d)`.

An enum that is complete by nature, such as the parity of a serial port, can leave the variant out. Any enum can
also rename it. See [`no_future_version`](derive_reference.md#no_future_version-future_version-name-enums-only).

## Generic types

Structs and enums take type parameters, const parameters and where clauses like any Rust type:

```rust
--8<-- "shrink_wrap/tests/book/derive.rs:generics"
```

The sizes of the parameters are part of the size of the type. A `Buf<3>` is `sized` at 32 bits:

```rust
--8<-- "shrink_wrap/tests/book/derive.rs:generics_bytes"
```

The derive adds the serialization traits as bounds on each implementation, and keeps your own bounds and where clause
as written. The [reference](derive_reference.md#generics) has the details. An API uses such a type with its arguments
filled in, see [generic types in an API](../advanced/generic_types.md#generic-types-in-an-api).

## Directives at a glance

`#[derive_shrink_wrap(..)]` takes a list of directives separated by commas. These are the ones you meet most:

| Directive                               | What it does                                                                | Details                                                                                   |
|-----------------------------------------|-----------------------------------------------------------------------------|-------------------------------------------------------------------------------------------|
| `borrowed`, `owned`, `owned(feature = "std")` | which types to generate                                               | [Borrowed and owned](../basic/borrowed_and_owned.md#which-types-the-derive-makes)        |
| `derive(..)`                            | regular derives on the generated types                                      | [reference](derive_reference.md#derive-derive_owned-derive_borrowed)                      |
| `ww_repr = ..`                          | an enum's discriminant type                                                 | [reference](derive_reference.md#ww_repr-repr-enums-only)                                  |
| `sized`, `final_structure`, `self_describing` | smaller, but can't be evolved                                         | [size assumptions](size_assumptions.md)                                                   |
| `display`                               | `Display` and `Error` from doc comments, for error types                    | [reference](derive_reference.md#display)                                                  |
| `validate = path`                       | reject out-of-range values on read                                          | [reference](derive_reference.md#validate-path)                                            |
| `fixed_layout`, `head_tail`, `sparse`   | other encodings: constant offsets, a C-friendly head and tail, sparse fields | [layouts](layouts.md)                                                                    |

The [derive reference](derive_reference.md) has all of them, among them `cfg_attr(..)`, `#[cfg]` on variants,
`discriminants`, `crate_path` and the field attributes.

## Where to go next

- [Size assumptions](size_assumptions.md): smaller types that can't change any more.
- [Types in an API](../advanced/generic_types.md): bounded lists, recursive and generic types in an API.
