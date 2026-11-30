---
level: advanced
---

# Sparse structs: only the present fields

A struct with many optional fields, of which a message usually carries a few, wastes a bit per absent field in the
default encoding. The `sparse` directive writes the struct as an [`OptionAnyVec`](sparse_slots.md): a header that says
which fields are present, then only those values.

It suits updates that carry any subset of many values. In WireWeaver, the update of an
[observe request](../advanced/observe_levels.md#on-the-wire) is one, with a slot per [[resource]] of a [[trait level]].

## Declaring the fields

Every field has to be an `Option`. Each takes one slot, in the order of declaration. `#[slot = N]` places a field at
slot `N` instead; slot numbers increase, and gaps are allowed.

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:sparse"
```

## What goes on the wire

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:sparse_bytes"
```

With two fields present, the first byte says that the header uses one bit per slot and covers seven slots (`17`). The
next byte holds those bits, then come the speed and the bit of `on`:

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/sparse/motor.svg"
<figcaption>The slots 2 to 4 take only their presence bits.</figcaption>
</figure>

The writer picks the header form with the fewest bits for the set of present fields, as the
[wire format page](wire_format_encodings.md#optionanyvec) describes. A value with nothing present takes no bytes.

A field can have any type, including another `sparse` struct. A tree of levels is then one message, with one slot for
each child level. The [[borrowed]] and the [[owned]] types write the same bytes.

## Rules, checked at compile time

- Every field is an `Option`. `#[flag]` and `#[default = ..]` don't apply, because any field can be absent, and a
  field added later reads as `None` from older data.
- `sparse` is an encoding of its own. It excludes `final_structure`, `self_describing`, `sized`, `fixed_layout` and
  `head_tail`, and it doesn't apply to enums. A `sparse` struct is [[evolvable]].
- `#[slot = N]` is an integer past the slot of the previous field, below `u32::MAX`.

## Adding fields later

Add fields only after the last slot, as [the evolution rules](../evolution/rules.md#sparse-structs) say. An older
reader reads the fields that it knows and ignores the others, and a newer reader reads the new ones as `None`. A
reader with a gap where the data has a value fails with `Error::OptionAnyVecUnknownSlot`, so never fill a gap later.

The next page, [`Series<T>`](series.md), compresses long sequences of values.
