---
level: advanced
---

# Use case: small messages under a size cap

A mesh of PCs announces the state of each one to the others in gossip messages. The transport caps a message at 4
KiB. The messages were JSON. A test on 67 live [[events]] compared JSON, [[ShrinkWrap]] and deflate compression on three
kinds of messages. The table shows the average bytes per message:

| Message  | JSON | JSON and deflate | ShrinkWrap | ShrinkWrap and deflate |
|----------|-----:|-----------------:|-----------:|-----------------------:|
| bot      |  219 |              162 |        110 |                    112 |
| sessions |  759 |              367 |        364 |                    294 |
| stats    |  809 |              513 |        536 |                    436 |

A schema designed for the wire is smaller still. The stats message shrinks to 323 bytes. Percents become `u8` instead of
floats, counts become `UVlq32`, memory is counted in MiB and times are offsets. Deflate gains nothing on it.

Two lessons follow:

- **A schema beats general compression on small messages.** A straight port of the JSON schema takes 536 bytes.
  That is no better than JSON with deflate. The tight schema takes 323 and leaves nothing for deflate to find.
  Deflate on 200 to 800 bytes has little history to learn from, and it pays for its own header.
- **Compression pays for text.** The `sessions` message is mostly text, such as directories and titles. There,
  ShrinkWrap with deflate is clearly smaller than either alone. For the `bot` message it is 2 bytes worse.

## A tight schema

This type shows the style:

```rust
--8<-- "shrink_wrap/tests/use_cases.rs:session_type"
```

As JSON, the same value is 64 bytes. In [[ShrinkWrap]] it is 15:

```rust
--8<-- "shrink_wrap/tests/use_cases.rs:session_bytes"
```

The bytes are the 10 letters of the name, the `busy` bit, 42 as `2A`, 512 as the two bytes `84 00`, and the length of
the name. A percent stays a `u8`, not an `f32`, and 512 MiB costs two bytes, not eight.

## Time series are different

A gossip message is a snapshot: dozens of unrelated fields, once, where the only redundancy is in text. A time series
is thousands of values of one field, each close to the one before. A [`Series`](series.md) compresses such data
severalfold with delta and XOR codes, which a snapshot can't use.

The ring files don't use a series for each slot, because every record has to be readable on its own at a fixed
offset. Chains of deltas break that. A series fits an answer to a range question, such as 720 points of a chart. It also
fits an archive of old slots that is written once as a block.

The next page, [ShrinkWrap in C](../c.md), reads and writes the same bytes from C.
