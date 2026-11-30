---
level: advanced
---

# Sizes of series

A list writes one item after another. A `Series` writes one column per leaf field, over all items, and picks the
cheapest form for each column. This page shows what that saves and why.

## Why columns are small

- **Discrete leaves** are runs: the first value, then one entry per change. These are enum tags, such as a [[prefix]] or
  the storage tag of a number, and also `bool`, the presence of an `Option`, and strings. A value that never changes
  in a [[batch]] costs about five bits in total.
- **Numeric leaves** use a predictor (the raw value, the delta, or the change of the delta) and a coder. Each column
  tries every combination and keeps the smallest.
- **Float leaves** are plain or XOR-coded.

A column starts again where an enum field declared earlier in the same struct changes. A current that jumps from
microamps to milliamps then gets a full value instead of a meaningless delta across the jump.

Every batch carries its own first values and headers, so a lost batch never corrupts the next one.

## Against a list

This signal is the voltage within 1 mV and the current within 2 µA, 100 samples:

```rust
--8<-- "shrink_wrap/tests/book/series.rs:steady"
```

The list takes 902 bytes and the series 91, which is about 10 times smaller. A noisy signal gains less, because every
bit of noise costs a bit.

## How many items make a batch

A column pays for its header once per [[batch]], so small batches gain little:

```rust
--8<-- "shrink_wrap/tests/book/series.rs:by_count"
```

One item costs the same as in a list. From two items on a series is smaller, and most of the gain is there by 32
items.

## Integers beat floats

A steady `f32` voltage of 100 values takes about 136 bytes with the XOR code. The same signal as `U16` millivolts
with a [[prefix]] takes 45 bytes. The prefix sets the resolution, and noise below that resolution costs nothing. A float
pays for every bit of mantissa that the noise of the converter touches.

## Time

`Timed<V, Tm>` is a struct of a time point `t` and a value. In a series, `t` is a column like any other, and a
regular sampling rate costs almost nothing, since the delta is constant. Use `Series<Timed<T>>` when a [[batch]] needs
its own timestamps. Where a [[stream]] already carries one time for the whole batch, a plain `Series<T>` works as well.
[Time points](../std_library/time_points.md#which-time-point) explains the types of `t`.

## The most a batch can take

A [[batch]] has to fit in the message that carries it, so a device needs the worst case without writing the series.
`Series::<T>::max_bytes(n)` gives it, from the longest code of every column under any codec, with every run changing
at every item. Strings, byte lists and opaque fields have no bound, and the call returns `None`.

```rust
--8<-- "shrink_wrap/tests/book/series.rs:bound"
```

These 32 readings take 20 bytes against a bound of 244. The bound tells you when a batch is safely below a budget.

The next page, [Collecting items on a device](series_store.md), shows where a device keeps the items of a series before it writes them.
