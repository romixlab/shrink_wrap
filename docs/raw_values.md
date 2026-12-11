---
level: advanced
---

# Values kept as bytes with `RawUnsized`

Some code reads a message without knowing every type in it. A relay passes a message on, and a library reads a type
that each of its users completes with a type parameter of their own. Such code can keep one value as its bytes and
leave the decoding to a reader that knows the type.

`RawUnsized` is that value: the bytes of one [[evolvable]] struct or enum, not decoded. A reader that learns the
type later decodes the bytes with `decode`.

## A type parameter left open

The example below has a `Detail` that is either a text or a value of a type that its user picks. The default,
`Infallible`, is a type without values: a user that picks nothing has only the text.

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:holder"
```

A relay that has no `PinDetail` reads a `Detail<RawUnsized>` from the same bytes. It writes the bytes on unchanged,
and a reader with `PinDetail` decodes them:

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:relay"
```

These are the bytes:

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:bytes"
```

The first `10` is the discriminant of `Typed`, padded to a byte. `10 03` is the `PinDetail` value, `Led` with `index`
3, and it is all that `RawUnsized` holds. The last byte, `02`, is the size of that value, which `Detail` stores at
the back.

## Why only evolvable types

`RawUnsized` works because an evolvable value carries its own size. Its parent stores the size in its list of
lengths at the back, and the value's own lengths sit inside the value's bytes. The bytes can then be cut out of the
parent and put back without a change, so `Detail<PinDetail>` and `Detail<RawUnsized>` are the same bytes.

A `sized`, `self_describing` or `final_structure` type has no size of its own on the wire, and its bytes can't be cut
out of its parent. `decode` and `encode` refuse such a type when they compile.

## A reader without the type

A type parameter set to `Infallible` reads a text as before. A typed value fails with
`Error::EnumFutureVersionOrMalformedData`, as a variant from a later version does:

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:infallible"
```

`Infallible` is never written, because it has no values. It adds nothing to the maximum size (`MAX_SIZE`)
of the type that holds it.

## Owned bytes

`RawUnsizedOwned` holds the bytes in a `Vec<u8>` (with the `std` feature). Its `decode_owned` decodes them into an
owned type, and `RawUnsizedOwned::encode` writes a value into a new one.
