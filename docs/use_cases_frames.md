---
level: advanced
---

# Use case: request and reply frames

A stream has no message boundaries. This use case frames one [[request]] and one reply per stream. The payload is JSON that
the daemon never looks into, so [[ShrinkWrap]] only writes the envelope:

```rust
--8<-- "shrink_wrap/tests/use_cases.rs:ask_types"
```

A frame is a `UVlq32` length followed by the message. The reader checks the length against a cap before it reads or
allocates a byte of the body. The caps here are 16 KiB for a request and 1 MiB for a reply:

```rust
--8<-- "shrink_wrap/tests/use_cases.rs:frame_fns"
```

The request `{service: "history", body: {"range":"24h"}}` is 25 bytes on the wire, and 24 of them are the message:

```rust
--8<-- "shrink_wrap/tests/use_cases.rs:ask_bytes"
```

The bytes are:

```text
18                                     frame length, UVlq32 (24)
68 69 73 74 6F 72 79                   "history"
7B 22 72 61 6E 67 65 22 3A 22 32 34 68 22 7D   {"range":"24h"}
07 97                                  reversed lengths of the two fields (7 and 15)
```

The reply `AskReplyOwned::Err("no")` takes 5 bytes: `04`, `01`, `6E 6F`, `02`. Those are the length, the [[discriminant]]
(`ww_repr = u8`), the text and the length of the text.

## What the reader enforces

- A frame over the cap is refused, also on the way out.
- A truncated frame is an error.
- Bytes after the frame are an error.
- A hostile length such as `85 80 80 80 00` is refused by the cap before anything is read.

The `owned` types allocate, which is fine on a daemon.

!!! note
    The generated code names `BufReader` and similar types unqualified. Put such types in a module of their own with
    `use shrink_wrap::prelude::*;` if the program also imports another `BufReader`.

The [last use case](use_cases_gossip.md) fits small messages under a size cap.
