---
level: advanced
---

# Head and tail: lists for tiny readers

A type with a list, a string or an optional value in the middle has no fixed layout. For such types, `head_tail` is
a [[wire format]] of its own, made for the smallest reader on a microcontroller.

A value has two parts:

- The **[[head]]** has a length that is known at compile time. It holds every fixed-width field at a constant offset.
  For each variable field it holds what is fixed about it. That is the count of a list or a string, or the presence
  bit of an `Option` or a `Result`.
- The **tail** follows the head and holds the variable parts in the order of the fields. Those are list items,
  string bytes, optional values and the tails of nested types.

An enum is its tag, then the head and tail of its variant. The tag is `ww_repr = u8`, `u16` or `u32`. There are no
lengths at the back and no `BufReader`.

## A message with a list and a string

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:head_tail"
```

You write a value with `to_head_tail` and read it with `from_head_tail`:

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:head_tail_round_trip"
```

A list is a `shrink_wrap::head_tail::List`. To write one, call `List::new` with a slice. A list that was read keeps
its bytes and reads an item when its iterator reaches it. The items are numbers or fixed-layout types of one length.

These are the bytes:

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:head_tail_bytes"
```

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/head_tail/transmit.svg"
<figcaption>The head ends after the defer bit; the tail holds the variable parts.</figcaption>
</figure>

An optional value or a `Result` holds numbers, arrays of them, or `head_tail` and fixed-layout types. Every
fixed-layout type also implements `HeadTail`, so the types of one protocol mix freely.

## What it can't do

A `head_tail` type has one format and no other. It doesn't implement `SerializeShrinkWrap` or an [[owned]] version, so it
can't be a field of an ordinary type, or an argument of a WireWeaver API.

## Reading without building the value

Firmware that only needs a few fields can read them in place. `view` checks the lengths and walks the tail once, then
gives a view whose [[methods]] read each field at its offset when you call them:

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:view"
```

The view of an enum is an enum of the views of its variants. For writing, each enum variant also gets a writer
function, such as `Reply::write_run`, that writes the same bytes as `to_head_tail` without building the value first.
Both are generated from the same code as `from_head_tail` and `to_head_tail`.

View types are always `pub`.

## Variants that only some builds have

An enum variant can carry a `#[cfg]`. A variant that is compiled out keeps its tag, and a build without it reads that
tag as an unknown one. One protocol enum can then serve [[firmware images]] that each handle a part of it.

## C readers and code size

`write_c_ht` prints a C reader of a type: the constants of the [[head]], and a checked view that walks the tail.
`shrink_wrap::head_tail::write_c_header` writes a whole header file, see
[generated readers in C](../advanced/c_readers.md).

On a Cortex-M0, the codec of one protocol's [[request]] and reply enums takes 4,590 bytes through values. Through views
and writers it takes 3,894 bytes. A hand-written codec takes 4,408, and the derived `shrink_wrap` one 6,652.
[The code size page](code_size_bytes.md#head-and-tail) has the measurements.

The next page, [Sparse structs](sparse.md), turns to the third layout: a struct that writes only its present fields.
