---
level: advanced
---

# Showcase: flags and lengths

This page shows how presence flags, [[discriminants]] and lengths take few bits. Read [bits and numbers](showcase.md)
first.

## A flag instead of a tag

`Option<T>` and `Result<T, E>` are self-describing. They write one `bool` and then the payload. For a `Result`, `true`
means `Ok` and `false` means `Err`. The flag is the delimiter, so no size is stored for the `Option` itself.

Stacking several optional values in a struct therefore costs almost nothing. Each is one more bit plus its payload,
and all of them are packed together:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:stacked"
```

## The width of a discriminant

`ww_repr = <width>` sets how many bits an enum's [[discriminant]] takes, see
[the derive reference](derive_reference.md#ww_repr-repr-enums-only). Pick the width for the number of variants that
you will ever need. An enum with three or four variants needs `u2`:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:speed"
```

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:speed_bytes"
```

A `sized` enum always takes its declared width. Suppose the enum is really a common default plus a bit of extra
information. Then `Option<bool>` is smaller on average, because its width isn't fixed:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:option_bool"
```

The worst case is the same 2 bits, but the common case, `None`, takes 1 bit instead of 2.

## A default that costs one bit

A time zone is usually UTC. An enum with a one-bit [[discriminant]] gives UTC one bit and any other zone one bit plus the
bits of its offset:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:timezone"
```

The enum is shaped like `Option<Offset>`. A named variant is better for a type that may get more states later.

## Moving a flag next to other small fields

By default, the flag of an `Option` or `Result` field is written right in front of it. The `#[flag]` attribute moves
the flag somewhere else, most usefully next to other small fields, so that they all land in the same byte:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:flag"
```

Flags are kept in last-in, first-out order. The `#[flag]` fields are pushed in the order of declaration, and the
`Option` fields pop them. The flag of `build`, pushed first, has to be used after the flag of `pre`. The macro rejects
any other order at compile time.

The three numbers and the two flags fit in 14 bits. A release with no pre-release and no build text takes two bytes,
and a full one packs its strings back to back:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:flag_bytes"
```

## A set of enum variants

An `EnumSet<E>` from the `enumset` crate is a set of the variants of a unit-only enum `E`. The `enumset` feature of
shrink_wrap turns it on. On the wire, the set is the `UNib32` of its bit mask, where bit `n` is the variant with
discriminant `n`. An empty set takes one nibble, and every 3 bits up to the highest variant in the set take one more:

```rust
--8<-- "shrink_wrap/tests/enum_set.rs:bytes"
```

The mask is no longer than a count of variants followed by one bit per variant, for enums of up to 24 variants. For
example, all 8 bits of an 8-variant set take 3 nibbles as a mask, while a count and 8 bits take 2 nibbles and a byte.
The mask holds 32 bits, so every discriminant of `E` is at most 31. An enum with a larger one fails to compile.

A newer version of `E` may add variants at the end. An older reader drops the bits it doesn't know and reads the rest,
which is not an error. To see those bits, read the field as `EnumSetWithUnknown<E>` instead. It has the same bytes,
keeps the unknown bits, and writes them back when the value is forwarded. An enum's `#[future_version]` variant keeps
a discriminant the reader doesn't know in the same way:

```rust
--8<-- "shrink_wrap/tests/enum_set.rs:newer"
```

Reordering or removing variants changes what a bit means, so both changes break readers of the old version.

## Lengths at the back

A value of unfixed size doesn't write its length where it starts. The length goes to the back of the buffer as a
reversed `UNib32`, so the writer never needs a size before it has finished writing. Several lengths stack up in
reverse order, like a queue that you read from the back:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:fifo"
```

The last byte, `23`, holds two reversed nibbles: the length of `"de"`, written second, and then the length of `"abc"`.
A reader walks the same queue from the back, so it knows where each string ends. See also
[the wire format](wire_format.md#the-fifo-of-lengths).

The next page, [borrowing, recursion and patching](showcase_borrow.md), ends the showcase.
