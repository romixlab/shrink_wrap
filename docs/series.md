---
level: advanced
---

# `Series<T>`: compressed sequences

`Series<'i, T>` is a list of `T` that is written column by column instead of item by item. Each leaf field of `T` is
a column, and each column is compressed on its own. For samples that change slowly, such as sensor readings,
counters and timestamps, the result is three to eight times smaller than a plain list. It stays [[evolvable]], can be
read without copying, and works without `std` and without an allocator.

You use a `Series` where you would use a list: as a field, a [[property]], a [[method]] argument or a [[stream]] item. A stream
can also [[batch]] many samples into one `Series` for you, see [Batching](../advanced/batched_streams.md).

## A list of numbers

A `Series` of plain numbers is one column. It starts with the item count and a header that names the codec. Each
value then follows as a small step from the one before.

```rust
--8<-- "shrink_wrap/tests/book/series.rs:numbers"
```

The `Series` has the same size as the list here, because five values are too few to gain. The bits show what it
stores:

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/series/numbers.svg"
<figcaption>Five readings as a series: the first value, then steps from the one before.</figcaption>
</figure>

A step of 0 costs one bit, and a small step costs 9 bits. A step that doesn't fit takes the full width of the number.
The codes are in [wire format internals](wire_format_encodings.md#the-delta-and-xor-codes).

## Timestamps and floats

A column picks the smallest of its codecs. Timestamps that tick at a steady rate compress best by the change of the
step. You can also fix one codec for every column:

```rust
--8<-- "shrink_wrap/tests/book/series.rs:timestamps"
```

Floats use the XOR of a value with the one before. A repeated value costs one bit:

```rust
--8<-- "shrink_wrap/tests/book/series.rs:floats"
```

## Items that are structs

Any struct or enum that derives `series` can be an item. Its fields, nested to any depth, become columns:

```rust
--8<-- "shrink_wrap/tests/book/series.rs:types"
```

Four samples of voltage and current take 14 bytes in a series:

```rust
--8<-- "shrink_wrap/tests/book/series.rs:four"
```

[Sizes of series](series_sizes.md) shows how much smaller that is than a list, and what makes columns small.

## Which types can be items

- Integers, `f32`, `f64`, `bool`, `Option`, tuples and arrays.
- Structs and enums that derive `series`, including generic ones.
- Strings and byte lists, kept as an opaque run, and any field marked `#[series(opaque)]`.

Recursive types, `Result`, lists other than byte lists, `TailSize`, sparse structs and tuple structs are not
supported. Each is a compile error that names the field. [The derive reference](derive_reference.md#series) has the
rules.

## Reading and evolving

Reading checks every column in one pass without allocating. The result keeps only the item count and where the
columns start, so a message with a `Series` stays small on a microcontroller's stack. `iter()` then finds the
columns again without checking them a second time, and decodes one item at a time. Finding where a column starts
walks only the columns before it. A `Series` of one column therefore decodes in two passes: the check and the items.

Malformed data is always an error, never a panic. The count is capped at 65,535 items. A column can take no bits per item, so the
count can't be checked against the bytes left.

A `Series<T>` evolves as `T` does. A field that you append with `#[default = ..]` gets a column at the end. An older
reader skips it, and a newer reader that reads older data fills it from the default.

## Reading it without the type

A `Series<T>` is in the [[introspection]] data, so [[clients]] without generated code read it too. `ww` and the
[[dynamic client]] show a list of items. Python gives the items, or with `decode_columns` one array per leaf field:

```python
cols = dev.readings.decode_columns(data)
cols["value"]               # array([3298, 3299, ...], dtype=int32)
cols["status"]              # array(['Idle', 'Busy', ...], dtype=object)
cols["status.Fault.code"]   # masked where an item is in another variant
```

The bytes come from a device, so they are untrusted. The decoder limits the work and the memory it spends, not only
the length of the bytes.

## Where to go next

- [Sizes of series](series_sizes.md): how small, and why.
- [Collecting items on a device](series_store.md): the store that holds a [[batch]] until it is written.
- [What a series costs on a microcontroller](series_cost.md): instructions, cycles and flash.
