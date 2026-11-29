---
level: nomicon
---

# Where the bytes went

The largest symbols of `busgen` (evolvable) on RV32IC before the changes, 11100 bytes of `.text`:

| bytes | symbol | what |
| ---: | --- | --- |
| 6958 | `_start` | everything inlined into the caller: `Request` decode, the handler, `Reply` encode |
| 506 | `BufWriter::encode_len_fifo` | the lengths at the end of the buffer, `u16` slots turned into nibbles |
| 338 | `compiler_builtins::mem::memcpy` | moves of the request and reply values, and every `write_u16` / `write_u32` |
| 326 | `BufReader::read::<Wave>` | a nested evolvable struct of 8 fields |
| 270 | `BufReader::read::<UartFormat>` | 6 fields |
| 238 | `BufWriter::write::<RxFrame>` | 2 fields, with the size slot of an `Unsized` type |
| 156 | `BufReader::read_rev_len` | |
| 138 + 132 | `BufReader::read::<RefVec<Wave>>`, `<RefVec<u16>>` | one pass over the list to find its end |
| 138 | `BufWriter::write_nib` | |
| 132 + 32 + 8 | `u32_div_rem`, `u32_normalization_shift`, `__udivsi3` | one division by 3, see below |
| 124 + 76 | `RefVecIter<Wave>::next`, `RefVecIter<u16>::next` | |
| 122 | `BufWriter::write_rev_len` | |
| 118, 118, 114 | `BufReader::split`, `read_bool`, `read_raw_slice` | |
| 108, 98 | `BufWriter::write_bool`, `write_raw_slice` | |
| 92, 88, 78 | `BufReader::read_u32`, `read_u8`, `read_u16` | three copies of the same bounds checks |
| 82, 64 | `BufWriter::align_nibble`, `align_byte` | |

By kind:

| part | bytes | notes |
| --- | ---: | --- |
| `BufReader` primitives | 810 | |
| `BufWriter` primitives | 1260 | 850 of them only for the length FIFO |
| compiler builtins | 560 | `memcpy` 346, division 180, multiplication 32 |
| generic code per type, not inlined | 1300 | `read::<T>`, `write::<T>`, `RefVec<T>`, `RefVecIter<T>` |
| `_start` | 6960 | the hand-written codec has 4400 here |

So 2.6 KB did not depend on the types at all, where the hand-written codec has 1.15 KB outside `_start` (`memcpy`
included). The code that does depend on the types, the generic instances and `_start`, was 8.3 KB against 4.4 KB
by hand.

**Per field.** A derived `des_shrink_wrap` is a run of `let x = rd.read_u32()?;`. On RV32IC that was 22 to 26
bytes per field: `Result<u32, Error>` came back through memory, because `Error` had variants with a payload, so
every call passed a pointer to a stack slot, loaded the tag, compared it, loaded the value, and had an error exit
of its own (store the error, jump). The hand-written reader returns the value in a register and has no error
exits: 6 to 10 bytes per field. `Request` has about 80 fields and `Reply` about 40.

**The length FIFO.** Lengths of lists, strings and nested `Unsized` values are collected as `u16` slots at the end
of the buffer and turned into nibbles by `finish()`. `encode_len_fifo`, `write_nib`, `align_nibble`,
`write_rev_len` and the nibble counting are 850 bytes on the encode side, `read_rev_len` 156 on the decode side.
`finish()` was always called, so an encoder paid for this even when its types had no lengths: `rw_ser` (four
integer writes) was 1806 bytes. Steps 4 and 5 below are about this.

**A division.** `UNib32::len_nibbles` was `(32 - leading_zeros).div_ceil(3)`. RV32I has neither a divider nor a
count-leading-zeros instruction, so this one line linked 172 bytes of division and a software `clz`: 430 bytes in
every image that encodes (`rw_ser` 1806 → 1378 with a three line loop instead).

**Evolvable nesting.** Every use of an `Unsized` type inside another is a size slot, a `split()` and an encode of
the slots the value used. `busgen` has ten such uses (three types, used in lists, in an `Option` and directly):
`final` is 0.9 to 1.0 KB smaller, and the messages are shorter too. This is the only saving that
changes the wire format, and it is chosen per type, as before.

**Lists.** `RefVec<T>` is decoded twice: once when its parent is decoded, to find where the list ends, and again
when it is walked. Each `T` costs a `read::<RefVec<T>>` (130 to 140 bytes) and a `RefVecIter<T>::next` (75 to 125
bytes). Encoding a `RefVec<T>` also contains the decoder of `T`, for its `Buf` variant (a list taken from another
buffer); the optimizer removes it only when it can prove the list is a slice.

**Decode only, encode only.** Nothing to switch off: the linker keeps what is called. `busgen_de` is 6.0 KB,
`busgen_ser` 3.7 KB, and neither contains the other's primitives.

**Bounds checks and panics.** With `panic = "immediate-abort"` no panic code or message is left, a failed check is
one `unimp`. The checks themselves stay: `BufReader` and `BufWriter` compare against their own limits and then index
a slice, which checks again. It is 4 to 8 bytes per access and was three times in three functions for
`read_u8` / `read_u16` / `read_u32`.

**Cortex-M0.** The same picture with smaller numbers: `_start` 4864 of 7292 bytes after the changes, `memcpy`
316, `encode_len_fifo` 174. Thumb has no linker relaxation to forget, and a call is 4 bytes.

## What was changed

All five keep the wire format: every byte-level test of the workspace passes unchanged.

| step | `busgen` evolvable | `busgen` final | `rw_ser` | `struct_de` |
| --- | ---: | ---: | ---: | ---: |
| before | 11308 | 10320 | 1806 | 638 |
| 1. no division in `UNib32::len_nibbles` | 10872 | 9870 | 1378 | 638 |
| 2. `Error` without payloads, shared integer read / write | 10184 | 9076 | 984 | 532 |
| 3. latched errors for plain fields | 9170 | 8232 | 996 | 554 |
| 4. no FIFO code for types without lengths | 9170 | 8232 | 466 | 554 |
| 5. smaller length FIFO | 9000 | 8062 | 462 | 554 |

(RV32IC, bytes. The other targets move the same way, see [Results](code_size.md#results).)

1. **`UNib32::len_nibbles` is a shift loop.** No division routine, no software `clz`.
2. **`Error` has no payloads and is `#[repr(u32)]`**, and `read_u8` / `read_u16` / `read_u32` / `read_i16` /
   `read_i32` / `read_f32` are one function taking a length (`write_*` likewise, `read_bool` through one bit
   reader). `Result<u32, Error>` is now two registers, `Result<(), Error>` one with `Ok` as zero, and the bounds
   checks exist once. Writing an integer no longer calls `memcpy`. The 8- and 16-byte numbers (`u64`, `i64`,
   `f64`, `u128`, `i128`) are a store of their width too, not a `copy_from_slice`: LLVM stops inlining that once a
   firmware has enough call sites of it, and at `opt-level = "z"` a `u64` field then cost 52 more instructions on a
   Cortex-M3. **Breaking**: `Error::OutOfBoundsWriteUN`,
   `OutOfBoundsReadUN` and `OutOfBoundsSplit` lost their `UNib32` payload (the bit count or length asked for).
   An `Error` of one byte was tried first and gained nothing: `Result<u32, Error>` stays in memory then.
3. **Latched errors.** `BufReader` and `BufWriter` have `read_*_latch` / `write_*_latch` methods for `bool` and the
   integers up to 32 bits: no `Result`, an error is kept in the reader or writer and the read gives 0.
   `rd.latched()` / `wr.latched()` return the first error and clear it; `BufWriter::finish()` returns it too.
   `#[derive_shrink_wrap]` uses them for plain fields, `Option` / `Result` flags and `u8` / `u16` / `u32`
   discriminants, and checks once per struct or enum (and before a `TailSize` slot). A field is then a call and a
   move: 12 to 14 bytes on RV32IC, 6 to 8 with relaxation. Fields with `#[default = ..]`, lists, strings and nested types are
   read as before, so evolution is untouched. The price: `BufReader` is 24 bytes instead of 20 (so is every
   `RefVec`), and the smallest cases grow by 10 to 30 bytes.

   The rule for hand-written code that uses the `_latch` methods: don't use a value before `latched()` returned
   `Ok`, in particular not as a loop bound.
4. **No FIFO code for types without lengths** (SW-36). `SerializeShrinkWrap` has an associated constant
   `PUSHES_LEN`: whether `ser_shrink_wrap` can leave a length for `finish()` to encode. `to_ww_bytes` ends with
   `wr.finish_for::<Self>()`, which is `finish()` when it is `true` and `finish_no_lens()` (latched error, align
   to a byte, done) when it is `false`. The choice is made at compile time, so `encode_len_fifo`, `write_nib` and
   the rest are not linked: 510 to 530 bytes less on RV32IC for `rw_ser`, `struct_ser`, `enum_ser` and
   `option_ser`, about 750 on RV32I, 400 to 440 on Cortex-M0.

   The default is `true` for everything that is not `Sized`, so a hand-written impl stays correct without knowing
   about it. `#[derive_shrink_wrap]` computes it from the fields: `false` only when no field is a string, a list, a
   `RefBox`, a nested `Unsized` type (its size slot is a length) or a user type that pushes one itself (asked
   through its own constant, also inside `Option`, `Result`, arrays and tuples). Evolvable (`Unsized`) root types
   made of plain fields qualify, they need no `sized`. A type that says `false` and pushes a length anyway panics
   in a debug build and gets `Error::LenFifoNotEmpty` in a release one, never a message without its lengths.

   Code that calls `ser_shrink_wrap` and `finish()` itself gets the same with `wr.finish_for::<T>()`, where `T` is
   the type of everything written into that writer.
5. **A smaller length FIFO** (SW-36), for the types that do have lengths. `write_nib` aligns and writes in one
   step (140 → 130 bytes on RV32IC) and `encode_len_fifo` no longer needs `align_nibble`
   (82 bytes, not linked any more); the nibbles are counted in one pass over a slice, as a parity, and written by
   a loop that does not ask for the length of each number first (276 → 214 bytes; 216 → 174 on Cortex-M0).
   `vec_ser` 1378 → 1142, `busgen` 9170 → 9000.

   Fixed on the way: aligning to a nibble from the last three bits of a byte (`align_nibble()`, `write_nib()`, a
   length after 5 to 7 bits) left those bits as they were in the buffer instead of zero. A reader skips them, so
   nothing on the other end changes, but the bytes depended on what the buffer held before.

## Lists of plain numbers: time for bytes

Done after the five steps (SW-37), and the one change here that makes the code larger. Decoding a `RefVec<T>`
reads every element once just to find where the list ends. For `u8`..`u128`, `i8`..`i128`, `f32` and `f64` that
is now one bounds check: reading such a value is "align to a byte, take N bytes" and nothing else, so `count`
reads succeed exactly when one read of `count * N` bytes does. A list that is too short, or a count whose size
overflows, still goes through the pass, so the error and the reader state are the ones it always gave. The wire
format does not change.

| | `RefVec<u8>` of 16 | of 256 | of 4096 |
| --- | ---: | ---: | ---: |
| decode pass | 43 ns | 631 ns | 10254 ns |
| one bounds check | 5 ns | 5 ns | 6 ns |

(`from_ww_bytes` on an x86-64 host, for the proportion. On a small CPU the pass is a call of `read_le32`, about 30
instructions, per element; on a bit-serial softcore each of them takes 32 clock cycles or more.)

It was expected to save code as well, and does not. Since step 2 the pass over a list of integers is a loop of
about 22 bytes around the shared `read_le32`, nothing like the 130 byte `read::<RefVec<u16>>` of the first
profile. The check comes on top of it (the pass stays for the error case), and `read_raw_slice` is no longer
inlined into its only caller:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `vec_de` | | 908 → 1004 | 592 → 652 | 548 → 596 | 536 → 582 |
| `busgen_de` | evolvable | 8468 → 8604 | 6040 → 6126 | 5442 → 5504 | 5044 → 5112 |
| `busgen_de` | final | 7588 → 7708 | 5452 → 5524 | 4920 → 4982 | 4496 → 4556 |
| `busgen` | evolvable | 12532 → 12664 | 9000 → 9086 | 8114 → 8180 | 7320 → 7384 |
| `busgen` | final | 11148 → 11268 | 8062 → 8134 | 7296 → 7356 | 6512 → 6576 |

Every other case is unchanged, to the byte: the choice is a constant per element type
(`DeserializeShrinkWrap::PLAIN_BYTES`, hidden, `None` by default), so a list of anything else compiles to the pass
alone. Two other shapes were measured and were larger: one shared function that computes the end and the reader
state after a failure (`vec_de` 714, `busgen` 9082 on RV32IC), and the same on top of `read_raw_slice` (670, 9114).

Only these twelve types, on purpose. `ElementSize::Sized { size_bits }` is not used to skip other elements:

- It is the size of the value without alignment padding, so it is not the stride of an element:
  `struct { a: bool, b: u8 }` is 9 bits and takes 2 bytes. `bool`, `u1`..`uN` and `Nibble` are bit-packed, their
  elements share bytes with each other and the last one with the lengths read from the back.
- The pass is also where an element is validated: an enum's discriminant, a string's UTF-8, a nested length.
  Without it those errors would move from decode time to the iteration, where code written against today's
  behaviour does not expect them.

`shrink_wrap/tests/ref_vec_skip.rs` holds the two against each other, result and whole reader state: every type,
empty to long lists, every truncation, counts up to `u32::MAX`, lists that start in the middle of a byte or end
where the lengths begin, inside a struct with every byte damaged in turn, and 40 000 random buffers read from
random reader states. `just fuzz-shrink-wrap-ref-vec` does the same under libFuzzer.

## Latched bit fields

Done after SW-37 (SW-38). `U1`..`U64` and `I2`..`I64` fields are read like the integers of step 3: no error check
each, one `rd.latched()?` per type. The derive cannot tell `U4` from a nested struct by its name, so the type says
so itself: their `DeserializeShrinkWrap::des_shrink_wrap_latch` (hidden, `read` by default) calls
`BufReader::read_un32_latch` / `read_un64_latch`, which are `read_un32` / `read_un64` with the error kept, and the
derive reads every field of a user type through it. The wire format does not change.

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `bits_de` | | 1364 → 1276 | 886 → 846 | 786 → 746 | 700 → 666 |

Every other case is unchanged, to the byte: none of them has such a field.

As first landed, this was limited to types whose every field is latched: since step 3 a type that mixed latched
fields with lists or nested types could report a later error instead of the first one, and the `U`/`I` fields
were not to join that. The mixed types were fixed right after (SW-41, [Fixed on the way](#fixed-on-the-way)), and
the limit went with it.

**Not latched: `Nibble`, `u64` / `i64` / `f64`, `u128` / `i128`, the varints.** Tried, and one field of a kind costs
more than it saves: the read is a function of its own then, where with `?` it was inlined into its only caller. A
struct of five `U`/`I` fields, a `bool`, a `Nibble`, a `UNib32` and a `u64` (every field latched, before the
rule above):

| latched | rv32i | rv32ic | thumbv6m |
| --- | ---: | ---: | ---: |
| nothing (before) | 1628 | 1086 | 900 |
| `U`/`I` | 1580 | 1060 | 872 |
| `U`/`I`, `Nibble`, `u64`, `UNib32` | 1628 | 1090 | 908 |
| the same with three more `Nibble`, `UNib32` and `u64`: nothing | 2232 | 1452 | 1204 |
| `U`/`I` | 2172 | 1424 | 1180 |
| `U`/`I`, `Nibble`, `u64`, `UNib32` | 2036 | 1358 | 1100 |

From about two fields of a kind it would pay.

Discriminants other than `u8` / `u16` / `u32` (`Nibble`, `u1`..`u31`, `UNib32`) and `TailSize` slots are read with
`?` as before: the code decides with them before `latched()` is checked. (`u8` / `u16` / `u32` discriminants and
`Option` / `Result` flags have been latched since step 3: a failed one reads as 0 / `false`, i.e. variant 0 or
`None` / `Err`, and since SW-41 the kept error is what the type returns in every case.)

`shrink_wrap/tests/latched_reads.rs` holds each of the 126 types against its read with a `Result` (value, error,
whole reader state, from every bit offset and from 20 000 random reader states, an earlier kept error stays
first) and derived structs and enums against the same fields read one by one with `?`; six hand-made mutants
(a wrong value after an error, an overwritten, lost or wrong error, a wrong value, no sign extension) each fail it. `just fuzz-shrink-wrap-latched` does the same under libFuzzer.

### Transparent fields

DER-20. A [`transparent`](derive_reference.md#transparent) wrapper (`exact_units::Fixed<Second, Micro, u32>`, a
`Count(u32)`) as a field of a derived type takes the path of its plain field on both sides. The read side had it
through `des_shrink_wrap_latch`; the write side gets the same: a hidden `SerializeShrinkWrap::ser_shrink_wrap_latch`
(`ser_shrink_wrap` by default, `ser_shrink_wrap_owned_latch` for owned types), called through
`BufWriter::write_field` for every user-type field. `bool`, `u8`..`u32`, `i8`..`i32` and `f32` override both sides with
their `_latch` methods, and a `transparent` struct forwards both to its field. One with `validate` (the bounds of a `Fixed`)
checks the value after the latched read and keeps a failure for `rd.latched()?` (`BufReader::refuse_latch`, an
earlier error stays first), so `Fixed<.., Unbounded>`, whose check is `true`, is the plain field's code. Before it, such a
field went through the wrapper's own `ser_shrink_wrap` with an error check per field: TEST-27's ELF comparison found
+2 to 15 instructions and +4 to 42 bytes per struct encode or decode on Cortex-M0, M4F and M33. After it the same
comparison (`just units-elf`, a struct of `Fixed<Second, Micro, u64>`, `Fixed<Hertz, One, u32>` and
`Fixed<Ratio, One, u16>` against `u64`, `u32`, `u16`) is identical in instructions and bytes on all three at
`opt-level = "z"` and on M0 at `3`; at `3` the M4F / M33 encode has the same 80 instructions and 224 bytes and
differs only in register allocation. Cycles on silicon are not measured yet. The bytes and the
errors are the same; `tests/transparent.rs` (`fields_are_latched_like_the_plain_field`, `validated_fields_are_latched`) checks both against the
plain struct, `tests/latched_reads.rs` and the `shrink_wrap_latched` fuzz target hold the plain types' latched
writes against their checked ones.

## Fixed on the way

**Bit reads and the lengths in the last byte** (SW-40). The last byte of a message can hold forward data in its
high nibble and the first length nibble in its low one. `read_un32` / `read_un64` read to the end of that byte
(with 4 bits left, `read_un8(6)` returned 2 bits of the length), and a length was read from a nibble the forward
side had read past. Both are errors now, for malformed input only. In bytes: the bit loop is shorter, the reverse
read has one check more:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `vec_de` | | 1004 → 1040 | 652 → 664 | 596 → 608 | 582 → 622 |
| `bits_de` | | 1276 → 1168 | 846 → 774 | 746 → 686 | 666 → 622 |
| `busgen_de` | evolvable | 8604 → 8696 | 6126 → 6182 | 5504 → 5564 | 5112 → 5168 |
| `busgen_ser` | evolvable | 5284 → 5296 | 3650 → 3676 | 3256 → 3282 | 3224 → 3228 |
| `busgen` | evolvable | 12664 → 12756 | 9086 → 9142 | 8180 → 8244 | 7384 → 7440 |
| `busgen` | final | 11268 → 11360 | 8134 → 8190 | 7356 → 7416 | 6576 → 6632 |

(`busgen_ser` grows because encoding a `RefVec<RxFrame>` contains its decoder, see [Lists](#where-the-bytes-went).)

**The first error in types that mix latched and other fields** (SW-41). Since step 3, a type with latched plain
fields and fields read with `?` (a list, a string, a nested evolvable type, an `Option` of one) could return a
later error instead of the first: in a `u32` followed by a `RefVec<u8>`, decoded from 0 to 5 bytes, 11 of 24
cases gave `OutOfBoundsRev` or `OutOfBoundsReadU8` where reading field by field gives `OutOfBoundsReadRawSlice`. It
was an error in every case, but not the one it was before step 3. Now an error kept in the reader stops it: every
read with a `Result` returns that error, a `_latch` read gives 0, and no read moves; an enum without a variant 0
checks `latched()` before it reports an unknown discriminant (a discriminant read after an error is 0). So every
error exit of a derived decoder reports the first error, and nothing read after it decides anything.

Four forms were measured, RV32IC, bytes over the code before the fix:

| form | `struct_de` | `vec_de` | `busgen` evolvable | `busgen` final |
| --- | ---: | ---: | ---: | ---: |
| map the error that leaves a derived decoder to the kept one (`latch.take().unwrap_or(e)`, per type) | +26 | | +124 | |
| the check at the start of every read | +16 | +48 | +68 | +116 |
| the same, the reads with a `Result` only, the `_latch` ones go on | 0 | +34 | +30 | +90 |
| the check at the start of every read, the byte reads sharing one bounds check (chosen) | +48 | +28 | +20 | +20 |

The last one is the cheapest for a real decoder; the small cases pay for a function call the first one inlines.
All targets, with the chosen form:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `rw_de` | | 648 → 732 | 444 → 492 | 404 → 446 | 364 → 402 |
| `struct_de` | | 840 → 924 | 554 → 602 | 478 → 520 | 440 → 478 |
| `enum_de` | | 1004 → 1088 | 678 → 726 | 586 → 628 | 512 → 550 |
| `vec_de` | | 1040 → 1060 | 664 → 692 | 608 → 628 | 622 → 632 |
| `bits_de` | | 1168 → 1256 | 774 → 822 | 686 → 728 | 622 → 652 |
| `option_de` | | 980 → 1064 | 658 → 706 | 554 → 596 | 520 → 558 |
| `busgen_de` | evolvable | 8696 → 8736 | 6182 → 6202 | 5564 → 5596 | 5168 → 5196 |
| `busgen_ser` | evolvable | 5296 → 5348 | 3676 → 3718 | 3282 → 3324 | 3228 → 3296 |
| `busgen` | evolvable | 12756 → 12800 | 9142 → 9162 | 8244 → 8276 | 7440 → 7468 |
| `busgen` | final | 11360 → 11388 | 8190 → 8210 | 7416 → 7438 | 6632 → 6652 |

`shrink_wrap/tests/latched_errors.rs` holds a request enum with each of these shapes against the same fields read
one by one with `?`: the result (error included) and the reader of every truncation, every byte damaged in turn
and 20 000 random buffers; an enum without a variant 0 after a failed field. Removing any one of the checks makes
a test fail.

## Fixed-layout fast path

A type whose encoding is a fixed byte layout (SW-44, [derive](fixed_layout.md))
does not need `BufReader` or `BufWriter` at all: each field is a load or store at a constant offset. The cases
`header_de` / `header_ser` read and write `Header` (a `[u8; 4]`, two `u8`, a `u16`, four `u32` and a `u64`) through
the reader and writer, `fixed_de` / `fixed_ser` the same type with `from_fixed` / `to_fixed`. `bits_fixed_*` is the
bit-packed `Sample` of `bits_*` (SW-45: shifts and masks at constant bit offsets instead of the bit loop of the
reader and writer):

| case | rv32i | rv32ic | rv32ic-relax | thumbv6m | thumbv7em |
| --- | ---: | ---: | ---: | ---: | ---: |
| `header_de` | 884 | 566 | 484 | 484 | 410 |
| `fixed_de` | 580 | 406 | 354 | 228 | 120 |
| `header_ser` | 1408 | 1022 | 918 | 888 | 856 |
| `fixed_ser` | 788 | 612 | 548 | 462 | 452 |
| `bits_de` | 1256 | 822 | 728 | 652 | 650 |
| `bits_fixed_de` | 464 | 308 | 292 | 276 | 268 |
| `bits_ser` | 1740 | 1204 | 1098 | 1034 | 716 |
| `bits_fixed_ser` | 616 | 458 | 430 | 278 | 310 |

A third to a half less, and the gap grows with the number of types: the fast path has no shared runtime, each type
is its own straight-line code. The bytes left in `fixed_ser` are mostly `memcpy` (see [Build settings](code_size_hot_paths.md#build-settings)).

Since SW-53 every multi-byte number goes through `fixed_layout::Le` at the bytes of its field: on RISC-V (no
unaligned loads, so a `u32` is four byte loads and three shifts and ors, some 28 bytes) `ld` and `st` are one
function per type and a field is a call with a pointer, elsewhere they are inlined. That costs a type read or
written once: `fixed_de` / `fixed_ser` above grew from 378 / 498 bytes on RV32IC (the two functions per type are
more than the eight fields save). It pays as soon as fields are read and written in many places, as in a
firmware: `busgen_ht` 6004 → 5658 on RV32IC, busgen's own firmware 8.1 KB → 7.7 KB before its views. On a
Cortex-M0, which has no unaligned loads either, the inlined byte loads of 2-byte instructions take less than the
calls (`busgen_view` 3894 inlined, 4196 out of line), so it stays inline there. The bit fields' bytes are now
cleared once per head or struct instead of per field (`bits_fixed_ser` 698 → 458 on RV32IC, 560 → 278 on
Cortex-M0).
On a real format, chunky_mcu_updater's plan reader (header, signed descriptor, steps) takes 892 bytes on Cortex-M0 with
the fast path, 840 with its hand-written parser and 1854 through `BufReader` (its `just size-bench`).
Since chunky 0.9.0 its steps are a `head_tail` enum read through `Step::view` (a WRITE's data is a `List<u8>`, the
same wire bytes), and the reader is 734 bytes on Cortex-M0 and 912 on RV32IMC: below format 1's hand-written 840 /
1252 and below the fast path's 892 / 1086 (chunky_mcu_updater `FEATURES.md`, PROTO-3).

## Head and tail

`busgen_ht` is `busgen` with `head_tail` types (SW-46, [derive](head_tail.md)):
the plain structs `fixed_layout`, `Utx`, `I2c`, `I2cSlave`, `Request` and `Reply` `head_tail`, lists as
`head_tail::List`, the same handler. Every fixed field is a load at a constant offset, the lists, the string and
the `Option<Wave>` are taken from the tail by lengths already read from the head:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m | thumbv7em |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `busgen` | final | 11388 | 8210 | 7438 | 6652 | 6816 |
| `busgen_hand` | | 7824 | 5762 | 5152 | 4408 | 4318 |
| `busgen_ht` | | 7752 | 5658 | 5234 | 4590 | 3992 |
| `busgen_view` | | 6572 | 4988 | 4546 | 3894 | 3496 |

`busgen_view` is the same types and handler through views and the variant writers (SW-52): `Request::view(rx)`
checks the lengths and walks the tail, the handler reads each field at its offset when it uses it, and each reply
is written by `Reply::write_<variant>(tx, fields..)`, without making a `Request` or a `Reply` first. It is the
smallest of all: 13 % below the hand-written codec on RV32IC, 12 % on Cortex-M0, 19 % on Thumb-2. In busgen's real
firmware (fpga_tools BUS-12), where the handler also drives the engines, the views take 5608 bytes of `.text` for
the UART image and 5090 for the I2C one on RV32IC, against 4552 / 4716 hand-written: the hand-written firmware reads
a field as one small call and checks no length, the views check every length before the first field is used.

`busgen_ht` (values: `from_head_tail`, `to_head_tail`) is 2 % below the hand-written codec on RV32IC and 4 % above
on Cortex-M0, 31 % below the derived one; on Thumb-2 it is smaller. Unlike the hand-written one it checks every length (a short message is an error, not
zeros) and the UTF-8 of the string. Linker relaxation helps it less than the others: its calls are fewer, the code
is mostly inline loads. Two things were worth taking out of the runtime on the way: a checked multiplication for
the length of a list (on a Cortex-M0 its overflow check links a 200-byte division routine) and `chunks_exact_mut`
(divides by the chunk length); the list iterator walks a cursor instead of computing `i * len`. On the wire it is
a little smaller than busgen's own format too, since the bools of the head are bits.

## Replies of generated servers

Measured after SW-41, not changed. The code `ww_codegen!` generates for a server ends every message with
`finish()`: the request's reply, a stream's data, a deferred return, an error. All but one of them write a
`ww_client_server::Event`, and `Event` pushes lengths whatever it holds (`PUSHES_LEN` is `true`: its `ErrorKind` is
evolvable and has a size slot, `StreamData` has a `RefVec` path), so for them `finish_for` *is* `finish`. The one
that is not is the return value of a method, serialized alone into a scratch buffer before it goes into the event
as `TailBytes`. `reply` (`just size-bench-reply` in wire_weaver) is that code, and with `--fw-features finish_for` the same with `finish_for::<Wave>()` for
the return value:

| return value ends with | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | ---: | ---: | ---: | ---: |
| `finish()` (as generated) | 5120 | 3632 | 3236 | 3144 |
| `finish_for::<Wave>()` | 5144 (+24) | 3646 (+14) | 3250 (+14) | 3160 (+16) |

The same for both flavors (a root `Wave` pushes no length either way). `Event::ser_shrink_wrap` is one function
for every variant of the event, so `encode_len_fifo`, `write_rev_len` and `write_nib` are linked in any firmware
with a generated server, even one whose methods all return plain values; `finish_for` at the return value only adds
`finish_no_lens` next to `finish`. The generated code keeps `finish()`. For the length FIFO to drop out of a
server, `Event` itself would have to lose its lengths: a `final_structure`/`sized` event, which is a wire change of
`ww_client_server`.

## Nesting depth

The [nesting depth limit](wire_format.md#nesting-depth) is a check in `split()`, one copy, and at every
`read::<T>()` of a `final_structure` type in place (`Vec`, `RefVec`, `Option`, a `final_structure` user type): a
compare with zero, a store before and one after. The counter itself fits in the padding of `BufReader`, which keeps
its size. Before and after, the cases that changed by more than 4 bytes:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m | thumbv7em |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `header_de` | | 884 → 900 | 566 → 582 | 484 → 496 | 484 → 488 | 410 → 414 |
| `vec_de` | | 1060 → 1092 | 692 → 724 | 628 → 660 | 632 → 648 | 580 → 620 |
| `option_de` | | 1064 → 1072 | 706 → 712 | 596 → 602 | 558 → 558 | 560 → 560 |
| `busgen_de` | evolvable | 8800 → 8924 | 6238 → 6340 | 5628 → 5718 | 5168 → 5176 | 4932 → 5028 |
| `busgen_de` | final | 7828 → 7996 | 5600 → 5660 | 5058 → 5116 | 4636 → 4756 | 4320 → 4400 |
| `busgen_ser` | evolvable | 5372 → 5432 | 3734 → 3762 | 3338 → 3370 | 3288 → 3336 | 3394 → 3350 |
| `busgen` | evolvable | 12816 → 12928 | 9166 → 9246 | 8286 → 8362 | 7420 → 7488 | 7576 → 7668 |
| `busgen` | final | 11388 → 11572 | 8210 → 8396 | 7438 → 7616 | 6652 → 6804 | 6816 → 6908 |
| `reply` | | 7140 → 7140 | 5178 → 5180 | 4534 → 4536 | 4202 → 4230 | 3862 → 3866 |

About 1 to 2.5 % of a whole codec. `busgen` final is 6804 on thumbv6m and 8396 on RV32IC with the saved depth stored
back after the read; a decrement before and an increment after is 6768 and 8408, the check in one shared function
called at every such read 6816 and 8408. There is no switch to turn the limit off: decoding a recursive type from
untrusted data without it overflows the stack.

## Larger MCUs: Cortex-M4F / M7

The `thumbv7em` column is there to see whether Thumb-2 changes the picture. It does not: with the same profile the
images are about as large as on Cortex-M0, and the changes above saved about as much. Before them (`925a29b1`) and
now:

| case | types | thumbv6m before | thumbv6m now | thumbv7em before | thumbv7em now |
| --- | --- | ---: | ---: | ---: | ---: |
| rw_ser | | 1460 | 384 | 1224 | 412 |
| struct_ser | evolvable | 1596 | 830 | 916 | 516 |
| enum_ser | evolvable | 1606 | 864 | 1374 | 572 |
| vec_ser | evolvable | 1472 | 1030 | 844 | 684 |
| option_ser | evolvable | 1710 | 888 | 1414 | 608 |
| busgen_de | evolvable | 6316 | 5196 | 6356 | 4836 |
| busgen_ser | evolvable | 4054 | 3296 | 3902 | 3386 |
| busgen | evolvable | 9302 | 7468 | 9058 | 7612 |
| busgen | final | 8370 | 6652 | 8426 | 6816 |
| busgen_hand | | 4408 | 4408 | 4318 | 4318 |

The small serializers are 30 to 40 % smaller on Thumb-2 than on Cortex-M0, the whole codec is not (7.6 against
7.5 KB): 16 % smaller than before on Thumb-2, 20 % on Cortex-M0. In a real firmware the share is what makes the
difference small: `examples_mcu/usb_stm32h725ig`'s `all_gpio` (embassy, USB, defmt; 66 KB of flash) went from
67412 to 66172 bytes, 1.8 %.

## Where to go next

- [Hot paths and build settings](code_size_hot_paths.md): what the build itself is worth, beyond any of these
  changes, and the two cargo features that let a firmware leave request kinds out.
