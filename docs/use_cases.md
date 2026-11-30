---
level: advanced
---

# Use case: ring files

[[ShrinkWrap]] is useful outside remote procedure calls and outside `no_std`. A dense, [[evolvable]] format with bounded values
helps on a desktop as well, for files, streams and messages with a size cap. Three use cases follow. This one keeps a
history in files, [the next](use_cases_frames.md) frames messages on a stream, and
[the last](use_cases_gossip.md) shrinks small messages. A test asserts every size and byte sequence of the three.

Read [ShrinkWrap](shrink_wrap.md) and [derive](derive.md) first. These pages assume that you know evolvable types,
[the lengths at the back](showcase_flags.md#lengths-at-the-back) and [`TailSize<N>`](tail_size.md).

## A load history in ring files

A dashboard keeps the load history of a PC: the CPU, the memory and the network, for up to 64 series. It uses one file
per resolution, such as a 1 s tier for an hour and a 1 min tier for a day. A tier is a header followed by a fixed
number of record slots. The slot of a sample is `(time / period) % slots`, so one write per sample is enough. Nothing
grows, and there is no cursor to lose.

This is the case that `TailSize<N>` was made for. A value sits at a fixed offset of a file, in a region that is longer
than the value:

```rust
--8<-- "shrink_wrap/tests/use_cases.rs:ring_types"
```

The order of the fields matters. Every field before a `TailSize` has to be `Sized` or `SelfDescribing`. A `Vec` keeps
its length at the back of the buffer, which is not where the value ends in a longer region. The time and the magic
number go first, and the `Vec` goes after the slot.

A header with three series, written at the start of a zero-padded region of 4,096 bytes:

```rust
--8<-- "shrink_wrap/tests/use_cases.rs:ring_header"
```

The header takes 25 of the 4,096 bytes. The reader doesn't need to know the 25, or to find the end of the names,
because the slot says that 19 bytes follow. The same holds for records, which lets them be sized to the series in use:

| Record              | 3 series in use | 64 series, the capacity of a slot |
|---------------------|----------------:|----------------------------------:|
| `FineRecordOwned`   | 19 bytes        | 264 bytes                         |
| `CoarseRecordOwned` | 43 bytes        | 776 bytes                         |

The file doesn't get smaller, because a slot keeps the capacity of the worst case. A write is 19 bytes instead of 264,
and the format gains more:

- A series added later makes the next records longer. A record written before reads the new series as no value,
  because its list ends early. No file migration is needed.
- A field appended later with `#[default = ..]` keeps old files readable. Old readers skip it, because the slot
  bounds what they parse, see [the evolution rules](../evolution/rules.md).
- A half-written or zeroed slot is an error, such as `MalformedUVlq32` or `OutOfBoundsSplit`, never garbage values.
- No offset is packed by hand. The file format is the three structs above.

A header with another magic number, period or slot count means that the file is recreated. The data is telemetry and
not worth a migration.

[The next use case](use_cases_frames.md) frames messages on a byte stream.
