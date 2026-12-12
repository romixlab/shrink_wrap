---
level: nomicon
---

# Wire format internals

How [[ShrinkWrap]] lays values out in bytes, and the reader and writer that do it. You don't need any of this to use
[`#[derive_shrink_wrap]`](derive.md); it explains _why_ the derive macro's directives ([[evolvable]] by default,
`final_structure` / `self_describing` / `sized`) exist and what each one trades. It is also the reference for a
hand-written `SerializeShrinkWrap` impl or a reader in another language (see [ShrinkWrap in C](../c.md)).

The [showcase](showcase.md) has worked byte-by-byte examples of most of what is described here.

## The FIFO of lengths

The core idea: lengths are kept at the _back_ of the buffer, written in reverse while values are written forward
from the front. This allows serialization in a single pass with no extra copying.

Consider two strings of arbitrary length in one buffer. To get both back, their lengths have to be stored too. Most
formats write a value's length right before the value:

```text
l1 abc l2 qwerty
```

That's fine for a string, whose length is known before its first byte is written. It falls apart for a nested
struct or a `Vec` of them. One way out is a full pass first, just to compute the serialized length exactly. The other
is a placeholder: write it, serialize the value and patch the placeholder. But how many bytes should
the placeholder take, if small lengths are to take little space?

A fixed-width length field has the same problem in another shape. One byte caps a value at 255 bytes; four bytes
waste space on the overwhelming majority of values, which are small.

[[ShrinkWrap]] never writes a length where the value starts:

1. When a value's size can't be known up front, the writer reserves a [[length slot]] at the back of the buffer.
2. The writer writes the value normally from the front.
3. The writer fills the slot in with the now-known size, as a variable-length `UNib32` (see the
   [showcase](showcase.md#numbers-by-the-nibble)).

Several slots stack up back to front, forming the [[FIFO of lengths]] that a reader consumes in the same order while walking the
buffer forward. The [showcase](showcase_flags.md#lengths-at-the-back) has a
worked byte-by-byte example.

While it waits to be encoded, a slot of `BufWriter` is a `u16`. It takes 2 bytes of the buffer and holds a list,
string or nested value of at most 65 535 bytes (`Error::LenTooLong` beyond). The `len32` cargo feature makes it a `u32`: 4 bytes of
the buffer per waiting length and no such limit, for firmware that sends larger values. The bytes on the wire are
the same either way, and `MAX_SIZE` counts the slot of the build. `BufWriterOwned` has no slots in its buffer.

## `BufWriter` and `BufReader`

The two core types are
[`BufWriter`](https://github.com/romixlab/shrink_wrap/blob/main/shrink_wrap/src/buf_writer.rs) and
[`BufReader`](https://github.com/romixlab/shrink_wrap/blob/main/shrink_wrap/src/buf_reader.rs). Both
work on plain byte slices that may start at any address. A bit and byte cursor keeps the bit, nibble and byte
alignment described below; the platform imposes none.

### `BufWriter`

```rust
--8<-- "shrink_wrap/tests/book/wire_format.rs:simple_wr"
```

You create a `BufWriter` from a mutable byte slice. The slice doesn't need zeroing first, since zeroing a large
scratch buffer isn't free on `no_std`. It keeps one index advancing from the front for the data, and one retreating from
the back for the [[FIFO of lengths]].

- `write_bool` consumes a single bit, here the top bit of the first byte.
- `write_u8` aligns to the next byte first, which is why the `true` sits alone in `0x80`.
- Bit-aligned writes (`write_bool`, the `write_un*` family behind `U1`..`U64` / `I2`..`I64`) pack back to back. A
  new byte starts only when something byte-aligned (`write_u8`, `write_u16`, a `&str`, ...) or an explicit
  `align_nibble` / `align_byte` comes along.
- `finish()` encodes the lengths still pending as reversed `UNib32`s at the back and returns the written bytes.

When nothing pushed a length (no string, list or nested `Unsized` value), `finish_no_lens()` returns the same bytes.
It doesn't link the code that encodes the FIFO, which matters on a CPU with a few kilobytes of flash (see
[code size](code_size.md)). `wr.finish_for::<T>()` picks one of the two at compile time by `T::PUSHES_LEN`, which
`#[derive_shrink_wrap]` computes from the fields; `to_ww_bytes` does that for you. A hand-written impl may set
`const PUSHES_LEN: bool = false;` when no path through its `ser_shrink_wrap` pushes a length. The default is `true`
for everything that is not `Sized`, which is always correct.

### `BufReader`

```rust
--8<-- "shrink_wrap/tests/book/wire_format.rs:simple_rd"
```

`BufReader` mirrors `BufWriter`: it walks the same slice forward with matching read [[methods]]. It can also
`split()` off a sub-reader, bounded to exactly the number of bytes that a [[length slot]] gives for a value.

`split()` is also what makes evolution work. A reader bounded to a value's byte range never reads past it, so:

- code that doesn't know a newer field skips whatever trailing bytes it doesn't understand;
- code reading data that lacks a field it knows runs out of bytes and falls back to that field's default.

A writer can use the second rule on purpose. A struct with [`elide_defaults`](derive_reference.md#elide_defaults)
leaves its trailing defaulted fields off while they hold their defaults. Its bytes are then those of the older
version without them.

See the [evolution rules](../evolution/rules.md) for which changes stay wire-compatible.

### Nesting depth

Some types contain themselves: a `Box<T>`, `RefBox<T>`, `Vec<T>` or `RefVec<T>` of a type with `T` in it. A tree
is one, and so are the [[introspection]] `Type` and `Value`. Reading such a type takes a recursion as deep as the
data. 38 KB of 10 000 nested lists would overflow the stack of whoever reads them. So `BufReader` counts how deep
it is, and a value nested deeper than it allows is `Error::NestingTooDeep`:

- `read::<T>()` / `read_owned::<T>()` of a value that is neither `Sized` nor `SelfDescribing` goes one level deeper,
  and back up when it is done. `split()` gives a reader one level deeper. Every field, list element and boxed value
  goes through one of these, so each way a type can contain itself takes a level per nesting.
- Values read later keep the depth they were read at. A `RefBox`, a `RefVec`, the slots of a `sparse` struct and the
  elements of an `EitherAnyVec` each get a reader as deep as the one they came from.
- `BufReader::new` allows `BufReader::DEFAULT_MAX_DEPTH` = **128** levels, `from_ww_bytes` and
  `from_ww_bytes_owned` too. `BufReader::new(buf).with_max_depth(n)` sets another limit, `depth_left()` tells what
  is left.

128 is far more than real data needs: the introspection data of every API in the WireWeaver tests reads within 20.
A level costs about 3.5 KiB of stack in a debug build, far less in release. So 128 levels of the introspection
`Type` take about 450 KiB, well within the 2 MiB of a spawned thread. Lower the limit on a small stack (an MCU) that
decodes a recursive type.

A hand-written `des_shrink_wrap` may call `T::des_shrink_wrap` of a nested value directly, without `read`. That
call takes no level, so read nested values with `read` there too.

### `BufWriterOwned`

`BufWriterOwned` writes the same bits into a growable `Vec<u8>` instead of a slice (`std` only). It has no limit
per value, unlike a `BufWriter` without the `len32` feature.

## Alignment

`bool`, `U1`..`U64` and `I2`..`I64` are bit-aligned, `Nibble`, `UNib32`, `INib32`, `char` and `EnumSet<E>`
nibble-aligned, everything else byte-aligned. Byte arrays, strings and `Unsized` values are all byte-aligned, to keep
the code and the computations small.

A list aligns as its elements do. An empty list (`Vec<u8>` / `RefVec<u8>` included) therefore writes only its length
in the FIFO and no alignment. A field after it that starts mid-byte shares the byte of the field before the list. A
string is one byte-aligned value, so an empty string still aligns.

The writer sets unused bits to zero, and a type can reclaim them when it evolves:

```rust
--8<-- "shrink_wrap/tests/book/wire_format.rs:version1"
```

A later version, while the older one is still in use, adds an `Option<U6>` in the free bits:

```rust
--8<-- "shrink_wrap/tests/book/wire_format.rs:version1_1"
```

Older code reads the new data and skips the bits, newer code reads old data and gets `None` (the zero bits). The
size didn't even change.

## Traits and `ElementSize`

Every serializable type implements
[`SerializeShrinkWrap` and `DeserializeShrinkWrap`](https://github.com/romixlab/shrink_wrap/blob/main/shrink_wrap/src/traits.rs).
Both work on [[borrowed]] data, no allocator required. Types that also support `std` implement the `..Owned`
counterparts, `SerializeShrinkWrapOwned` / `DeserializeShrinkWrapOwned`, which write into a `BufWriterOwned`.
`#[derive_shrink_wrap(..)]` generates one pair per representation you ask for (see
[borrowed, owned, or both?](../basic/borrowed_and_owned.md#which-types-the-derive-makes)).

Each trait carries `ELEMENT_SIZE: ElementSize`, the one piece of information the [[FIFO of lengths]] is built on. It
tells a _parent_ type, at compile time, whether a field needs a [[length slot]] at all:

| `ElementSize`           | Meaning                                                                                                                                      |
|-------------------------|----------------------------------------------------------------------------------------------------------------------------------------------|
| `Unsized`               | Size isn't known up front; a parent reserves a slot for it. The default for structs and enums: fully evolvable.                             |
| `UnsizedFinalStructure` | Also size-unknown, but flattened onto the parent instead of getting its own slot. `Vec<T>`, `String`, `&str`, arrays and tuples are this.  |
| `SelfDescribing`        | No size is stored; the reader tells where the value ends from the encoding itself (`UNib32`'s continuation bits, `Option`'s flag, ...).     |
| `Sized { size_bits }`   | Size is fixed and known at compile time; nothing is stored for it.                                                                           |

How a struct's or enum's own `ELEMENT_SIZE` is computed from its fields:

- `ElementSize::add` combines fields. It is deliberately "sticky" upward: `Sized` + `SelfDescribing` =
  `SelfDescribing`, anything + `Unsized` = `Unsized`, and `UnsizedFinalStructure` wins over everything. A type can
  never promise a stronger guarantee than its fields give; a compile-time assertion checks it.
- `ElementSize::one_of` combines the variants of an enum, of which only one is on the wire. Variants of the same
  `Sized` size keep it, `Sized` variants of different sizes give `SelfDescribing` (the [[discriminant]] tells the
  length), anything else follows `add`.
- The discriminant is added on top: `Sized` for every `ww_repr` but `unib32`.
- `size_bits` counts the bits of the value itself, without alignment padding: `struct { a: bool, b: u8 }` is 9 bits
  and takes 2 bytes.

[Size assumptions](size_assumptions.md) covers how to pick one of these for your own types.

## `write` / `read` vs `ser_shrink_wrap` / `des_shrink_wrap`

There are two ways to put a value into a `BufWriter`. They are **not** interchangeable: each has a read-side
counterpart, and mixing them up gives a reader misaligned with what was written.

- **`value.ser_shrink_wrap(&mut wr)`** writes exactly the value's own bytes, with no [[length slot]]. The caller
  already knows (or doesn't need) its extent. Read back with **`T::des_shrink_wrap(&mut rd)`**.
- **`wr.write(&value)`** first reserves a slot if `T::ELEMENT_SIZE` is `Unsized`. It then calls `ser_shrink_wrap`
  and fills the slot in. Read back with **`rd.read::<T>()`**. For `Unsized` types it reads the length and `split()`s
  a bounded sub-reader first.

`write` / `read` makes a value's size known to whatever is _around_ it. Use it for a value that is a field of
another one; generated code does exactly that for every field. `ser_shrink_wrap` / `des_shrink_wrap` is right when
nothing needs to skip over the value from outside. The most common case is the _top-level_ value of a message, whose
extent is the buffer's own length:

```rust title="sketch: a hand-written to_ww_bytes"
fn to_ww_bytes<'i>(&self, buf: &'i mut [u8]) -> Result<&'i [u8], Error> {
    let mut wr = BufWriter::new(buf);
    self.ser_shrink_wrap(&mut wr)?; // not `wr.write(self)`: no point sizing the whole message
    wr.finish_and_take()
}
```

## `to_ww_bytes` / `from_ww_bytes`

The traits have default [[methods]] that wrap that boilerplate for the top-level value:

```rust title="sketch: calling to_ww_bytes / from_ww_bytes"
let mut buf = [0u8; 64];
let bytes: &[u8] = my_value.to_ww_bytes(&mut buf)?;      // SerializeShrinkWrap::to_ww_bytes
let value = MyType::from_ww_bytes(bytes)?;               // DeserializeShrinkWrap::from_ww_bytes

// std: no scratch buffer to manage, and no u16::MAX limit per value
let bytes: Vec<u8> = my_value.to_ww_bytes_owned()?;      // SerializeShrinkWrapOwned::to_ww_bytes_owned
let value = MyType::from_ww_bytes_owned(&bytes)?;        // DeserializeShrinkWrapOwned::from_ww_bytes_owned
```

Every example in this book calls these. `BufWriter` / `BufReader` and `write` / `read` matter only for a
hand-written type or a streaming API on top of [[ShrinkWrap]], such as the
[builder pattern](showcase_borrow.md#choosing-the-variant-after-the-payload). They also serve anything else that
needs more control than one call.

## Where the lengths actually go

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/wire_format/fifo_lengths.svg"
<figcaption>Two strings in one buffer. Their bytes are written from the front; their lengths are written, in reverse,
from the back; a reader meets the values first and the FIFO of lengths last.</figcaption>
</figure>

The exact codes of `TailSize<N>`, `UN`/`IN`, the delta and XOR codes, `OptionAnyVec` and `Series<T>` are in
[Encodings of the special types](wire_format_encodings.md).
