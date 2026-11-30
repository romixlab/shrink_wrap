---
level: nomicon
---

# Hot paths and build settings

This page covers what the build itself is worth, apart from any change to `shrink_wrap` or the derive. It covers
the compiler flags that move the numbers of [Where the bytes went](code_size_bytes.md). It weighs the bit I/O
trade-off between a firmware built for size and one built for speed. Last, it shows the cargo features that let a
firmware leave whole [[request]] kinds out.

## Build settings

These settings are not `shrink_wrap`'s to fix, but each is worth more than any single code change:

- **Linker relaxation on RISC-V.** `riscv32i-unknown-none-elf` builds without it, so every call that is not
  inlined is `auipc` + `jalr`, 8 bytes. With `-C target-feature=+relax` the linker turns them into `jal` (4 bytes)
  or `c.jal` (2 bytes): `busgen` 9000 → 8114, `busgen_hand` 5762 → 5152. Add it to the `rustflags` of any RISC-V
  firmware that is short of space.
- **A byte-wise `memcpy`, for very small targets only** (SW-39), is a measurement and advice: nothing in
  `shrink_wrap` depends on it or asks for it. The `memcpy` of `compiler_builtins` is 338 bytes on RV32IC (316 on
  Cortex-M0), word-wise with alignment handling. The linker pulls it in as soon as code moves a value of more than a
  few words. A [[request]] or reply enum is such a value, and so is an encoder's value.
  `-Zbuild-std-features=optimize_for_size` does not change it.

  A firmware can define its own, a byte at a time: 22 bytes on RV32IC and Cortex-M0, 36 on RV32I. Its symbol wins
  over the weak one of `compiler_builtins`. It is worth it only where 300 bytes decide whether the firmware fits (the
  8 KB softcore above), and only with the downsides in mind:

    - **Speed**: one byte per iteration instead of a word, about four times slower for long copies. Fine for moves
      of a few dozen bytes, not for a firmware that copies buffers.
    - **It replaces `memcpy` for the whole firmware**, every crate in it: HAL, drivers,
      buffer copies of the [[transport]], not only `shrink_wrap`'s moves.
    - **The compiler can turn the loop back into a call of `memcpy`.** LLVM recognizes a byte copy loop and
      replaces it with `memcpy`. Inside `memcpy`, that call is the function itself: an endless recursion.
      `compiler_builtins` guards against this with `#![no_builtins]`; the code below uses a volatile store. With the nightly of October 2026 LLVM
      leaves the loop alone without it as well, in `memcpy` and in `__aeabi_memcpy`, but nothing promises that.
      Check the disassembly when changing it.
    - **`memmove`, `memset`, `memcmp` are separate** and stay those of `compiler_builtins` (none of them is linked
      in the bench images).
    - On Arm, code calls `__aeabi_memcpy`, whose `compiler_builtins` version calls its own `memcpy` directly, so that
      symbol has to be defined too (and `__aeabi_memcpy4` / `__aeabi_memcpy8` if the code uses them).

  ```rust title="sketch: a firmware's own byte-wise memcpy"
  mod byte_memcpy {
      use core::ffi::c_void;

      #[inline(always)]
      unsafe fn copy(dest: *mut c_void, src: *const c_void, n: usize) {
          let (dest, src) = (dest.cast::<u8>(), src.cast::<u8>());
          let mut i = 0;
          while i < n {
              // volatile: LLVM must not turn the loop back into a call of `memcpy`, i.e. of itself
              unsafe { dest.add(i).write_volatile(*src.add(i)) };
              i += 1;
          }
      }

      #[unsafe(no_mangle)]
      pub unsafe extern "C" fn memcpy(dest: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
          unsafe { copy(dest, src, n) };
          dest
      }

      #[cfg(target_arch = "arm")]
      #[unsafe(no_mangle)]
      pub unsafe extern "C" fn __aeabi_memcpy(dest: *mut c_void, src: *const c_void, n: usize) {
          unsafe { copy(dest, src, n) };
      }
  }
  ```

  `just size-bench --fw-features byte_memcpy` builds the bench with it (`size_bench/fw/rt/src/lib.rs`, off by
  default; the tables above are without it). Every image that copies a value is 300 to 410 bytes smaller, and the
  others do not change:

  | case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
  | --- | --- | ---: | ---: | ---: | ---: |
  | `struct_ser` | | 1348 → 936 | 964 → 640 | 872 → 554 | 830 → 526 |
  | `vec_ser` | | 1634 → 1222 | 1142 → 818 | 1074 → 756 | 1030 → 726 |
  | `busgen_de` | evolvable | 8604 → 8192 | 6126 → 5802 | 5504 → 5182 | 5112 → 4806 |
  | `busgen_ser` | evolvable | 5284 → 4872 | 3650 → 3326 | 3256 → 2938 | 3224 → 2922 |
  | `busgen` | evolvable | 12664 → 12252 | 9086 → 8762 | 8180 → 7848 | 7384 → 7082 |
  | `busgen` | final | 11268 → 10856 | 8134 → 7810 | 7356 → 7030 | 6576 → 6270 |
  | `busgen_hand` | | 7824 → 7412 | 5762 → 5438 | 5152 → 4834 | 4408 → 4104 |
  | `rw_de`, `struct_de`, `vec_de`, `bits_de`, .. | | unchanged | | | |

  The other `_ser` cases lose the same 412 / 324 / 318 / 304 bytes. With both settings the derived `busgen` codec
  is 7848 bytes on RV32IC ([[evolvable]]) and 7030 (final), the hand-written one 4834.

## Hot paths at opt-level z

A firmware built for size (`opt-level = "z"`) and one built for speed (`3`) want different things from the bit
writer and reader. `Series` columns, `UN` fields and the length nibbles all go through them. Inlined into the few
functions that write and read bits, they are faster; out of line, they are smaller.

`shrink_wrap` doesn't force either by default (SW-70). The small private helpers (`push_bits`, `put_in_word`, `take_in_word`, the big-endian word loads and
stores, masks) are plain `#[inline]` hints, which `opt-level = 3` follows and `z` mostly doesn't. Two cargo features
of `shrink_wrap` change that:

| feature | what it does | toolchain |
| --- | --- | --- |
| none (firmware default) | the helpers are hints; `BufReader::new`, `BufWriter::new` and the paths of a size-prefixed value (`split_sized`, `begin_unsized`, `end_unsized`) are out of line (SW-74) | any |
| `fast-io` (on with `std`) | the helpers are `#[inline(always)]`, as before SW-70; the constructors and the size-prefixed paths are hints | any |
| `optimize-speed` | the bit primitives (`put_bits`, `put_block`, `put_low_bits`, `take_bits`, `read_un32`, ..) and the numeric `Series` loops are `#[optimize(speed)]`; the helpers stay hints, or forced with `fast-io` too | Rust 1.101 or nightly |

`std` turns `fast-io` on, so hosts get the fast paths without asking. A firmware has no `std` and opts in by naming
the feature on its own `shrink_wrap` dependency. Cargo unifies features, so any crate in the build that turns one on
turns it on for all of them. That only costs size, never correctness. A stable compiler older than 1.101 ignores
`optimize-speed` with a build warning, so `--all-features` still builds there.

```toml
# Cargo.toml of a firmware built with opt-level = "z" that encodes series in a hot path
[dependencies]
shrink_wrap = { version = "0.2", default-features = false, features = ["fast-io"] }
```

The constructors are out of line by default because a firmware makes readers and writers in dozens of per-type
copies (`dispatch::des::<T>`, `to_ww_bytes`, ..). Inlined, each is about 20 bytes of stores; a call is about 8
(SW-74, Portwright −968 B).

The price shows at `opt-level = 3`, in a function that makes a reader or writer and uses it in a tight loop. Its
address goes to `new`, so LLVM no longer keeps its fields in registers. Reading 64 nibbles took 983 instructions
before and 2189 after; `fast-io` gives the 983 back. Readers and writers passed to a decoder or encoder by `&mut` are
in memory either way. [The flash budget](../articles/flash_budget.md#sw-74-reader-and-writer-plumbing) has the
numbers.

Some paths stay forced in every mode. The one-line wrappers stay forced: `read_u16` and the other integer reads and
writes, the `_latch` methods, and the trait defaults the derive calls. Inlined, they cost nothing in size; out of
line, they cost a call each. The per-item paths of `Series` stores and [[observe cells]] stay forced too, because they
run in interrupts. As hints at `z`, a row capture of the FOC bench went from 266 to 1456 instructions, and its stack
from 144 to 416 bytes.

The table compares against the same commit before SW-70. Flash comes from thumbv6m (Cortex-M0+) builds of the same
checkout path, because panic locations carry the path. Instructions come from a Cortex-M3 under QEMU (`qemu_icount`):

| | none | `"inline"` | `"optimize"` |
| --- | ---: | ---: | ---: |
| server floor, `fw-z` ([flash budget](../articles/flash_budget.md), sync and async) | −740 B | ±0 | +208 B |
| server floor, `fw-3` | ±0 | ±0 | ±0 |
| Portwright firmware, `z` / `3`, with the shared path for lists of plain numbers | −824 / −892 B | | |
| `Series` encode / decode per item, `fw-z` (units budget, 100.7 / 424.0 before) | 125.2 / 458.0 | 100.7 / 424.0 | 90.5 / 391.4 |
| hot benches, `fw-z`: FOC batch encode, encode from a store, `Series` encode, bit I/O, shared clock | +12, +22, +6, +12, +5.5 % | ±0 | −1.3 .. −2.8 % |
| struct encode / decode, interrupt-side row capture | ±0 | ±0 | ±0 |

At `fw-3` all three give the same instructions. The default saves about 0.75 KB in a firmware built for size, and
makes its task-side encoding of series and bit fields 5-22 % slower. `"inline"` is the code from before SW-70. On
nightly, `"optimize"` is faster than before for 0.2 KB.

## Feature flags

The options that were on the table, and why none became a cargo feature:

| idea | verdict |
| --- | --- |
| decode-only / encode-only | nothing to do: unused code is not linked (6.0 KB and 3.7 KB of the 9.0 KB) |
| no `u4` / nibble / varint support | nothing to do for the types (`UNib32`, `UVlq32`, `Nibble` are linked only when used); the nibble code of the FIFO of lengths is linked only for types with lengths (step 4) |
| no evolution support | exists per type as `sized` / `final_structure` (0.9 to 1.0 KB here). As a cargo feature it would change the wire format of every type at once, and cargo unifies features across a build: one crate in the tree turning it on would silently change the bytes of all the others |
| fixed-size-only mode, no FIFO of lengths | done without a flag (step 4): decided per type at compile time |
| cheaper errors | done (step 2), for everybody |
| `#[inline(never)]` shared helpers, non-generic paths | done for the integer reads and writes (steps 2 and 3), and, not generic, for lists of plain numbers (SW-70: one `write_plain_list` / `skip_plain_list` for every `RefVec<u8>`, `RefVec<u32>`, ..) |
| speed of the bit paths in a size build | a `--cfg`, not a feature, see [Hot paths at opt-level z](#hot-paths-at-opt-level-z) |

Those are features of `shrink_wrap`, where a feature would change bytes. One level up, `ww_client_server` has two,
because they only remove [[request]] kinds and keep every byte: see the next section.

## Leaving request kinds out: `multi` and `streams` { #request-kinds-a-firmware-leaves-out-multi-and-streams }

`ww_client_server` (SRV-60) has two cargo features, both on with `std` and off in a firmware that depends on it with
`default-features = false`:

- `multi`: `RequestKind::MultiCall`, `MultiRead`, `MultiWrite`, with `MultiIndex` and `MultiArgs`. A [[server]] generated
  with `multi_req = true` needs it ([Multi requests](../api/multi_requests.md)).
- `streams`: counted and [[reliable stream|reliable streams]] and [[credit sink|credit sinks]]. That is
  `RequestKind::SinkWrite`, `EventKind::StreamItem` and the `Ack` / `Resend` / `Query` [[sideband]], with their
  cursors, codecs and 64-bit positions. `ww_stream` has a `streams` feature for its side (tx, rx, [[sink]], codec).
  Plain [[stream|streams]], `StreamOpen`, [[observe]] and [[introspection]] stay in every build ([Stream delivery](../nomicon/stream_loss.md)).

Every server decodes `Request` with one generated function, so before these features every firmware linked the
decoders of all [[request]] kinds, used or not. The enums write their [[discriminants]] out, so a build without a
feature numbers the rest the same. A left-out kind reads as `#[future_version] Unknown(d)`: the derive treats a
`#[cfg]`'d-out variant as unknown (see
[`#[cfg(..)]` on enum variants](derive_reference.md#cfg-on-enum-variants)). The generated server answers it with
`OperationNotSupported` at site `err_seq::REQUEST_KIND_UNKNOWN` (61). A sideband message that is `Unknown` gets the
same answer at the stream's `KIND_NOT_TAKEN`.

A server generated with `multi_req = true` or with a counted or reliable stream or credit sink stops with a
`compile_error!` that names the feature to turn on. `tests/conformance` has the bytes of such requests (the
`client_server.request.multi_read` case is the same bytes as before) and `tests/lean_server` checks that a server
built without the features refuses them.

The numbers below come from sync servers, with master `7a525390e` as the before.

Flash, the whole image (vector table, text, rodata and data), Cortex-M0+ (`thumbv6m-none-eabi`),
`just flash-budget --modes sync`, bytes:

| server | `fw-z` before | after | change | `fw-3` before | after | change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| floor, one method | 14238 | 12586 | −1652 (−11.6 %) | 19810 | 16874 | −2936 (−14.8 %) |
| 8 resources, two of each kind (`BaseOnly`) | 17026 | 15266 | −1760 | 22702 | 20434 | −2268 |
| 4 observed properties | 29074 | 27658 | −1416 | 40574 | 38362 | −2212 |

What each [[resource]] adds stays about the same (at `fw-z` a call 52 → 55 B, a [[property]] 112 → 107 B, a stream
165 → 148 B). On the Cortex-M7 (`thumbv7em-none-eabihf`), the `stm32h725ig-dispatch-cycles` firmware of
`usb_stm32h725ig` is 27796 → 26148 B (−1648) in its release profile (fat LTO, `opt-level = "z"`) and 35920 → 33572 B
(−2348) at `opt-level = 3`.

`just flash-attribute` at `fw-z` shows where the floor's bytes went:

- the `MultiIndex` decoder (216 B) and the `MultiArgs` decoder (154 B);
- about 60 B of branches for `Result` replies inside a multi reply;
- the `StreamSideband` decoder (244 B, 36 B after) with two `UVlq64` readers (102 and 88 B, one of 28 B after);
- `StreamCursor` (46 B) and `StreamCodecs` (24 B).

The code under the [[dispatcher]] went from 1932 to 1314 B, all code from 12306 to 10740 B.

Instructions per request, Cortex-M3 under QEMU (`lm3s6965evb`, `qemu_icount`), `just dispatch-budget`, warm:

| request | `fw-z` before | after | `fw-3` before | after |
| --- | ---: | ---: | ---: | ---: |
| call, no arguments | 2301 | 2019 | 1398 | 1389 |
| call with an argument and an output | 2727 | 2446 | 1703 | 1699 |
| property read | 2258 | 1980 | 1382 | 1375 |
| property write | 2404 | 2122 | 1483 | 1473 |
| stream open | 3326 | 3039 | 1981 | 1973 |
| stream close | 2247 | 1954 | 1375 | 1364 |
| bad path | 2713 | 2433 | 1721 | 1717 |
| a kind the resource doesn't take | 2489 | 2213 | 1556 | 1555 |

Cycles per request, STM32H725 (Cortex-M7 at 540 MHz, I- and D-cache on), DWT `CYCCNT`, `just dispatch-budget
--cycles`, the smallest of three warm runs:

| request | `opt-level = "z"` before | after | `opt-level = 3` before | after |
| --- | ---: | ---: | ---: | ---: |
| call, no arguments | 3064 | 2827 | 1820 | 1794 |
| call with an argument and an output | 3769 | 3516 | 2330 | 2317 |
| property read | 3039 | 2790 | 1817 | 1785 |
| property write | 3242 | 3001 | 1936 | 1903 |
| stream open | 4384 | 4119 | 2605 | 2573 |
| stream close | 2948 | 2692 | 1831 | 1822 |
| bad path | 3650 | 3412 | 2269 | 2249 |
| a kind the resource doesn't take | 3373 | 3119 | 2115 | 2094 |

At `opt-level = "z"` a request costs about 12 % fewer instructions and 8 % fewer cycles. The decoder of `Request`
is one function that the size build doesn't split, and it got smaller and simpler. At `opt-level = 3` it is under
1 % either way. The replies are the same bytes, with the same hashes, before and after.

Observe stays in every build. A server that observes nothing already links little of it: `Observe { cfg }` is a
`RefBox`, and only code that reads it decodes it (SRV-54). A trial build compiled it out with the same settings. That
saved 96 B at the floor and 100 B with `BaseOnly` at `fw-z` (272 and 192 B at `fw-3`), under 1 %. Most firmware
observes something anyway.

## Where to go next

- [What is left](code_size_left.md): the headroom still on the table for the 8 KB softcore, in order of what
  it would bring.
