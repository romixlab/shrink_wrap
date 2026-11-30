---
level: advanced
---

# Sparse slots: `OptionAnyVec`

An `OptionAnyVec` is a list of optional slots whose values can have different types, and only the present values are
written. It suits messages that carry some of many things, such as the [[properties]] that changed since the last update.

The type is a building block. Both sides know the type of each slot, which isn't stored, and slots are numbered from
0. If you want a struct with one optional field per slot, use a [`sparse` struct](sparse.md),
which is built on top of it.

## Writing and reading

Name the present slots first, in increasing order, then write their values:

```rust
--8<-- "shrink_wrap/tests/book/sparse_slots.rs:write"
```

To read, you ask for the slots in order, each as its type. An absent slot reads as `None`:

```rust
--8<-- "shrink_wrap/tests/book/sparse_slots.rs:read"
```

The first byte is the header: the mode (`1`) and the number of slots it covers (`4`). The next four bits say which
slots are present, then the values follow:

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/sparse_slots/three_slots.svg"
<figcaption>Slots 0, 2 and 3 are present; slot 1 takes only its presence bit.</figcaption>
</figure>

The writer picks the smallest of four header forms for the set of present slots.
[The wire format page](wire_format_encodings.md#optionanyvec) describes all four.

## How much it saves

Take 32 [[properties]] of type `f32`, of which the ones in slots 3, 17 and 30 changed. In any encoding, their values
take 12 bytes. The rest is overhead:

| Encoding                                | Bytes | Header                                   |
|-----------------------------------------|------:|------------------------------------------|
| `OptionAnyVec`, list of slots (chosen)  | 16    | `33 3d 1c 10`: mode, count and gaps      |
| `OptionAnyVec`, groups of 8             | 17    | `24 b1 04 00 20`: group bits and bytes   |
| `OptionAnyVec`, one bit per slot        | 18    | `1f 31 00 04 00 20`: 31 bits             |
| `EitherAnyVec` of `Either<(), f32>`     | 16    | four bytes of flags between the values   |

`EitherAnyVec` takes as much here. It pays a flag byte for every eight slots, whatever is present, and it pads
every group to a byte. It also needs both sides to agree on the number of slots. The difference shows in other cases:

| Present slots                    | `OptionAnyVec` | `EitherAnyVec` |
|----------------------------------|---------------:|---------------:|
| 0, 1 and 2 of 32                 | 13             | 16             |
| 29, 30 and 31 of 32              | 15             | 16             |
| slot 3 alone, of 32              | 6              | 8              |
| 3, 70 and 120 of 128             | 16             | 28             |
| three `bool`s at 3, 17 and 30    | 4              | 7              |

With all 32 slots present, an `OptionAnyVec` of `f32` takes 130 bytes, of which 2 are the header.

## Adding slots later

The header describes only what the writer sent, not how many slots either side knows. Older and newer code can read
each other's messages, as long as you only add slots at the end:

- A reader that knows fewer slots reads its own and stops, because the unknown values come after them.
- A reader that knows more slots sees the new ones as absent.

The type of a released slot can't change, as for a field of a struct. A value carries no length of its own, so a
reader can't skip a present value of an unknown type. With slots added only at the end, it never has to.

## Data you don't trust

`OptionAnyVec::new` reads the whole header and checks every count and length before using it. Data that doesn't add up
fails with `Error::MalformedOptionAnyVec`, and a cut-off header fails with an out-of-bounds error. Reading the values
is checked like any other read. The header can name slot numbers higher than the ones you know, so stop at your last
slot.

## Writing into a larger message

`OptionAnyVecBuilder` writes into a `BufWriter` that also holds other things. Use `new` for a vector that fills the
message, and `new_nested` for one that is a struct field or a slot of another vector. After `write` for each present
slot, call `finish`, which fails if a present slot got no value:

```rust
--8<-- "shrink_wrap/tests/book/sparse_slots.rs:nested"
```

Slot 1 of the outer vector holds a vector of its own. The bytes are the mode and count (`02`), slot 0 (`07`), the
inner vector of four bytes (`13`, `20`, `34 12`), and `04`, the size of the inner one.

```rust
--8<-- "shrink_wrap/tests/book/sparse_slots.rs:nested_read"
```

`read_slot` reads a slot by number and steps over absent slots before it. If a present slot lies in the gap, it fails
with `Error::OptionAnyVecUnknownSlot`, because the reader can't know its size. Use gaps only for numbers that are
never present, never for slots that a newer version might fill.

`OptionAnyVecBuilderOwned` is the same builder for a `BufWriterOwned`.

## All slots present: `EitherAnyVec`

`EitherAnyVec` is a list of values that are each one of two types. Every slot is present, and the number of slots
isn't stored. A reply to [multiple requests](../api/multi_requests.md#the-reply-an-eitheranyvec-of-results) uses it,
with an error or a value for each [[request]].

The next page, [Fixed and sparse layouts](layouts.md), changes how a whole type is laid out.
