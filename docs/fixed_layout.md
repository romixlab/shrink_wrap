---
level: advanced
---

# Fixed layout: fields at constant offsets

`shrink_wrap` writes a value field after field. When no field's size depends on its value, every field starts at the
same place in every value. A header, a record in flash and a descriptor that is signed as bytes are examples. Reading
a field is then a load at a constant offset, and the derive generates that next to the usual reading and writing.

The bytes are the same as without it. Types that qualify get the fast path without asking, and the `fixed_layout`
directive turns it into a requirement.

## A header

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:fixed"
```

The derive adds constants for the offsets and the lengths. A field of bits has a bit offset and a width, counted from
the most significant bit of the first byte. A field of whole bytes has a byte offset:

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:offsets"
```

It also adds `from_fixed` and `to_fixed`, which load and store at those offsets without a `BufReader` or a
`BufWriter`. A buffer that is too short is an error, never a panic. Both ways give the same value:

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:both_ways"
```

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/fixed_layout/header.svg"
<figcaption>The seven bytes of a header with the extra field present.</figcaption>
</figure>

`ENCODED_LEN` is the longest encoding, the size of the buffer to have ready. `MIN_LEN` is the shortest, and
`fixed_len()` is the length of one value. The three differ only when the last field has a variable length.

On a Cortex-M0, decoding a header of eight integers this way takes 276 bytes of code. Through `BufReader` it takes
484 bytes.
[The code size page](code_size_bytes.md#fixed-layout-fast-path) has the measurements.

## A reader in C

The `FixedLayout` trait has `write_c`, which prints a C reader of the type. It consists of a constant per offset, a
checked view made from a buffer and its length, and one function per field. These are the constants for the header:

```c
--8<-- "docs/generated/fixed_layout/header_constants.h"
```

`shrink_wrap::fixed_layout::write_c_header` writes a whole header file, see
[generated readers in C](../advanced/c_readers.md).

## What has a fixed offset

| Field                                              | Rule                                                                          |
|----------------------------------------------------|-------------------------------------------------------------------------------|
| integers, floats, arrays of them                   | start on a byte, little-endian                                                |
| `bool`, `U1` to `U32`, `I2` to `I32`, `Nibble`     | packed from the most significant bit; a `Nibble` starts on a 4-bit boundary   |
| another `fixed_layout` type                        | starts on a byte, and can't share a byte with bit fields of the parent        |
| `Option`, `Result`, enum of variants of unequal size | only as the last field; the payload starts on a byte                        |

A byte field after bit fields starts on a new byte. In a tuple struct, the constants are named after the index of the
field, such as `_2_OFFSET`. An enum gets `TAG_LEN`, and per variant its tag, length and field offsets.

These have no [[fixed]] offset:

- lists and strings, `MaxLen`, variable-length numbers and `RefBox`;
- `TailSize`, tuples, ranges and 128-bit numbers;
- bit fields wider than 32 bits and `#[default]` fields.

The type also has to be `sized`, `final_structure` or `self_describing`, because an [[evolvable]] struct may grow. An enum
has to be `sized` or `self_describing` with a tag of whole bytes (`ww_repr = u8`, `u16` or `u32`).

An `Option`, a `Result` and an enum of unequal variants each have a length that depends on what they hold. That is
fine as a whole type or as the last field, and `fixed_len()` gives the length. Before another field it isn't, because
that field would move.

## Requiring a fixed layout

With the `fixed_layout` directive:

- A field that breaks the rules is a compile error that says why and what to use instead. For a variable-length
  number it suggests `u32`, `u64` or `U1` to `U32`.
- A field can be another fixed-layout type. Without the directive, the macro can't look inside a type that it doesn't
  see.
- On a struct, it also picks the size directive if you give none: `sized`, or `self_describing` when the last field is
  an `Option` or a `Result`. A struct whose last field is an enum of unequal variants has to say `self_describing`.

If a type has lists or strings before its end, use [head and tail](head_tail.md) instead.
