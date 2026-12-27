---
level: nomicon
---

# Code size on small CPUs

This page measures how much code `shrink_wrap` costs on a CPU with a few kilobytes of memory. It shows where the
bytes go, what changed because of them and what is left. The firmware under test is a softcore firmware with 8 KB of
RAM for code, data and stack: the QERV RISC-V of fpga_tools' `busgen`. That firmware once had a hand-written
[[request]]/reply codec, because the derived one did not fit. From fpga_tools 0.9.0 (BUS-12) on, it runs on
`head_tail` views and variant writers (SW-52, SW-53, SW-54), and no hand-written codec is left.

Summary:

- Five changes shrank the derived codec of that firmware from 11.3 KB to 9.0 KB on RV32IC. All five keep the
  [[wire format]] as it is. On RV32I it went from 15.1 to 12.5 KB, on Cortex-M0 from 9.3 to 7.3 KB. With `sized` /
  `final_structure` types and linker relaxation it is 7.3 KB. The same codec written by hand is 5.2 to 5.8 KB.
- Half of the savings came from one change: the code no longer checks plain fields for an error one by one.
- An encoder whose types have no lists, strings or nested [[evolvable]] types does not link the code for lengths at
  all. A struct of eight fields then takes 964 bytes on RV32IC instead of 1476, and 1934 before any of these changes.
- The changes need no cargo feature, and this page proposes none. The linker leaves out what a firmware does not
  call, and a feature that changes the wire format would be a trap (see
  [Feature flags](code_size_hot_paths.md#feature-flags)).
- On RISC-V, one build setting is worth more than any of the code changes. Linker relaxation was off, and
  [`-C target-feature=+relax`](code_size_hot_paths.md#build-settings) saves 9 to 11 % for any firmware, hand-written
  ones too.

## The bench

`just size-bench` (the `size_bench` crate) builds one bare [[firmware image]] per test case
from `size_bench/fw` and prints `.text` + `.rodata` in bytes. `just size-bench -c busgen -t rv32ic -s 30`
prints the 30 largest symbols of an image instead.

The build profile is the one of the softcore firmware: nightly, `build-std = ["core"]`, `panic = "immediate-abort"`,
`opt-level = "z"`, fat LTO, one codegen unit, `-Zlocation-detail=none -Zfmt-debug=none`. Targets:

| name | target | flags |
| --- | --- | --- |
| `rv32i` | `riscv32i-unknown-none-elf` | |
| `rv32ic` | `riscv32i-unknown-none-elf` | `-C target-feature=+c` (what the softcore runs) |
| `rv32ic-relax` | `riscv32i-unknown-none-elf` | `-C target-feature=+c,+relax` |
| `thumbv6m` | `thumbv6m-none-eabi` | Cortex-M0, for comparison |
| `thumbv7em` | `thumbv7em-none-eabihf` | Cortex-M4F / M7 (Thumb-2), for comparison with larger MCUs |

Every case is a `run(rx, tx)` that decodes from one buffer and encodes into another. Inputs and outputs go through
`core::hint::black_box`, so the compiler computes nothing ahead of time and every decoded field counts as used. The bench
measures the images and never runs them.

| case | what it holds |
| --- | --- |
| `empty` | no `shrink_wrap` code: 38 bytes on RV32IC, the floor of every other case |
| `rw_de`, `rw_ser` | `BufReader` / `BufWriter` alone: a `u8`, a `bool`, a `u16`, a `u32` (`rw_ser` ends with `finish_no_lens()` after step 4) |
| `struct_de`, `struct_ser` | a struct of eight integers and flags (`Wave`) |
| `enum_de`, `enum_ser` | an enum of five small variants |
| `vec_de`, `vec_ser` | a struct with a `u16` and a `RefVec<u16>`, the list walked after decoding |
| `served_ser`, `served_de`, `served_echo` | a list of structs with a recursive enum in them: only written, only read, read and written back (SW-94) |
| `boxed_de`, `boxed_pass_de` | a value with a `RefBox` in it read, the box never opened (SW-94) |
| `bits_de`, `bits_ser` | a bit-packed struct: `U3`, `bool`, `U4`, `U12`, `I10`, `U20`, `U5`, `u8` (`Sample`, SW-38) |
| `option_de`, `option_ser` | a struct of ten fields, two of them `Option` |
| `busgen_de` | the softcore firmware's receive side: `Request` (18 variants, lists of structs and of `u16`, nested structs, an `Option<Wave>`) decoded and acted on |
| `busgen_ser` | its transmit side: one of the nine `Reply` variants encoded |
| `busgen` | both: a request decoded, acted on, its reply encoded |
| `busgen_hand` | the same as `busgen` with a hand-written codec: bytes, little endian, a list is a count and its items, reading past the end gives zeros |
| `reply` | a method's reply as `ww_codegen!` server code encodes it: a `Wave` return value alone, then the `ww_client_server::Event` around its bytes, and the error event when that fails |

`reply` needs the WireWeaver framework, so it lives there: `just size-bench-reply` in the wire_weaver repository
builds its image with the same runner (the `size_bench` library) and `size_bench_rt`.

The bench builds the cases with derived types twice: `evolvable` (the default, every type `Unsized`) and `final` (`sized`
where the fields allow it, else `final_structure`). The two differ only where a type is nested in another, so the
small cases give the same number for both.

`busgen_hand` is the yardstick, not `empty`. The [[handler]] that acts on a [[request]], the enum values it builds and the
bench's own `black_box` calls are in both `busgen` and `busgen_hand`. What the two differ by is the codec.

## Results

`.text` + `.rodata` in bytes, before (as of `f661ec9c`) and after the five [changes](code_size_bytes.md#what-was-changed):

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `rw_de` | | 796 → 648 | 512 → 444 | 472 → 404 | 430 → 364 |
| `rw_ser` | | 2540 → 688 | 1806 → 462 | 1690 → 428 | 1460 → 384 |
| `struct_de` | | 944 → 840 | 638 → 554 | 568 → 478 | 530 → 440 |
| `struct_ser` | | 2620 → 1348 | 1934 → 964 | 1746 → 872 | 1596 → 830 |
| `busgen_de` | evolvable | 10748 → 8468 | 7718 → 6040 | 7104 → 5442 | 6316 → 5044 |
| `busgen_ser` | evolvable | 6776 → 5284 | 4762 → 3650 | 4346 → 3256 | 4054 → 3224 |
| `busgen` | evolvable | 15148 → 12532 | 11308 → 9000 | 10338 → 8114 | 9302 → 7320 |
| `busgen` | final | 13672 → 11148 | 10320 → 8062 | 9496 → 7296 | 8370 → 6512 |
| `busgen_hand` | | 7824 | 5762 | 5152 | 4408 |

All cases after the changes:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `empty` | | 56 | 38 | 34 | 44 |
| `rw_de` | | 648 | 444 | 404 | 364 |
| `rw_ser` | | 688 | 462 | 428 | 384 |
| `struct_de` | | 840 | 554 | 478 | 440 |
| `struct_ser` | | 1348 | 964 | 872 | 830 |
| `enum_de` | | 1004 | 678 | 586 | 512 |
| `enum_ser` | | 1420 | 1012 | 920 | 864 |
| `vec_de` | | 908 | 592 | 548 | 536 |
| `vec_ser` | | 1634 | 1142 | 1074 | 1030 |
| `option_de` | | 980 | 658 | 554 | 520 |
| `option_ser` | | 1452 | 1048 | 936 | 888 |
| `busgen_de` | evolvable | 8468 | 6040 | 5442 | 5044 |
| `busgen_de` | final | 7588 | 5452 | 4920 | 4496 |
| `busgen_ser` | evolvable | 5284 | 3650 | 3256 | 3224 |
| `busgen_ser` | final | 4464 | 3180 | 2820 | 2796 |
| `busgen` | evolvable | 12532 | 9000 | 8114 | 7320 |
| `busgen` | final | 11148 | 8062 | 7296 | 6512 |
| `busgen_hand` | | 7824 | 5762 | 5152 | 4408 |

These tables leave out SW-37, which makes `vec_de`, `busgen_de` and `busgen` 50 to 140 bytes larger: see
[Lists of plain numbers](code_size_bytes.md#lists-of-plain-numbers-time-for-bytes).

With [[evolvable]] types, the derived codec on RV32IC is 1.55 times the size of the hand-written one. With final
types it is 1.4 times. Before the changes it was 1.95 and 1.8 times. Cortex-M0 code is about 20 % smaller than RV32IC
code for the same source.

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/code_size/flash_bars.svg"
<figcaption>Bytes of <code>.text</code> and <code>.rodata</code> for five of the cases above, on Cortex-M0+ and
RISC-V with the C extension, after the changes below.</figcaption>
</figure>

The encoders, before and after steps 4 and 5 alone (the [[FIFO of lengths]], SW-36; the decoders did not change):

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `rw_ser` | | 1456 → 688 | 996 → 462 | 920 → 428 | 794 → 384 |
| `struct_ser` | | 2092 → 1348 | 1476 → 964 | 1336 → 872 | 1240 → 830 |
| `enum_ser` | | 2160 → 1420 | 1536 → 1012 | 1396 → 920 | 1298 → 864 |
| `option_ser` | | 2220 → 1452 | 1572 → 1048 | 1412 → 936 | 1286 → 888 |
| `vec_ser` | | 1958 → 1634 | 1378 → 1142 | 1286 → 1074 | 1180 → 1030 |
| `busgen_ser` | evolvable | 5496 → 5284 | 3820 → 3650 | 3424 → 3256 | 3344 → 3224 |
| `busgen_ser` | final | 4708 → 4464 | 3356 → 3180 | 2972 → 2820 | 2944 → 2796 |
| `busgen` | evolvable | 12744 → 12532 | 9170 → 9000 | 8260 → 8114 | 7400 → 7320 |
| `busgen` | final | 11364 → 11148 | 8232 → 8062 | 7446 → 7296 | 6660 → 6512 |

`rw_ser`, `struct_ser`, `enum_ser` and `option_ser` have no lengths and lose the FIFO code (step 4). `vec_ser` and
the `busgen` cases have lists and keep it, smaller (step 5).

Where the 11 KB of the first `busgen` build went, and what each of the five changes did to it, is
[Where the bytes went](code_size_bytes.md). What the build profile itself is worth is in
[Hot paths and build settings](code_size_hot_paths.md), and the headroom still on the table in
[What is left](code_size_left.md).
