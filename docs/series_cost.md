---
level: nomicon
---

# What a series costs on a microcontroller

Measurements of `Series` on Cortex-M3, M4F and M7 parts: instructions, cycles, flash and bytes for each way to pick
codecs and to write a batch. Read [Sizes of series](series_sizes.md) first.

## Choosing the codecs

A `SeriesPolicy` picks the codecs of the columns. There are three kinds:

* `CodecPolicy::SMALLEST` tries every codec on each column and keeps the smallest.
* `CodecPolicy::fixed(numeric, float)` uses one codec for every column, chosen at run time. Like `SMALLEST`, it links
  every codec and the trials.
* A type with `FixedCodecs` fixes the codecs at compile time and links only them.

`DeltaPacked` (delta and packed residuals, XOR floats) is such a type, and the `no_std` default of a `ww_stream`
batcher. All three write the same bytes for the same codecs.

```rust title="sketch: fixed codecs"
#[derive(Clone, Copy)]
struct DeltaOfDeltaPacked;

impl FixedCodecs for DeltaOfDeltaPacked {
    const NUMERIC: NumericCodec = NumericCodec::new(Predictor::DeltaOfDelta, Coder::Packed);
    const FLOAT: FloatCodec = FloatCodec::Xor;
}

Series::with_policy(&items, DeltaOfDeltaPacked).to_ww_bytes(&mut buf)?;
```

## One batch of a current signal

The table gives the cost of a `Series<Timed<Ampere>>`: 64 samples of a motor's phase current, with `t` a
`DeviceMicros<u32>`. The code is in `examples_mcu/mcu_qemu` and `mcu_qemu_m4f`, built at `opt-level = "z"` with fat
LTO. The instructions of one batch are counted in QEMU with `examples_mcu/qemu_icount` and divided by `n`. Flash is
the `.text` of the binary minus that of the same binary without a `Series`.

| Cortex-M3                       | instructions per item, n = 8 / 32 / 64 | bytes, n = 8 / 32 / 64 | flash   |
|---------------------------------|----------------------------------------|------------------------|---------|
| `SMALLEST`                      | 1096 / 965 / 946                       | 20 / 49 / 87           | 21.5 KB |
| `fixed(delta, packed)`          | 355 / 300 / 290                        | 25 / 78 / 151          | 21.5 KB |
| `fixed(delta-of-delta, packed)` | 359 / 290 / 278                        | 26 / 60 / 99           | 21.5 KB |
| `DeltaPacked`                   | 354 / 302 / 294                        | 25 / 78 / 151          | 15.9 KB |

A Cortex-M4F takes about the same instructions. Its flash is 18.9 KB with a `CodecPolicy` and 13.6 KB with
`DeltaPacked`.

An STM32H725 (Cortex-M7 at 540 MHz, caches on, same profile) ran a batch of 32 with
`examples_mcu/usb_stm32h725ig`'s `series_encode_cycles`. `DeltaPacked` takes 22 700 cycles (42 µs, 710 cycles per
item), `SMALLEST` 59 300.

A fixed codec costs about a third of the CPU of `SMALLEST`, for 1.2x to 1.7x the bytes on this signal. The signal is
a ramp after a step, where delta of delta is the better fixed codec. On flatter signals delta is.

A `t` of type `Second` carries a prefix and a number type per item. With it the same batch takes 20 % to 50 % more
instructions in QEMU and 50 % to 75 % more cycles on the H725. It also takes 30 % (M3) to 55 % (M4F) more flash.

## From the store, column by column

A batch kept in a `SeriesStore` can be written without rebuilding its items. `write_store_series` writes rows of a
store column by column, straight from its arrays. The bytes are the same as from
`Series::with_policy(items, policy)`, and the batchers of `ww_stream` use it on their own.

It needs every enum and `Option` in the rows to keep one variant, such as a ww_si prefix or a `NumericValue` type, so
that no column restarts. Otherwise `write_store_series` writes nothing and says so, and the items are walked. The same
holds for strings, byte lists and `UN` / `IN` leaves.

```rust title="sketch: write from the store"
let mut wr = BufWriter::new(&mut buf);
if !write_store_series::<Ampere, _, 32>(&mut wr, &store, 0..32, &DeltaPacked)? {
    // a prefix changed in the batch: rebuild the items and write `Series::with_policy(&items, DeltaPacked)`
}
```

The next batch is one level of the field-oriented control (FOC) loop in the motor demo. It has 21 quantities and the
clock at n = 32, written as 21 times `Series<T>` and one `Series<Second>`. The code is `examples_mcu/mcu_qemu`'s
`qemu-store-columns` and `usb_stm32h725ig`'s `shared_clock_cycles`.

|                               | bytes | Cortex-M3 instructions | STM32H725 cycles, opt-level `z` / `3` |
|-------------------------------|-------|------------------------|---------------------------------------|
| `DeltaPacked`, item walk      | 1 251 | 118 283                | 264 900 / 96 800                      |
| `DeltaPacked`, from the store | 1 251 | 46 665                 | 53 200 / 36 800                       |
| `RawPlain`, from the store    | 2 882 | 78 873                 | 89 700 / 76 800                       |

Without the [word-wide bit writer](../articles/series.md#the-bit-writer-and-reader-a-word-at-a-time) these rows take
143 463, 74 898 and 115 063 instructions.

## The optimization level

At opt-level `z` the cycles move by up to 15 % between builds with the code layout. A firmware that writes series in a
hot path gains more from `opt-level = 3` than from any codec. The series code is generic and compiled into the
firmware's own crate, so a `[profile.release.package.shrink_wrap]` override doesn't reach it.

A firmware that stays at `z` gets the speed of the bit writer back with the `fast-io` feature of `shrink_wrap`. From
Rust 1.101 or on nightly, `optimize-speed` does it too. By default the bit writer is out of line at `z`, which is
0.75 KB smaller and up to 22 % slower. See
[Hot paths at opt-level z](code_size_hot_paths.md#hot-paths-at-opt-level-z).

## A prefix per item

A `ww_si` `Quantity` (`Ampere`, `Volt`, `Second`) carries its prefix and number type in every item. A
`Fixed<Ampere, Milli, i32>` has them in its type. In a `Series` both are a column of their own, a run. A prefix that
stays the same over a batch therefore costs about one byte per column on the wire.

It costs more in CPU. The item walk handles the prefix and the `NumericValue` of every item. The store writer first
checks that every row has the same prefix and number type.

A prefix that changes mid-batch, as on an autoranging device, restarts the numeric column there. The wire handles
this, but the store writer doesn't: it rebuilds the whole column item by item and walks it.

The table compares the same numbers both ways on the FOC batch: 21 properties in mA, µ and nV as `i32`, n = 32, two
batches, `DeltaPacked`. The code is `examples_mcu/mcu_qemu`'s `qemu-dyn-prefix-quantity`, `-fixed` and `-auto`, and
`usb_stm32h725ig`'s `dyn_prefix_cycles`, with the H725 warm.

|                                    | bytes per batch | Cortex-M3 instructions, `z` / `3` | STM32H725 cycles, `z` / `3` |
|------------------------------------|-----------------|-----------------------------------|-----------------------------|
| 21 x `Series<Quantity>`, item walk | 1 214 / 1 151   | 289 200 / 117 300                 | 350 400 / 125 600           |
| 21 x `Series<Fixed>`, item walk    | 1 188 / 1 128   | 85 500 / 54 800                   | 98 600 / 66 200             |
| 21 x `Series<Quantity>`, store     | 1 214 / 1 151   | 66 300 / 34 100                   | 77 000 / 39 500             |
| 21 x `Series<Fixed>`, store        | 1 188 / 1 128   | 52 000 / 24 500                   | 64 900 / 25 200             |
| clock: `Series<Second>`, store     | 37              | 3 124 / 1 583                     | 3 552 / 1 739               |
| clock: `Series<DeviceMicros<u32>>` | 36              | 2 426 / 1 098                     | 2 978 / 1 100               |

The batchers and observe cells of `ww_stream` write a level from the store. There a prefix per item costs about 21
instructions per item on the M3 at `z` (14 at `3`). On the H725 it costs 18 cycles per item at `z` (21 at `3`), which
is 19 % more cycles at `z` and 57 % more at `3`.

On the M3 at `z` about 60 % of that cost is the check for one prefix and one number type. The rest is reading the
number out of the `NumericValue` store.

By the item walk a `Quantity` takes 2x to 3.5x the CPU of a `Fixed`. The bytes differ by 23 to 26 per batch, 2 %. The
`.text` of the `Fixed` binary is 15.6 KB against 22.3 KB at `z` (20.2 KB against 52.1 KB at `3`).

## Autoranging

An autoranged signal puts each value at the finest prefix whose number fits an `i16`. A phase that wraps, or a flux
through zero, then changes prefix mid-batch. The first batch has 8 changes in 4 of the 21 columns, the second 2 in 1.

A column the store can't take costs 16 700 instructions on the M3 at `z`, against 3 300 for one it can. On the H725 at
`z` the first batch takes 138 200 cycles, against 77 000 for the quantities without changes.

## Which type to use

A device usually knows its prefixes at build time: the step of an ADC, the resolution of a PWM. It gets the cheaper
column with `Fixed`, at the same bytes. A `Quantity` is for a unit chosen at run time. An autoranging one is cheap on
the wire, but not in CPU.

