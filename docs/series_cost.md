---
level: nomicon
---

# What a series costs on a microcontroller

Measurements of `Series` on Cortex-M3, M4F and M7 parts: instructions, cycles, flash and bytes for each way to pick
codecs and to write a batch. Read [Sizes of series](series_sizes.md) first.

## Choosing the codecs

How the codecs of the columns are picked is a `SeriesPolicy`: `CodecPolicy::SMALLEST` tries every codec per
column and keeps the smallest, `CodecPolicy::fixed(numeric, float)` uses one for every column, both values chosen at
run time, so both link every codec and the trials. A type with `FixedCodecs` fixes the codecs at compile time and
links only them: `DeltaPacked` (delta and packed residuals, XOR floats) is one, and the `no_std` default of a
`ww_stream` batcher. All of them write the same bytes for the same codecs.

```rust title="sketch: fixed codecs"
#[derive(Clone, Copy)]
struct DeltaOfDeltaPacked;

impl FixedCodecs for DeltaOfDeltaPacked {
    const NUMERIC: NumericCodec = NumericCodec::new(Predictor::DeltaOfDelta, Coder::Packed);
    const FLOAT: FloatCodec = FloatCodec::Xor;
}

Series::with_policy(&items, DeltaOfDeltaPacked).to_ww_bytes(&mut buf)?;
```

What a `Series<Timed<Ampere>>` costs (64 samples of a motor's phase current, `t` a `DeviceMicros<u32>`,
`examples_mcu/mcu_qemu` and `mcu_qemu_m4f` at `opt-level = "z"` with fat LTO, instructions of one batch counted in
QEMU with `examples_mcu/qemu_icount` and divided by `n`; flash is the bin's `.text` minus the same bin without a
`Series`):

| Cortex-M3                       | instructions per item, n = 8 / 32 / 64 | bytes, n = 8 / 32 / 64 | flash   |
|---------------------------------|----------------------------------------|------------------------|---------|
| `SMALLEST`                      | 1096 / 965 / 946                       | 20 / 49 / 87           | 21.5 KB |
| `fixed(delta, packed)`          | 355 / 300 / 290                        | 25 / 78 / 151          | 21.5 KB |
| `fixed(delta-of-delta, packed)` | 359 / 290 / 278                        | 26 / 60 / 99           | 21.5 KB |
| `DeltaPacked`                   | 354 / 302 / 294                        | 25 / 78 / 151          | 15.9 KB |

A Cortex-M4F takes about the same instructions; its flash is 18.9 KB with a `CodecPolicy` and 13.6 KB with
`DeltaPacked`. On an STM32H725 (Cortex-M7 at 540 MHz, caches on, `examples_mcu/usb_stm32h725ig`'s
`series_encode_cycles`, same profile) a batch of 32 takes 22 700 cycles with `DeltaPacked` (42 µs, 710 cycles per
item) and 59 300 with `SMALLEST`. A fixed codec is about 3x cheaper in CPU than `SMALLEST`, for 1.2x to 1.7x the
bytes on this signal (a ramp after a step: delta of delta is the better fixed codec there, delta on flatter signals).
While `t` was a `Second` (a prefix and a number type per item) the same batch took 20 % to 50 % more instructions
in QEMU, 50 % to 75 % more cycles on the H725, and 30 % (M3) to 55 % (M4F) more flash.

### From the store, column by column

A batch kept in a `SeriesStore` can be written without rebuilding its items: `write_store_series` writes rows
of a store column by column, straight from its arrays, the same bytes as `Series::with_policy(items, policy)`.
`ww_stream`'s batchers do it on their own. It needs every enum and `Option` in the rows to keep one variant (a ww_si
prefix, a `NumericValue` type), so that no column restarts; otherwise, and for strings, byte lists and `UN` / `IN`
leaves, `write_store_series` writes nothing and says so, and the items are walked as before.

```rust title="sketch: write from the store"
let mut wr = BufWriter::new(&mut buf);
if !write_store_series::<Ampere, _, 32>(&mut wr, &store, 0..32, &DeltaPacked)? {
    // a prefix changed in the batch: rebuild the items and write `Series::with_policy(&items, DeltaPacked)`
}
```

One FOC level batch of the motor demo (21 quantities and the clock, n = 32: 21 x `Series<T>` + `Series<Second>`,
`examples_mcu/mcu_qemu`'s `qemu-store-columns` and `usb_stm32h725ig`'s `shared_clock_cycles`):

|                               | bytes | Cortex-M3 instructions | STM32H725 cycles, opt-level `z` / `3` |
|-------------------------------|-------|------------------------|---------------------------------------|
| `DeltaPacked`, item walk      | 1 251 | 118 283                | 264 900 / 96 800                      |
| `DeltaPacked`, from the store | 1 251 | 46 665                 | 53 200 / 36 800                       |
| `RawPlain`, from the store    | 2 882 | 78 873                 | 89 700 / 76 800                       |

Before the word-wide bit writer (, see the
[Nomicon of the Series article](../articles/series.md#the-bit-writer-and-reader-a-word-at-a-time)) these were
143 463, 74 898 and 115 063 instructions.

At opt-level `z` the cycles move by up to 15 % between builds with the code layout. A firmware that writes series
in a hot path gains more from `opt-level = 3` than from any codec: the series code is
generic and compiled into the firmware's own crate, so a `[profile.release.package.shrink_wrap]` override doesn't
reach it. A firmware that stays at `z` gets the bit writer's speed back with `shrink_wrap`'s `fast-io` feature (or
`optimize-speed` from Rust 1.101 or on nightly): since it is out of line at `z` by default, 0.75 KB smaller and up to 22 % slower, see
[Hot paths at opt-level z](code_size.md#hot-paths-at-opt-level-z).

### A prefix per item

A `ww_si` `Quantity` (`Ampere`, `Volt`, `Second`) carries its prefix and number type in every item; a
`Fixed<Ampere, Milli, i32>` has them in its type. In a `Series` both are a column of their own, a run, so a prefix
that stays the same over a batch costs about one byte per column on the wire. It costs more in CPU: the item walk
handles the prefix and the `NumericValue` of every item, and the store writer first checks that every row has the
same prefix and number type. A prefix that changes mid-batch (an autoranging device) restarts the numeric column
there, which the wire handles, but the store writer doesn't yet (): the whole column is rebuilt item by item
and walked.

One FOC level batch of the motor demo, the same numbers both ways (21 properties in mA, µ and nV as `i32`, n = 32,
two batches, `DeltaPacked`; `examples_mcu/mcu_qemu`'s `qemu-dyn-prefix-quantity`, `-fixed` and `-auto`, and
`usb_stm32h725ig`'s `dyn_prefix_cycles`, the H725 warm):

|                                    | bytes per batch | Cortex-M3 instructions, `z` / `3` | STM32H725 cycles, `z` / `3` |
|------------------------------------|-----------------|-----------------------------------|-----------------------------|
| 21 x `Series<Quantity>`, item walk | 1 214 / 1 151   | 289 200 / 117 300                 | 350 400 / 125 600           |
| 21 x `Series<Fixed>`, item walk    | 1 188 / 1 128   | 85 500 / 54 800                   | 98 600 / 66 200             |
| 21 x `Series<Quantity>`, store     | 1 214 / 1 151   | 66 300 / 34 100                   | 77 000 / 39 500             |
| 21 x `Series<Fixed>`, store        | 1 188 / 1 128   | 52 000 / 24 500                   | 64 900 / 25 200             |
| clock: `Series<Second>`, store     | 37              | 3 124 / 1 583                     | 3 552 / 1 739               |
| clock: `Series<DeviceMicros<u32>>` | 36              | 2 426 / 1 098                     | 2 978 / 1 100               |

From the store, the way `ww_stream`'s batchers and observe cells write a level, a prefix per item costs about 21
instructions per item on the M3 at `z` (14 at `3`) and 18 cycles on the H725 (21 at `3`): 19 % more cycles at `z`, 57
% more at `3`. On the M3 at `z` about 60 % of it is the check for one prefix and one number type (), the rest is
reading the number out of the `NumericValue` store. By the item walk a `Quantity` takes 2x to 3.5x the CPU of a
`Fixed`. The bytes differ by 23 to 26 per batch, 2 %. The `Fixed` bin's `.text` is 15.6 KB against 22.3 KB at `z`
(20.2 KB against 52.1 KB at `3`).

Autoranged (each value at the finest prefix whose number fits an `i16`, so a phase that wraps or a flux through
zero changes prefix mid-batch: 8 changes in 4 of the 21 columns of the first batch, 2 in 1 of the second), a column
the store can't take costs 16 700 instructions on the M3 at `z` against 3 300 for one it can, and the first batch
138 200 cycles on the H725 at `z` against 77 000 for the quantities without changes.

A device that knows its prefixes at build time (most do: an ADC's step, a PWM's resolution) gets the cheaper column
with `Fixed`, at the same bytes; a `Quantity` is for a unit chosen at run time, and an autoranging one is cheap on
the wire but, until , not in CPU.

