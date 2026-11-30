---
level: nomicon
---

# What is left

With views and writers (SW-52, [Head and tail](code_size_bytes.md#head-and-tail)) the derived codec fits the 8 KB
softcore. busgen's firmware is 5608 bytes (UART) and 5090 (I2C) on RV32IC, against 4552 / 4716 hand-written, with a
ceiling of about 6.3 KB.

## Savings left on the value path

The list below is for the value path (`BufReader`, `from_ww_bytes`) and [[evolvable]] types, which the views do not
use. The sizes it quotes are of `busgen` through that path, still 3.0 to 3.3 KB above the hand-written codec on
RV32IC. It runs in order of what each item would bring:

1. **`RefVec<T>` of `Sized` structs and enums without a decode pass**: not planned. SW-37 skips the pass for plain
   numbers only ([above](code_size_bytes.md#lists-of-plain-numbers-time-for-bytes)), where it is provably the same
   as the pass. There it costs code instead of saving it. For other `Sized` types it would also change behaviour:
    - The stride of an element is not its `size_bits` because of alignment padding: `struct { a: bool, b: u8 }` is
      9 bits, 2 bytes per element.
    - The decoder would report an invalid element, such as a bad enum [[discriminant]], when the code walks the
      list, not when it decodes it.
2. **Latched reads for the rest**: done for `U1` to `U64` and `I2` to `I64` (SW-38,
   [above](code_size_bytes.md#latched-bit-fields)). That saves 40 bytes for a bit-packed struct on RV32IC and nothing
   for the busgen types. `Nibble`, `u64` and the varints stay unlatched: they pay only from about two fields of a
   kind. On the way, SW-41 fixed mixed types to report the first error again, at 20 bytes on `busgen`.
3. **A firmware-side `memcpy`**: measured and documented as advice for very small targets, not a code change (SW-39,
   [Build settings](code_size_hot_paths.md#build-settings)). It saves 324 bytes on RV32IC for a firmware that moves a
   value. The price is speed, and replacing `memcpy` for the whole firmware.
4. **`finish_for` in generated [[server]] and [[client]] code**: measured, not done
   ([Replies of generated servers](code_size_bytes.md#replies-of-generated-servers)). Every server message is a
   `ww_client_server::Event`, which always pushes lengths, so the FIFO stays. `finish_for` for a return value costs
   14 bytes on RV32IC instead of saving any. The client side runs on `std` only. What would remove the FIFO is a
   size-assumed `Event`, a wire change.
5. **The rest of the [[FIFO of lengths]]** for types with lengths: `encode_len_fifo` 214, `write_nib` 130 and `write_rev_len`
   126 bytes on RV32IC. Most of that is byte loads and stores, which have no compressed form there, and two checks
   against the end of the buffer.

## Which codec fits an 8 KB softcore

For a softcore with 8 KB in all, the derived codec through views is the right choice now. The firmware of these
measurements is 4.55 KB (UART image) with the hand-written codec and 5.6 KB with views. The value path alone (derived
`BufReader` codec, 7.3 KB at best) would not fit, and nothing in the list above changes that. With 16 KB, or on a
Cortex-M0 with 32 KB of flash, either fits with room to spare.

## Where the views' last kilobyte goes

In the real UART image the views are about 1 KB above the hand-written codec. The numbers come from a symbol diff of
fpga_tools v0.8.0 and v0.9.0 on RV32IC:

- `main` is 802 bytes larger. The [[handler]] reads each field inline. So the byte loads and stores of `u8` fields,
  tags and headers sit in the dispatch itself (`lbu` 33 → 50, `sb` 47 → 58). The hand-written one calls a small
  function there instead. The code builds the reply buffers with a few `memcpy` and `memset` calls (4 and 2).
- A few `__mulsi3` calls remain, because this RISC-V has no multiplier: every multiplication by a non-constant is a
  call.
  They do not come from walking a list: `ListIter` advances a cursor and divides nothing. The remaining places are
  `List::get(i)`, which multiplies the index by the item length, and `take_items`. `take_items` multiplies a count by
  an item length, a constant per list type, so mostly shifts. The measurement did not trace which of them produced the
  four calls.
- `ListIter<Wave>` and `ListIter<u16>` together are 244 bytes. `Wave::from_fixed` is 150 against 92 for the
  `BufReader` read of the same struct, since every multi-byte field goes through `Le` (SW-53).

Ideas to win some of it back are fewer inline byte accesses, an index without the multiplication, and replies written
straight into the output buffer. The project's task list holds them, estimated at 300 to 500 bytes. The firmware fits
without them.

## A small UART transport

The softcore talks over a UART with its own framing: `COBS(seq, message, crc16) 0x00`. CRC-16/XMODEM runs a nibble at
a time from a 16-entry table. Both sides encode and decode on the fly, with no second buffer, and a reply carries the
`seq` of its [[request]]. The table shows that module of `busgen_proto`, built alone with the same profile:

| | rv32i | rv32ic | thumbv6m |
| --- | ---: | ---: | ---: |
| encoder | 472 | 326 | 242 |
| decoder | 376 | 254 | 226 |
| both | 724 | 500 | 418 |

Add 32 bytes of CRC table in `.rodata`, 8 bytes of decoder state and the receive buffer.

As a crate of its own it would cost about that, 0.5 KB on RV32IC. Such a crate (`ww_uart_lite` or similar) would be a
framing layer below `ww_link`, with the host side as a `Transport` in `wire_weaver_client`. Nobody has built it yet,
nor measured what `ww_link`'s link setup and `ww_client_server`'s request/response types add on top on such a CPU.
The bench has a place for that case once someone builds the [[transport]].
