---
level: nomicon
---

# Where the bytes went

The table lists the largest symbols of `busgen` ([[evolvable]] types) on RV32IC before the changes. They come from
11100 bytes of `.text` in all:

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

The same bytes, grouped by kind:

| part | bytes | notes |
| --- | ---: | --- |
| `BufReader` primitives | 810 | |
| `BufWriter` primitives | 1260 | 850 of them only for the FIFO of lengths |
| compiler builtins | 560 | `memcpy` 346, division 180, multiplication 32 |
| generic code per type, not inlined | 1300 | `read::<T>`, `write::<T>`, `RefVec<T>`, `RefVecIter<T>` |
| `_start` | 6960 | the hand-written codec has 4400 here |

So 2.6 KB did not depend on the types at all, where the hand-written codec has 1.15 KB outside `_start` (`memcpy`
included). The code that does depend on the types, the generic instances and `_start`, was 8.3 KB against 4.4 KB
by hand.

### The cost per field

A derived `des_shrink_wrap` is a run of `let x = rd.read_u32()?;`. On RV32IC that was 22 to 26 bytes per field.
`Request` has about 80 fields and `Reply` about 40.

`Result<u32, Error>` came back through memory, because `Error` had variants with a payload. So every call passed a
pointer to a stack slot, loaded the tag, compared it and loaded the value. Every call also had an error exit of its
own: store the error, jump. The hand-written reader returns the value in a register and has no error exits, which
takes 6 to 10 bytes per field.

### The FIFO of lengths

The encoder collects the lengths of lists, strings and nested `Unsized` values as `u16` slots at the end of the
buffer. `finish()` then turns them into nibbles. `encode_len_fifo`, `write_nib`, `align_nibble`, `write_rev_len` and
the nibble counting are 850 bytes on the encode side, and `read_rev_len` is 156 on the decode side.

Every encoder called `finish()`, so it paid for this even when its types had no lengths. `rw_ser` (four integer
writes) was 1806 bytes. Steps 4 and 5 below address this.

### A division in `UNib32::len_nibbles`

`UNib32::len_nibbles` was `(32 - leading_zeros).div_ceil(3)`. RV32I has neither a divider nor a count-leading-zeros
instruction. So this one line linked 172 bytes of division and a software `clz`, 430 bytes in every image that
encodes. A three-line loop instead brought `rw_ser` from 1806 to 1378 bytes.

### Nested evolvable types

Every use of an `Unsized` type inside another costs a size slot, a `split()` and an encode of the slots the value
used. `busgen` has ten such uses: three types, used in lists, in an `Option` and directly. With `final` the image is
0.9 to 1.0 KB smaller, and the messages are shorter too. This is the only saving that changes the
[[wire format]], and each type chooses it for itself, as before.

### Lists decoded twice

The decoder reads a `RefVec<T>` twice: when it decodes the parent, to find where the list ends, and again when the
code walks it. Each `T` costs a `read::<RefVec<T>>` (130 to 140 bytes) and a `RefVecIter<T>::next` (75 to 125
bytes).

Encoding a `RefVec<T>` contained the decoder of `T` too, for a list that was read from another buffer. A list that was
read now carries a pointer to its decoder instead (SW-94), so a firmware that only serves lists links none. In bytes on
`thumbv6m`, for a list of structs with a recursive enum in them:

| case | what it does | before | after |
| --- | --- | ---: | ---: |
| `served_ser` | writes a list from flash | 5798 | 3114 |
| `served_de` | reads the list and walks it | 3584 | 3652 |
| `served_echo` | reads the list and writes it back | 6430 | 5786 |
| `boxed_de` | reads a value with a `RefBox`, never opens the box | 608 | 608 |

The pointer is four bytes of RAM in each `RefVec`. A list of plain numbers has no decoder to point at: its bytes are
copied. So are those of a `RefBox` that was read, which has a size of its own and starts at a byte. It holds no pointer,
because reading a `RefBox` doesn't decode it: a pointer would link a decoder that firmware which never opens the box
doesn't have.

### Decode only, encode only

There is nothing to switch off: the linker keeps only what the code calls. `busgen_de` is 6.0 KB and `busgen_ser`
3.7 KB, and neither contains the other's primitives.

### Bounds checks and panics

With `panic = "immediate-abort"` no panic code or message is left, and a failed check is one `unimp`. The checks
themselves stay. `BufReader` and `BufWriter` compare against their own limits and then index a slice, which checks
again. That is 4 to 8 bytes per access, and `read_u8`, `read_u16` and `read_u32` each had a copy of it.

### The same on Cortex-M0

Cortex-M0 shows the same picture with smaller numbers. After the changes `_start` is 4864 of 7292 bytes, `memcpy`
316 and `encode_len_fifo` 174. Thumb has no linker relaxation to forget, and a call is 4 bytes.

## What was changed

All five changes keep the [[wire format]]: every byte-level test of the workspace passes unchanged.

| step | `busgen` evolvable | `busgen` final | `rw_ser` | `struct_de` |
| --- | ---: | ---: | ---: | ---: |
| before | 11308 | 10320 | 1806 | 638 |
| 1. no division in `UNib32::len_nibbles` | 10872 | 9870 | 1378 | 638 |
| 2. `Error` without payloads, shared integer read / write | 10184 | 9076 | 984 | 532 |
| 3. latched errors for plain fields | 9170 | 8232 | 996 | 554 |
| 4. no FIFO code for types without lengths | 9170 | 8232 | 466 | 554 |
| 5. smaller FIFO of lengths | 9000 | 8062 | 462 | 554 |

The table is in bytes on RV32IC. The other targets move the same way; see [Results](code_size.md#results).

### 1. A shift loop in `len_nibbles`

`UNib32::len_nibbles` is a shift loop. It links no division routine and no software `clz`.

### 2. `Error` without payloads

`Error` has no payloads and is `#[repr(u32)]`. `read_u8`, `read_u16`, `read_u32`, `read_i16`, `read_i32` and
`read_f32` are one function taking a length. The `write_*` functions share one the same way, and `read_bool` goes
through one bit reader. `Result<u32, Error>` is now two registers, and `Result<(), Error>` one with `Ok` as zero. The
bounds checks exist once.

Writing an integer no longer calls `memcpy`. The 8- and 16-byte numbers (`u64`, `i64`, `f64`, `u128`, `i128`) are a
store of their width too, not a `copy_from_slice`. LLVM stops inlining `copy_from_slice` once a firmware has enough
call sites of it. At `opt-level = "z"` a `u64` field then cost 52 more instructions on a Cortex-M3.

**Breaking**: `Error::OutOfBoundsWriteUN`, `OutOfBoundsReadUN` and `OutOfBoundsSplit` lost their `UNib32` payload
(the bit count or length asked for). A one-byte `Error`, measured first, gains nothing: `Result<u32, Error>` stays in
memory then.

### 3. Latched errors

`BufReader` and `BufWriter` have `read_*_latch` and `write_*_latch` methods for `bool` and the integers up to 32
bits. They return no `Result`: the reader or writer keeps the error, and the read gives 0. The calls `rd.latched()`
and `wr.latched()` return the first error and clear it, and `BufWriter::finish()` returns it too.

`#[derive_shrink_wrap]` uses them for plain fields, `Option` and `Result` flags and `u8`, `u16` and `u32`
[[discriminants]]. It checks the kept error once per struct or enum, and before a `TailSize` slot. A field is then a
call and a move: 12 to 14 bytes on RV32IC, 6 to 8 with relaxation. Fields with `#[default = ..]`, lists, strings and
nested types use the checked reads as before, so evolution is untouched.

The price is a larger reader: `BufReader` is 24 bytes instead of 20, and so is every `RefVec`. The smallest cases
grow by 10 to 30 bytes.

If you write code by hand with the `_latch` methods, don't use a value before `latched()` returns `Ok`, in
particular not as a loop bound.

### 4. No FIFO code for types without lengths

`SerializeShrinkWrap` has an associated constant `PUSHES_LEN` (SW-36): whether `ser_shrink_wrap` can leave a length
for `finish()` to encode. `to_ww_bytes` ends with `wr.finish_for::<Self>()`. That is `finish()` when the constant is
`true`, and `finish_no_lens()` when it is `false`: check the latched error, align to a byte, done.

The compiler makes the choice, so the linker leaves out `encode_len_fifo`, `write_nib` and the rest. That saves 510
to 530 bytes on RV32IC for `rw_ser`, `struct_ser`, `enum_ser` and `option_ser`, about 750 on RV32I and 400 to 440 on
Cortex-M0.

The default is `true` for everything that is not `Sized`, so a hand-written implementation stays correct without
knowing about it. `#[derive_shrink_wrap]` computes the constant from the fields. It is `false` only when no field
pushes a length. Strings, lists, `RefBox` and nested `Unsized` types push one, since a size slot is a length. A user
type may push one itself, and the derive asks it through its own constant, also inside `Option`, `Result`, arrays and
tuples.

Root types that are [[evolvable]] (`Unsized`) and made of plain fields qualify; they need no `sized`. A type that says
`false` and pushes a length anyway panics in a debug build. In a release build it gets `Error::LenFifoNotEmpty`,
never a message without its lengths.

Code that calls `ser_shrink_wrap` and `finish()` itself gets the same with `wr.finish_for::<T>()`, where `T` is the
type of everything written into that writer.

### 5. A smaller FIFO of lengths

This step (SW-36) serves the types that do have lengths. `write_nib` aligns and writes in one step (140 → 130 bytes
on RV32IC). `encode_len_fifo` no longer needs `align_nibble`, so its 82 bytes drop out.

`encode_len_fifo` counts the nibbles in one pass over a slice, as a parity. A loop writes them without asking for the
length of each number first (276 → 214 bytes; 216 → 174 on Cortex-M0). The whole images shrink too: `vec_ser`
1378 → 1142, `busgen` 9170 → 9000.

This step also repairs a bug in aligning to a nibble from the last three bits of a byte. The bug was in
`align_nibble()`, in `write_nib()` and in a length after 5 to 7 bits. That alignment left those bits as the buffer
held them instead of zeroing them. A reader skips them, so nothing changes on the other end. But the bytes depended on
what the buffer held before.

## Lists of plain numbers: time for bytes

SW-37 builds on the five steps, and it is the one change on this page that makes the code larger. Decoding a
`RefVec<T>` reads every element once just to find where the list ends.

For `u8`..`u128`, `i8`..`i128`, `f32` and
`f64` that pass is now one bounds check. Reading such a value is "align to a byte, take N bytes" and nothing else. So
`count` reads succeed exactly when one read of `count * N` bytes does.

A list that is too short, or a count whose size overflows, still goes through the pass. So the error and the reader
state stay the ones the pass gives. The [[wire format]] does not change.

| | `RefVec<u8>` of 16 | of 256 | of 4096 |
| --- | ---: | ---: | ---: |
| decode pass | 43 ns | 631 ns | 10254 ns |
| one bounds check | 5 ns | 5 ns | 6 ns |

(`from_ww_bytes` on an x86-64 host, for the proportion. On a small CPU the pass calls `read_le32` per element, about
30 instructions each. On a bit-serial softcore each instruction takes 32 clock cycles or more.)

The check does not save code. Since step 2 the pass over a list of integers is a loop of about 22 bytes around the
shared `read_le32`. That is nothing like the 130-byte `read::<RefVec<u16>>` of the first profile. The check comes on
top of the loop, since the pass stays for the error case. Also, the compiler no longer inlines `read_raw_slice` into
its only caller:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `vec_de` | | 908 → 1004 | 592 → 652 | 548 → 596 | 536 → 582 |
| `busgen_de` | evolvable | 8468 → 8604 | 6040 → 6126 | 5442 → 5504 | 5044 → 5112 |
| `busgen_de` | final | 7588 → 7708 | 5452 → 5524 | 4920 → 4982 | 4496 → 4556 |
| `busgen` | evolvable | 12532 → 12664 | 9000 → 9086 | 8114 → 8180 | 7320 → 7384 |
| `busgen` | final | 11148 → 11268 | 8062 → 8134 | 7296 → 7356 | 6512 → 6576 |

Every other case is unchanged, to the byte. The choice is a constant per element type
(`DeserializeShrinkWrap::PLAIN_BYTES`, hidden, `None` by default), so a list of anything else compiles to the pass
alone. Two other shapes measured larger. One is a shared function that computes the end and the reader state after a
failure (`vec_de` 714, `busgen` 9082 on RV32IC). The other is the same on top of `read_raw_slice` (670, 9114).

The skip covers only these twelve types, on purpose. The decoder does not use `ElementSize::Sized { size_bits }` to
skip other elements, for two reasons:

- It is the size of the value without alignment padding, so it is not the stride of an element. For example,
  `struct { a: bool, b: u8 }` is 9 bits and takes 2 bytes. `bool`, `u1`..`uN` and `Nibble` are bit-packed. Their
  elements share bytes with each other, and the last one shares a byte with the lengths read from the back.
- The pass also validates each element: an enum's [[discriminant]], a string's UTF-8, a nested length. Without the
  pass those errors would move from decode time to the iteration, where code written against the current behaviour
  does not expect them.

`shrink_wrap/tests/ref_vec_skip.rs` holds the two against each other and compares the result and the whole reader
state. It covers every type, lists from empty to long, every truncation and counts up to `u32::MAX`. It also covers
lists that start in the middle of a byte or end where the lengths begin. It damages every byte of a struct around a
list in turn and reads 40 000 random buffers from random reader states. `just fuzz-shrink-wrap-ref-vec` does the
same under libFuzzer.

## Latched bit fields

SW-38 reads `U1`..`U64` and `I2`..`I64` fields like the integers of step 3: no error check per field, one
`rd.latched()?` per type. The derive cannot tell `U4` from a nested struct by its name, so the type says so itself.

Its `DeserializeShrinkWrap::des_shrink_wrap_latch` (hidden, `read` by default) calls `BufReader::read_un32_latch` or
`read_un64_latch`. These are `read_un32` and `read_un64` with the error kept. The derive reads every field of a user
type through `des_shrink_wrap_latch`.

The [[wire format]] does not change, and the image shrinks:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `bits_de` | | 1364 → 1276 | 886 → 846 | 786 → 746 | 700 → 666 |

Every other case is unchanged, to the byte: none of them has such a field.

Types that mix latched fields with lists or nested types latch their `U`/`I` fields too. That relies on the
first-error repair of SW-41 ([Fixed on the way](#fixed-on-the-way)). Without it, such a mixed type could report a
later error instead of the first one.

**Not latched: `Nibble`, `u64` / `i64` / `f64`, `u128` / `i128` and the varints.** For these, one field of a kind
costs more than it saves. The latched read becomes a function of its own, where the compiler inlined the read with `?`
into its only caller. The measurement used a struct of five `U`/`I` fields, a `bool`, a `Nibble`, a `UNib32` and a
`u64`, with every field latched:

| latched | rv32i | rv32ic | thumbv6m |
| --- | ---: | ---: | ---: |
| nothing (before) | 1628 | 1086 | 900 |
| `U`/`I` | 1580 | 1060 | 872 |
| `U`/`I`, `Nibble`, `u64`, `UNib32` | 1628 | 1090 | 908 |
| the same with three more `Nibble`, `UNib32` and `u64`: nothing | 2232 | 1452 | 1204 |
| `U`/`I` | 2172 | 1424 | 1180 |
| `U`/`I`, `Nibble`, `u64`, `UNib32` | 2036 | 1358 | 1100 |

Latching these kinds would pay from about two fields of a kind.

The derive reads other [[discriminants]] (`Nibble`, `u1`..`u31`, `UNib32`) and `TailSize` slots with `?`: the code
decides with them before it checks `latched()`. The `u8`, `u16` and `u32` discriminants and the `Option` and `Result`
flags are latched since step 3. A failed one reads as 0 or `false`, that is variant 0, `None` or `Err`. Since SW-41
the kept error is what the type returns in every case.

`shrink_wrap/tests/latched_reads.rs` holds each of the 126 types against its read with a `Result`. It compares the
value, the error and the whole reader state, from every bit offset and from 20 000 random reader states. An earlier
kept error must stay first. The test also holds derived structs and enums against the same fields read one by one
with `?`.

Six hand-made mutants each fail it: a wrong value after an error, an overwritten, lost or wrong error, a wrong value,
and no sign extension. `just fuzz-shrink-wrap-latched` does the same under libFuzzer.

### Transparent fields

A [`transparent`](derive_reference.md#transparent) wrapper is a type such as `exact_units::Fixed<Second, Micro, u32>`
or a `Count(u32)`. As a field of a derived type it takes the path of its plain field on both sides (DER-20). The read
side gets it through `des_shrink_wrap_latch`. The write side gets the same through a hidden
`SerializeShrinkWrap::ser_shrink_wrap_latch`. That is `ser_shrink_wrap` by default and `ser_shrink_wrap_owned_latch`
for [[owned]] types, and `BufWriter::write_field` calls it for every user-type field.

`bool`, `u8`..`u32`, `i8`..`i32` and `f32` override both sides with their `_latch` methods, and a `transparent` struct
forwards both to its field.

A wrapper with `validate` (the bounds of a `Fixed`) checks the value after the latched
read. It keeps a failure for `rd.latched()?` through `BufReader::refuse_latch`, and an earlier error stays first. So
`Fixed<.., Unbounded>`, whose check is `true`, compiles to the plain field's code.

Before this change such a field went through the wrapper's own `ser_shrink_wrap`, with an error check per field.
TEST-27's ELF comparison found +2 to 15 instructions and +4 to 42 bytes per struct encode or decode on Cortex-M0, M4F
and M33.

After the change the same comparison shows identical instructions and bytes on all three at `opt-level = "z"`, and on
M0 at `3`. The comparison is `just units-elf`. It sets a struct of `Fixed<Second, Micro, u64>`,
`Fixed<Hertz, One, u32>` and `Fixed<Ratio, One, u16>` against one of `u64`, `u32` and `u16`. At `3` the M4F and M33
encode has the same 80 instructions and 224 bytes and differs only in register allocation. No measurement of cycles
on silicon exists yet.

The bytes and the errors are the same. `tests/transparent.rs` checks both against the plain struct
(`fields_are_latched_like_the_plain_field`, `validated_fields_are_latched`). `tests/latched_reads.rs` and the
`shrink_wrap_latched` fuzz target hold the plain types' latched writes against their checked ones.

## Fixed on the way

**Bit reads and the lengths in the last byte** (SW-40). The last byte of a message can hold forward data in its
high nibble and the first length nibble in its low one. The bit reads `read_un32` and `read_un64` read to the end of
that byte, so with 4 bits left `read_un8(6)` returned 2 bits of the length. And the reverse side read a length from a
nibble the forward side had read past.

Both are errors now, for malformed input only. In bytes, the bit loop is shorter and the reverse read has one check
more:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | --- | ---: | ---: | ---: | ---: |
| `vec_de` | | 1004 → 1040 | 652 → 664 | 596 → 608 | 582 → 622 |
| `bits_de` | | 1276 → 1168 | 846 → 774 | 746 → 686 | 666 → 622 |
| `busgen_de` | evolvable | 8604 → 8696 | 6126 → 6182 | 5504 → 5564 | 5112 → 5168 |
| `busgen_ser` | evolvable | 5284 → 5296 | 3650 → 3676 | 3256 → 3282 | 3224 → 3228 |
| `busgen` | evolvable | 12664 → 12756 | 9086 → 9142 | 8180 → 8244 | 7384 → 7440 |
| `busgen` | final | 11268 → 11360 | 8134 → 8190 | 7356 → 7416 | 6576 → 6632 |

(`busgen_ser` grows because encoding a `RefVec<RxFrame>` contained its decoder at the time, see
[Lists decoded twice](#lists-decoded-twice).)

**The first error in types that mix latched and other fields** (SW-41). Since step 3, a type with latched plain
fields and fields read with `?` could return a later error instead of the first. Such fields are a list, a string, a
nested [[evolvable]] type or an `Option` of one. Take a `u32` followed by a `RefVec<u8>`, decoded from 0 to 5 bytes.
In 11 of 24 cases it gave `OutOfBoundsRev` or `OutOfBoundsReadU8`, where reading field by field gives
`OutOfBoundsReadRawSlice`.

It was an error in every case, but not the one it was before step 3. Now an error kept in the reader stops it. Every
read with a `Result` returns that error, a `_latch` read gives 0, and no read moves. An enum without a variant 0
checks `latched()` before it reports an unknown [[discriminant]], since a discriminant read after an error is 0. So
every error exit of a derived decoder reports the first error, and nothing read after it decides anything.

The table compares four forms on RV32IC, in bytes over the code before the repair:

| form | `struct_de` | `vec_de` | `busgen` evolvable | `busgen` final |
| --- | ---: | ---: | ---: | ---: |
| map the error that leaves a derived decoder to the kept one (`latch.take().unwrap_or(e)`, per type) | +26 | | +124 | |
| the check at the start of every read | +16 | +48 | +68 | +116 |
| the same, the reads with a `Result` only, the `_latch` ones go on | 0 | +34 | +30 | +90 |
| the check at the start of every read, the byte reads sharing one bounds check (chosen) | +48 | +28 | +20 | +20 |

The last one is the cheapest for a real decoder; the small cases pay for a function call the first one inlines.
With the chosen form, all targets change as follows:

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

`shrink_wrap/tests/latched_errors.rs` holds a [[request]] enum with each of these shapes against the same fields read
one by one with `?`. It compares the result, error included, and the reader for every truncation, every byte damaged
in turn and 20 000 random buffers. It also covers an enum without a variant 0 after a failed field. Removing any one
of the checks makes a test fail.

## Fixed-layout fast path

A type whose encoding is a fixed byte layout (SW-44, [derive](fixed_layout.md)) does not need `BufReader` or
`BufWriter` at all. Each field is a load or store at a constant offset.

The cases `header_de` and `header_ser` read and write `Header` through the reader and writer. `Header` is a
`[u8; 4]`, two `u8`, a `u16`, four `u32` and a `u64`. `fixed_de` and `fixed_ser` handle the same type with
`from_fixed` and `to_fixed`. `bits_fixed_*` is the bit-packed `Sample` of `bits_*` (SW-45). It uses shifts and masks
at constant bit offsets instead of the bit loop of the reader and writer:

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

The fast path is a third to a half smaller, and the gap grows with the number of types. It has no shared runtime:
each type is its own straight-line code. The bytes left in `fixed_ser` are mostly `memcpy` (see
[Build settings](code_size_hot_paths.md#build-settings)).

With SW-53 every multi-byte number goes through `fixed_layout::Le` at the bytes of its field. RISC-V has no unaligned
loads, so a `u32` is four byte loads and three shifts and ors, some 28 bytes. There `ld` and `st` are one function
per type, and a field is a call with a pointer. Elsewhere the compiler inlines them.

This costs code in a type read or written once. The cases `fixed_de` / `fixed_ser` above grew from 378 / 498 bytes
on RV32IC: the two functions per type are more than the eight fields save. It pays as soon as a firmware reads and
writes fields in many places. On RV32IC, `busgen_ht` goes from 6004 to 5658 bytes, and busgen's own firmware from
8.1 KB to 7.7 KB before its views.

On Cortex-M0, which has no unaligned loads either, the inlined byte loads of 2-byte instructions take less than the
calls, so they stay inline. `busgen_view` is 3894 bytes inlined and 4196 out of line. The code now clears the bit
fields' bytes once per head or struct instead of per field (`bits_fixed_ser` 698 → 458 on RV32IC, 560 → 278 on
Cortex-M0).

The fast path also serves a real format: chunky_mcu_updater's plan reader (header, signed descriptor, steps). It
takes 892 bytes on Cortex-M0 with the fast path, 840 with its hand-written parser and 1854 through `BufReader` (its
`just size-bench`).

In chunky 0.9.0 the steps are a `head_tail` enum read through `Step::view`. A WRITE's data is a `List<u8>`, with the
same wire bytes. The reader is then 734 bytes on Cortex-M0 and 912 on RV32IMC. That is below format 1's hand-written
840 / 1252 and below the fast path's 892 / 1086 (chunky_mcu_updater `FEATURES.md`, PROTO-3).

## Head and tail

`busgen_ht` is `busgen` with `head_tail` types (SW-46, [derive](head_tail.md)). In it the plain structs are
`fixed_layout`, and `Utx`, `I2c`, `I2cSlave`, `Request` and `Reply` are `head_tail`. The lists are `head_tail::List`,
and the [[handler]] is the same. Every fixed field is a load at a constant offset. The lists, the string and the
`Option<Wave>` come from the tail, by lengths already read from the head:

| case | types | rv32i | rv32ic | rv32ic-relax | thumbv6m | thumbv7em |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `busgen` | final | 11388 | 8210 | 7438 | 6652 | 6816 |
| `busgen_hand` | | 7824 | 5762 | 5152 | 4408 | 4318 |
| `busgen_ht` | | 7752 | 5658 | 5234 | 4590 | 3992 |
| `busgen_view` | | 6572 | 4988 | 4546 | 3894 | 3496 |

`busgen_view` is the same types and handler through views and the variant writers (SW-52). `Request::view(rx)`
checks the lengths and walks the tail. The handler reads each field at its offset when it uses it.
`Reply::write_<variant>(tx, fields..)` writes each reply without making a `Request` or a `Reply` first.

`busgen_view` is the smallest of all: 13 % below the hand-written codec on RV32IC, 12 % on Cortex-M0 and 19 % on
Thumb-2. busgen's real firmware (fpga_tools BUS-12) also drives the engines in its handler. There the views take 5608
bytes of `.text` for the UART image and 5090 for the I2C one on RV32IC, against 4552 / 4716 hand-written. The
hand-written firmware reads a field as one small call and checks no length. The views check every length before the
code uses the first field.

`busgen_ht` reads and writes values with `from_head_tail` and `to_head_tail`. It is 31 % below the derived codec.
Against the hand-written codec it is 2 % smaller on RV32IC, 4 % larger on Cortex-M0 and smaller on Thumb-2. Unlike the
hand-written one it checks every length (a short message is an error, not zeros) and the UTF-8 of the string.

Linker relaxation helps it less than the others, because it has fewer calls and its code is mostly inline loads. The
runtime avoids two things that cost much on such targets: a checked multiplication for the length of a list and
`chunks_exact_mut`. On a Cortex-M0 the multiplication's overflow check links a 200-byte division routine, and
`chunks_exact_mut` divides by the chunk length. The list iterator walks a cursor instead of computing `i * len`. On
the wire `busgen_ht` is a little smaller than busgen's own format too, since the bools of the head are bits.

## Replies of generated servers

The code `ww_codegen!` generates for a [[server]] ends every message with `finish()`. That covers the reply to a
[[request]], a [[stream]]'s data, a deferred return and an error. All but one of them write a
`ww_client_server::Event`, the type of every [[event]]. `Event` pushes lengths whatever it holds, so for them
`finish_for` *is* `finish`. `PUSHES_LEN` is `true` there because its `ErrorKind` is [[evolvable]] and has a size slot,
and `StreamData` has a `RefVec` path.

The exception is the return value of a [[method]], serialized alone into a scratch buffer before it goes into the
event as `TailBytes`. `reply` (`just size-bench-reply` in wire_weaver) is that code. With `--fw-features finish_for` it
is the same with `finish_for::<Wave>()` for the return value:

| return value ends with | rv32i | rv32ic | rv32ic-relax | thumbv6m |
| --- | ---: | ---: | ---: | ---: |
| `finish()` (as generated) | 5120 | 3632 | 3236 | 3144 |
| `finish_for::<Wave>()` | 5144 (+24) | 3646 (+14) | 3250 (+14) | 3160 (+16) |

The result is the same for both flavors, since a root `Wave` pushes no length either way. `Event::ser_shrink_wrap` is
one function for every variant of the event. So any firmware with a generated server links `encode_len_fifo`,
`write_rev_len` and `write_nib`, even one whose methods all return plain values. `finish_for` at the return value only
adds `finish_no_lens` next to `finish`.

The generated code keeps `finish()`. For the [[FIFO of lengths]] to drop out of a server, `Event` itself would have to lose
its lengths. That takes a `final_structure`/`sized` event, which is a wire change of `ww_client_server`.

## Nesting depth

The [nesting depth limit](wire_format.md#nesting-depth) is a check in two places. One copy sits in `split()`. The
others sit at every `read::<T>()` of a `final_structure` type in place: `Vec`, `RefVec`, `Option` or a
`final_structure` user type. Each is a compare with zero, a store before and one after.

The counter itself fits in the padding of `BufReader`, which keeps its size. The table lists the cases that changed by
more than 4 bytes, before and after:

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

The limit costs about 1 to 2.5 % of a whole codec. `busgen` final, with the saved depth stored back after the read, is
6804 on thumbv6m and 8396 on RV32IC. A decrement before and an increment after gives 6768 and 8408. The check in one
shared function called at every such read gives 6816 and 8408. There is no switch to turn the limit off: decoding a
recursive type from untrusted data without it overflows the stack.

## Larger MCUs: Cortex-M4F / M7

The `thumbv7em` column shows whether Thumb-2 changes the picture. It does not: with the same profile the images are
about as large as on Cortex-M0, and the changes above saved about as much. The table compares the code before them
(`925a29b1`) and now:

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

The small serializers are 30 to 40 % smaller on Thumb-2 than on Cortex-M0, but the whole codec is not: 7.6 against
7.5 KB. The whole codec is 16 % smaller than before on Thumb-2 and 20 % on Cortex-M0. In a real firmware the codec's
share of the image keeps the difference small. `examples_mcu/usb_stm32h725ig`'s `all_gpio` (embassy, USB, defmt;
66 KB of flash) went from 67412 to 66172 bytes, 1.8 %.

## Where to go next

- [Hot paths and build settings](code_size_hot_paths.md): what the build itself is worth beyond any of these changes.
  It also covers the two cargo features that let a firmware leave [[request]] kinds out.
