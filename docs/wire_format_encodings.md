---
level: nomicon
---

# Encodings of the special types

How the types of [special types](special_types.md) look on the wire. These codes are part of the wire format and
stay as they are. [Wire format internals](wire_format.md) covers the FIFO of lengths, `BufWriter` / `BufReader` and
`ElementSize`, which these build on.

## `TailSize<N>`

A `UVlq32` right-justified in `N` bytes (1 to 5, 5 by default), padded with empty `0x80` groups in front, so any
`UVlq32` reader decodes it. `N` is the capacity: 127 bytes for `N = 1`, 16 KB for 2, 2 MB for 3, 256 MB for 4,
4 GB for 5; serialization fails with `Error::LenTooLong` beyond it.

The value is the number of bytes from the end of the field to the end of the enclosing value, the value's own
reverse lengths included. The derive macro generates, around the fields after the slot, what you would write by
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

Two bit-level codes that [Series](#seriest) columns use (they were the standalone types `Delta`, `DeltaOfDelta` and
`XorFloat` before `Series`, SW-31 and SW-32). Both go through the bit cursor, most significant bit first, with no
alignment in between.

- **The delta code** (SW-31), the prefix coder of a numeric column: a residual `z` (the zigzag of a difference,
  wrapped at the width `W` of the column, so `u8` 0 after 255 is `+1`) is written as:

    | Prefix   | Then    | For            |
    |----------|---------|----------------|
    | `0`      | nothing | `z = 0`        |
    | `10`     | 7 bits  | `z < 128`      |
    | `110`    | 9 bits  | `z < 512`      |
    | `1110`   | 12 bits | `z < 4096`     |
    | `11110`  | 20 bits | `z < 2^20`     |
    | `111110` | 32 bits | `z < 2^32`     |

    Buckets at or above `W` are left out, and the last bucket is `W` bits after a `1` for every bucket and no `0`:
    `11` + 8 bits for `u8`/`i8`, `1111` + 16 bits for 16-bit types, `11111` + 32 bits for 32-bit, `111111` + 64
    bits for 64-bit types. A repeated value costs 1 bit, a step within `-64..=63` costs 9. With the delta of delta
    predictor the residual is the change of the difference: a value that grows by the same step as the one before
    costs 1 bit (the Gorilla timestamp code).

- **The XOR code** (SW-32), the XOR codec of a float column: the XOR of the bit patterns of the value and the
  previous one.
    - `0` when it is zero (a repeated value);
    - `10` and the bits inside the window of the previous explicitly coded XOR (its leading and trailing zero
      counts) when the new XOR fits in it;
    - otherwise `11`, the leading zero count (5 bits for `f32`, 6 for `f64`), the number of significant bits minus
      one (5 / 6 bits) and those bits, which become the new window.

    Pure bit operations: NaN payloads, `-0.0` and infinities round-trip exactly.

The [showcase](series.md) has the bytes.

## `OptionAnyVec`

Layout: `|presence header|present values in slot order|reverse lengths|`. The values are written exactly as
`BufWriter::write` writes them anywhere else (an `Unsized` value with its size, lists and strings with their length
at the back), one after another without padding between them: a `bool` takes one bit, a `u8` aligns itself to a
byte as always.

The header starts with a mode nibble. The writer knows the present set before writing anything and picks the mode
with the fewest bits for it (on a tie, the first one in this table):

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

Dense wins for clustered sets up to a few dozen slots, the index list for a few slots among many, two-level for a
few dense clusters far apart. The [showcase](sparse_slots.md#how-much-it-saves) has the numbers.

## `Series<T>`

SW-60. What [`Series<T>` is for and when to reach for it](series.md) is its own page; this is the bit-level layout.
All bit-level codes below write most significant bit first through the bit cursor, with no alignment unless stated;
`nib(x)` is the [`UNib32`](showcase.md#numbers-by-the-nibble) code written through the bit
cursor without nibble alignment.

```text
n:          UNib32 (nibble-aligned)     number of items; 0: nothing else follows
group(T):   the columns of T over all n items
padding:    zero bits to the next byte
```

`Series` is `ElementSize::Unsized`: as a field it gets a length slot in the parent's FIFO like any other evolvable
value, and nothing *inside* a `Series` uses the FIFO - a lazy reader walks the columns in parallel, which would
consume FIFO entries out of order. At the top of a message or stream item its extent is the buffer's own.

**Groups.** The group of a type over a subsequence of items (all of them at the top, fewer inside an enum variant
or an `Option`) is written by the type's own rule, recursively; an empty subsequence writes nothing (its size is
already known to the reader from the tag runs above it):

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

Columns appear in the order the groups above produce them: depth first, declaration order, an enum's tag run
before its variants' columns - the order a reader needs to find every column's start in one forward pass.

**Numeric column:**

```text
predictor:  2 bits   00 raw, 01 delta, 10 delta of delta, 11 escape (reserved in v1: malformed)
coder:      2 bits   00 prefix, 01 packed, 10 constant, 11 plain
values:     m values of width W
```

The values split into segments at restarts (below). With predictor delta or delta of delta, a segment's first value
is written at the full width `W`; every other value is a **residual**: the zigzag of the difference to the
previous value (delta) or of the change of that difference (delta of delta, the running difference starting at 0
at each segment start), wrapped at `W`. With predictor
raw there are no segment starts; every value is a residual (its zigzag for signed types, itself for unsigned ones).

Coders, for the residuals:

- **prefix** - each residual in the [delta code](#the-delta-and-xor-codes) at width `W`.
- **packed** - the residuals of a segment in blocks of 8 (the last block of a segment shorter, its length known
  from `m` and the restarts): `width` in `bits(W)` bits (4 bits for `W = 8`, 5 for 16, 6 for 32, 7 for 64 - enough
  for `0..=W`), then each residual of the block at exactly `width` bits. A block of all zeros costs only its width
  field.
- **constant** - the first residual of the column in the prefix code; every later residual equals it and is not
  written. Delta + constant is `t0 + period` (a regular clock, a counter); raw + constant is a plain constant
  column.
- **plain** - each residual at the full width `W`.

The writer may try any subset of predictor x coder combinations (or a fixed one via `CodecPolicy`) and keeps the
smallest encoding; the reader follows whatever the 4-bit header says. Predictor `11` is reserved for a later,
extended column mode (an escape, so existing codes keep their meaning and cost); a v1 reader fails on it with
`Error::MalformedSeries`.

**Float column:**

```text
codec:      4 bits   0000 plain (each value at full width), 0001 XOR (the XOR code), others reserved
```

XOR: the first value of a segment at full width, then the [XOR code](#the-delta-and-xor-codes)
against the previous value; a segment start also resets the leading/trailing zero window.

**Run** (discrete leaves - enum tags, `bool`, `Option` presence, opaque bytes):

```text
first:      value of the first item
repeat:     1, gap: nib, value      a change: gap = items since the previous change (or the start) minus 1;
                                    value left out when two-valued (a change just flips it)
end:        0
```

An enum's discriminant is written as `nib` (per its `ww_repr`); a `bool` as 1 bit; an opaque value as `len: nib`
bytes, zero bits to the next byte, then the bytes. A change landing at or past the subsequence's end is malformed.

**Restarts.** A numeric or float column restarts (full value, codec state reset, packed block ended) at an item
where: the item enters this enum variant (or `Some`) from another one, so the column only ever holds that variant's
own items; an **enum-typed field declared earlier in the same struct changed** (`Volt { prefix, value }` restarts
`value` when `prefix` changes, so 480 µA followed by 120 mA is a full value, not a delta of -360); or the enclosing
group itself restarts (it propagates down). `bool`, string and opaque runs never restart anything - a flag toggling
every other item would otherwise cost a full value each time. "Declared earlier" keeps one forward pass enough to
decode, and keeps evolution working: a field appended later can never restart a column an older reader already
knows how to read.

**Evolution.** `Series<T>` follows `T`'s own evolution rules, same as `Vec<T>` does: an appended `#[default = ..]`
field's columns go at the end of its struct's group, which an older reader skips (nested: via the group length;
outermost: the `Series` simply ends after the columns it knows, filling the field's default into every item for a
newer reader reading older data). A `final_structure` / `self_describing` / `sized` struct has no count or length
inside a `Series` either, exactly as in plain form. A new enum variant an older reader doesn't know fails with
`Error::EnumFutureVersionOrMalformedData`, as a plain decode of that item would.

The [showcase](series.md#items-that-are-structs) has a 4-item example worked out byte by byte, including a
column restart.
