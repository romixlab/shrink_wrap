---
level: advanced
---

# Size assumptions: `final_structure`, `self_describing`, `sized`

A derived type is [[evolvable]] by default: a later version can add fields to it, and older readers still read it.
The price is that its size isn't known up front. When such a type is a field of another type, the parent stores a
length for it. That length is usually a nibble at the back of the message, as
[Types that change](../basic/types_that_change.md) shows.

Three directives give up some of that flexibility for a smaller message. This page shows what each one promises, what
it saves on the wire, and how the compiler holds you to it.

## The three options

The directives exclude each other. Each is part of the type's contract on the wire, so **a released choice can't be
undone.**

| Directive         | Size class (`ElementSize`) | What it promises                                               | What you give up or get                                            |
|-------------------|----------------------------|----------------------------------------------------------------|--------------------------------------------------------------------|
| none              | `Unsized`                  | Nothing: the parent stores the size.                           | Fully evolvable.                                                   |
| `final_structure` | `UnsizedFinalStructure`    | The fields never change. The value is flattened into its parent. | No length for the type itself; its lists still store theirs.     |
| `self_describing` | `SelfDescribing`           | A reader finds the end of the value from its own bytes.        | No length. Only for encodings that end by themselves.              |
| `sized`           | `Sized { size_bits }`      | The value has a fixed number of bits, computed from its fields. | No length, the smallest form, and no evolution at all.            |

- Use `final_structure` only for the first version of a type, and keep it for good.
- Use `self_describing` for an enum whose variants differ in length, or a struct made of variable-length numbers.
- Use `sized` for small values that never change, such as a color or a set of flags.

A struct of one field can instead take the size class of that field with
[`transparent`](derive_reference.md#transparent). A `Count(u64)` is then `Sized { size_bits: 64 }`, and a wrapped
`&str` is `UnsizedFinalStructure`, each with the bytes of the plain field. `transparent` excludes the three
directives.

!!! tip "Unused bits can still be used"
    A `final_structure` or `sized` type can grow into the gaps it already has, which are zero. After a `bool` that is
    followed by a `u8`, 7 bits are unused and readers skip them. A later version can put a `bool` or the flag of an
    `Option` there, and old data reads as `false` or `None`.

## What it saves on the wire

Take a two-bit enum, once [[evolvable]] and once `sized`, each followed by a flag in a struct:

```rust
--8<-- "shrink_wrap/tests/book/size_assumptions.rs:types"
```

`ww_repr = u2` alone doesn't make an enum compact: without a size directive it stays evolvable, exactly like a struct.
These are the bytes:

```rust
--8<-- "shrink_wrap/tests/book/size_assumptions.rs:bytes"
```

The `sized` enum and the flag share one byte. The evolvable one takes two bytes, because it is padded to a byte of
its own and its length has to be stored:

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/size_assumptions/fields.svg"
<figcaption>The bytes of the two payloads, bit by bit.</figcaption>
</figure>
 Why the lengths sit at the back of a message is explained in
[the FIFO of lengths](wire_format.md#the-fifo-of-lengths).

## How enums are sized

Only one variant of an enum is on the wire, so its size is the [[discriminant]] plus the fields of one variant. The
type of the discriminant is the [`ww_repr`](derive_reference.md#ww_repr-repr-enums-only) argument.

- A `sized` enum needs every variant to take the same number of bits, where a variant without fields takes none. It
  also needs a discriminant of a fixed size, which excludes `unib32`. Its size class is then the bits of the
  discriminant plus those of a variant.
- An enum whose variants differ in size is `self_describing`: the discriminant tells a reader how long the value is.

Asking for `sized` there is a compile error that names the variants and their sizes:

```text
sized enum Reading: variants differ in size (Short: 8 bits, Long: 32 bits); use self_describing instead of
sized, or pad the variants to one size
```

`sized` and `self_describing` give the same bytes, for the type and for whatever contains it. Switching between the
two therefore doesn't change the [[wire format]].

## How the compiler checks it

The derive adds a compile-time assertion that the type's real size class is the one you asked for. When a field makes
the type [[evolvable]] after all, the build fails instead of producing a layout that you didn't ask for.

Your own types count wherever they appear in a field: `Point`, `[Point; 3]`, `(Point, u8)`, `Option<Point>` or
`Range<Point>`. The macro can't see their size, so it writes a constant expression over their `ELEMENT_SIZE`, which
the compiler evaluates. An array length can be any constant expression.

`size_bits` is the sum of the bits of the fields themselves. It doesn't count [[padding]], because padding depends on
where the value starts in the buffer. `struct { a: bool, b: u8 }` is `Sized { size_bits: 9 }` and takes 2 bytes on
its own. [Traits and `ElementSize`](wire_format.md#traits-and-elementsize) explains how sizes combine.

The next pages turn from the shape of a type to its use in an API. [Generic types and aliases](../advanced/generic_types.md) comes first.
