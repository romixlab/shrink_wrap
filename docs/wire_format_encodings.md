---
level: nomicon
---

# Encodings of the special types

This page shows how the [special types](special_types.md) look on the wire. These codes are part of the
[[wire format]] and stay as they are. [Wire format internals](wire_format.md) covers the [[FIFO of lengths]], `BufWriter` / `BufReader` and
`ElementSize`, which these build on.

## `TailSize<N>`

A `TailSize<N>` is a `UVlq32` right-justified in `N` bytes (1 to 5, 5 by default). Empty `0x80` groups pad it in
front, so any `UVlq32` reader decodes it. `N` sets the capacity: 127 bytes for `N = 1`, 16 KB for 2, 2 MB for 3,
256 MB for 4, 4 GB for 5. Beyond it, serialization fails with `Error::LenTooLong`.

The value is the number of bytes from the end of the field to the end of the enclosing value. That count includes
the value's own reverse lengths. The derive macro generates, around the fields after the slot, what you would write by
hand with `BufWriter::reserve_tail_size()` and `backfill_tail_size()`:

1. reserve the slot and write the rest of the fields;
2. encode the reverse lengths those fields pushed, so they land inside the value's range, where they would have
   gone anyway;
3. align to a byte and fill the slot in.

On read: read the slot, `split()` the reader to that many bytes, read the rest from the split. The
[showcase](tail_size.md) has the bytes.

## `UN` and `IN`

Numbers whose bit count is data. Outside a [Series](#seriest), bit-aligned:

```text
variant:    3 bits     0: UN8, 1: UN16, 2: UN32, 3: UN64; 4 to 7 are not used
bit_count:  3, 4, 5 or 6 bits by variant: the value's bits, 0 to 7, 15, 31 or 63
value:      bit_count bits, most significant first; IN in two's complement
```

`UN::UN8 { bit_count: 3, value: 5 }` is `0E 80`: `000`, `011`, `101`. A value that needs more bits than its
`bit_count` fails to serialize with `Error::SubtypeOutOfRange`; a variant above 3 reads as
`Error::EnumFutureVersionOrMalformedData`.

## The delta and XOR codes

[Series](#seriest) columns use two bit-level codes. Both go through the bit cursor, most significant bit first,
with no alignment in between.

- **The delta code** (SW-31) is the prefix coder of a numeric column. It writes a **residual** `z`, the zigzag of a
  difference. The difference wraps at the width `W` of the column, so a `u8` of 0 after 255 is `+1`. The code is:

    | Prefix   | Then    | For            |
    |----------|---------|----------------|
    | `0`      | nothing | `z = 0`        |
    | `10`     | 7 bits  | `z < 128`      |
    | `110`    | 9 bits  | `z < 512`      |
    | `1110`   | 12 bits | `z < 4096`     |
    | `11110`  | 20 bits | `z < 2^20`     |
    | `111110` | 32 bits | `z < 2^32`     |

    The code leaves out buckets at or above `W`. Its last bucket is `W` bits after a `1` for every bucket and no
    `0`. That is `11` + 8 bits for `u8`/`i8` and `1111` + 16 bits for 16-bit types. It is `11111` + 32 bits for
    32-bit types and `111111` + 64 bits for 64-bit ones.

    A repeated value costs 1 bit, a step within `-64..=63` costs 9. With the delta of delta predictor, the residual
    is the change of the difference. A value that grows by the same step as the one before then costs 1 bit, as in
    the timestamp code of Gorilla.

- **The XOR code** (SW-32) is the XOR codec of a float column. It codes the XOR of the bit patterns of the value
  and the previous one:
    - `0` when it is zero (a repeated value);
    - `10` and the bits inside the window of the previous explicitly coded XOR (its leading and trailing zero
      counts) when the new XOR fits in it;
    - otherwise `11`, the leading zero count (5 bits for `f32`, 6 for `f64`), the significant bit count minus one
      (5 / 6 bits) and those bits. The bits become the new window.

    Pure bit operations: NaN payloads, `-0.0` and infinities round-trip exactly.

The [showcase](series.md) has the bytes.

## `OptionAnyVec`

Layout: `|presence header|present values in slot order|reverse lengths|`. The values are exactly what
`BufWriter::write` writes anywhere else: an `Unsized` value with its size, lists and strings with their length at
the back. They follow one another without padding between them. A `bool` takes one bit, and a `u8` aligns itself to
a byte as always.

The header starts with a mode nibble. The writer knows the present set before writing anything. It picks the mode
with the fewest bits for that set, and on a tie the first one in this table:

| Nibble    | Mode       | Then                                                                                                                                         |
|-----------|------------|----------------------------------------------------------------------------------------------------------------------------------------------|
| `0`       | all        | `n: UNib32`: slots `0..n` are present                                                                                                        |
| `1`       | dense      | `len: UNib32` (last present slot + 1), then `len` bits, one per slot, MSB first                                                              |
| `2`       | two-level  | `groups: UNib32` (of 8 slots, up to the last present one), a bit per group, then 8 bits for each group whose bit is set, slot `8g` in the MSB |
| `3`       | index list | `count: UNib32`, then `count` `UNib32`: the first present slot, then for each next one `slot - previous - 1`                                 |
| `4`..`15` | reserved   | a reader fails with `Error::EnumFutureVersionOrMalformedData`                                                                                |

No present slot at all is written as no bytes (a reader also takes `0 0` and `3 0` as empty). The mode nibble costs
nothing extra in practice: the `UNib32` after it is nibble-aligned anyway. The reserved codes leave room for slots
with a third state (absent / value / error, SW-56) at no cost to the two-state vec.

Header bits from a nibble boundary:

| Mode       | Bits                                                   |
|------------|--------------------------------------------------------|
| all        | `4 + 4·nibbles(n)`                                     |
| dense      | `4 + 4·nibbles(len) + len`                             |
| two-level  | `4 + 4·nibbles(groups) + groups + 8·(non-empty groups)` |
| index list | `4 + 4·(nibbles(count) + Σ nibbles(delta))`            |

Dense wins for clustered sets up to a few dozen slots. The index list wins for a few slots among many, and
two-level for a few dense clusters far apart. The [showcase](sparse_slots.md#how-much-it-saves) has the numbers.

## `Series<T>`

[`Series<T>`](series.md) (SW-60) has its own page on what it is for and when to reach for it; this section is the
bit-level layout. All bit-level codes below write most significant bit first through the bit cursor. They don't align
unless stated. `nib(x)` is the [`UNib32`](showcase.md#numbers-by-the-nibble) code written through the bit cursor
without nibble alignment.

```text
n:          UNib32 (nibble-aligned)     number of items; 0: nothing else follows
group(T):   the columns of T over all n items
padding:    zero bits to the next byte
```

`Series` is `ElementSize::Unsized`. As a field, it gets a [[length slot]] in the parent's FIFO like any other
[[evolvable]] value. Nothing *inside* a `Series` uses the FIFO, because a lazy reader walks the columns in parallel
and would consume FIFO entries out of order. At the top of a message or [[stream]] item, its extent is the buffer's
own.

**Groups.** A **run** codes a discrete leaf, such as an enum tag or a `bool`. It holds the first value and then the
changes, laid out as below. A type has a group over a subsequence of items: all of them at the top, fewer inside an
enum variant or an `Option`. The type's own rule writes the group, recursively. An empty subsequence writes nothing,
since the reader already knows its size from the [[tag run|tag runs]] above it:

| Type | Group |
|---|---|
| integers (`u8`..`u64`, `i8`..`i64`, `U1`..`U64`, `I2`..`I64`, `Nibble`, `UNib32`, `INib32`, `UVlq32`, `UVlq64`, `IVlq32`, `IVlq64`) | a numeric column at the type's value width |
| `u128`, `i128` | a numeric column, predictor raw and coder plain only (other codes malformed) |
| `f32`, `f64` | a float column |
| `bool` | a two-valued run |
| unit-only enum, or enum with data | a tag run (always the general form, even with 2 variants: a later version may add a third), then, for each variant that has items here, the variant's fields as a struct group over just those items |
| `Option<X>` | the `{ None, Some(X) }` enum: a two-valued tag run, then `group(X)` over the `Some` items |
| struct, `final_structure` / `self_describing` / `sized` | the fields' groups in declaration order |
| struct, evolvable (`Unsized`, the default) | outermost: `fields: nib` (how many fields this writer's `T` has), then the fields' groups; nested inside another group: `len: nib` (bits of the group after `len`), then the fields' groups |
| tuple, `[X; N]` | like a `final_structure` struct of the elements |
| `&str`/`String`, `&[u8]`, `RefVec<u8>`/`Vec<u8>`, or any type marked `#[series(opaque)]` | an opaque run of the bytes (`to_ww_bytes` for `#[series(opaque)]`) |

Columns appear in the order the groups above produce them: depth first, in declaration order, an enum's tag run
before its variants' columns. A reader needs this order to find every column's start in one forward pass.

**Numeric column:**

```text
predictor:  2 bits   00 raw, 01 delta, 10 delta of delta, 11 escape (reserved in v1: malformed)
coder:      2 bits   00 prefix, 01 packed, 10 constant, 11 plain
values:     m values of width W
```

The values split into **segments** at restarts, described below. With predictor delta or delta of delta, the
writer writes a segment's first value at the full width `W`. Every other value is a residual, wrapped at `W`:

- With predictor delta, the residual is the zigzag of the difference to the previous value.
- With predictor delta of delta, it is the zigzag of the change of that difference. The running difference starts
  at 0 at each segment start.
- With predictor raw, there are no segment starts. Every value is a residual: its zigzag for signed types, itself
  for unsigned ones.

Coders, for the residuals:

- **prefix** - each residual in the [delta code](#the-delta-and-xor-codes) at width `W`.
- **packed** - the residuals of a segment in blocks of 8. The last block of a segment is shorter, and `m` and the
  restarts give its length. A block is `width` in `bits(W)` bits, then each residual of the block at exactly `width`
  bits. `bits(W)` is 4 bits for `W = 8`, 5 for 16, 6 for 32 and 7 for 64, enough for `0..=W`. A block of all zeros
  costs only its width field.
- **constant** - the first residual of the column in the prefix code. Every later residual equals it, and the
  coder doesn't write it. Delta + constant is `t0 + period` (a regular clock, a counter); raw + constant is a plain
  constant column.
- **plain** - each residual at the full width `W`.

The writer may try any subset of predictor x coder combinations, or one chosen through `CodecPolicy`, and keeps the
smallest encoding. The reader follows whatever the 4-bit header says. Predictor `11` stays free for a later,
extended column mode. It is an escape, so existing codes keep their meaning and cost. A v1 reader fails on it with
`Error::MalformedSeries`.

**Float column:**

```text
codec:      4 bits   0000 plain (each value at full width), 0001 XOR (the XOR code), others reserved
```

With XOR, the first value of a segment is at full width, then each value is in the
[XOR code](#the-delta-and-xor-codes) against the previous one. A segment start also resets the leading and trailing
zero window.

**Run** (discrete leaves - enum tags, `bool`, `Option` presence, opaque bytes):

```text
first:      value of the first item
repeat:     1, gap: nib, value      a change: gap = items since the previous change (or the start) minus 1;
                                    value left out when two-valued (a change just flips it)
end:        0
```

A run writes an enum's [[discriminant]] as `nib`, whatever its `ww_repr`, and a `bool` as 1 bit. An opaque value
is `len: nib` bytes, zero bits to the next byte, then the bytes. A change landing at or past the subsequence's end is malformed.

**Restarts.** At a restart, a numeric or float column writes a full value, resets its codec state and ends its
packed block. A column restarts at an item where:

- the item enters this enum variant (or `Some`) from another one, so the column only ever holds that variant's own
  items;
- an **enum-typed field declared earlier in the same struct changed**. `Volt { prefix, value }` restarts `value`
  when `prefix` changes, so 480 µA followed by 120 mA is a full value, not a delta of -360;
- the enclosing group itself restarts, which propagates down.

`bool`, string and opaque runs never restart anything: otherwise a flag toggling every other item would cost a full
value each time. "Declared earlier" keeps one forward pass enough to decode. It also keeps evolution working: a
field appended later can never restart a column an older reader already knows how to read.

**Evolution.** `Series<T>` follows `T`'s own evolution rules, as `Vec<T>` does. The columns of an appended
`#[default = ..]` field go at the end of its struct's group, and an older reader skips them. Nested, it skips them
by the group length. Outermost, the `Series` simply ends after the columns the older reader knows. A newer reader of
older data fills the field's default into every item.

A `final_structure` / `self_describing` / `sized` struct has no count or length inside a `Series` either, exactly as
in plain form. A new enum variant an older reader doesn't know fails with
`Error::EnumFutureVersionOrMalformedData`, as a plain decode of that item would.

The [showcase](series.md#items-that-are-structs) has a 4-item example worked out byte by byte, including a
column restart.
