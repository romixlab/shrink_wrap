---
level: advanced
---

# Showcase: bits and numbers

The showcase pages are a tour of tricks that make messages small. Each example is real code, and the bytes shown are
asserted by a test. Read [size assumptions](size_assumptions.md) first, because the pages use the terms `sized`,
`self_describing` and [[evolvable]].

This page covers packing below a byte and numbers of variable length. [Flags and lengths](showcase_flags.md) and
[borrowing and patching](showcase_borrow.md) follow.

## Sub-byte packing

A `bool` takes one bit and a `Nibble` four. The types `U1` to `U64` and `I2` to `I64` take exactly as many bits as
their name says. Fields of these types follow each other bit after bit, with no [[padding]] in between:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:bits"
```

A tuple of eight `bool` values takes one byte, with no framing:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:eight_bools"
```

A `sized` struct or enum is laid out the same way. A `bool` or a small enum next to another sized field is free,
because they share its byte.

## A 7-bit or a 10-bit address

The bit types also work as struct fields, as enum payloads, and in the arguments, returns and [[properties]] of an API.
Next to a one-bit [[discriminant]], they share its byte:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:i2c"
```

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:i2c_bytes"
```

With `Seven(u8)` instead, the whole `u8` starts a new byte, and the same address takes the two bytes `00 50`. The
variants have 7 and 10 bits, so the enum is `self_describing`. A `sized` enum needs variants of one size.

Variants of one size can be `sized`, and they then nest without any size information. This frame of 32 bits is an
example:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:frame"
```

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:frame_bytes"
```

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/showcase/frame.svg"
<figcaption>The 32 bits of the frame, field by field.</figcaption>
</figure>

`U7::new(x)` returns `None` when `x` doesn't fit. `U7::try_from(x)` returns `Error::SubtypeOutOfRange`, and
`addr.value()` gives the number back. The [[dynamic client]] reads and writes these types as the smallest standard
integer, such as a `u8` for `U7`, and rejects values that don't fit.

## Numbers by the nibble

`UNib32` writes a `u32` as one or more nibbles. Each nibble has one continuation bit and three value bits:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:unib"
```

Small numbers cost a single nibble. Lengths, indices and [[discriminants]] are mostly small. A reader finds the end of
the number from its continuation bits alone, so the number needs no length. The
[queue of lengths](showcase_flags.md#lengths-at-the-back) at the back of a message uses the same code.

`INib32` is the signed twin. It maps the number to an unsigned one in the order 0, -1, 1, -2, 2, and so on.
So small negative numbers cost as little as small positive ones:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:inib"
```

A `char` is the `UNib32` of its Unicode scalar value. An ASCII letter takes 3 nibbles, a Greek letter 4, and an
emoji 6; no character takes more than 7. Reading a surrogate (`0xD800..=0xDFFF`) or a value above `0x10FFFF` fails
with `Error::InvalidChar`, and the reader never replaces such a value with another character:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:char"
```

## Numbers by the byte

For numbers that are usually large, `UVlq32` is the byte-based alternative. It is a big-endian variable-length
quantity: each byte has one continuation bit and seven value bits, and the most significant group comes first. It
takes one to five bytes:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:uvlq"
```

`UVlq64` is the same code for a `u64`, with one to ten bytes. Use it for byte counters and times in milliseconds:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:uvlq64"
```

`IVlq32` and `IVlq64` are the signed twins, for signed values that a byte-oriented reader must parse, or that outgrow
`INib32`:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:ivlq"
```

## A number that is known late

`UVlq32Backfill` is a `UVlq32` that is always written as five bytes, padded with empty `0x80` groups in front. That
reserves room for a value that you know only after the message is serialized, such as a [[sequence number]] assigned just
before sending.

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:backfill"
```

`backfill` writes the number right-justified into those five bytes. It returns the slice that starts at the shortest
encoding, so the number costs no more than a plain `UVlq32`:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:backfill_bytes"
```

The derive rejects `UVlq32Backfill` anywhere but the first field of a struct. It can't be after another field, nested
in an `Option`, a list, a tuple or an array, or in an enum, whose [[discriminant]] comes first. The macro sees one type at
a time, so it can't check that the struct itself is serialized first.

The next page, [flags and lengths](showcase_flags.md), shows how presence flags, discriminants and lengths take few bits.
