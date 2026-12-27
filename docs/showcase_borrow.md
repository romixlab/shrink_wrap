---
level: advanced
---

# Showcase: borrowing, recursion and patching

This page shows types that point into a buffer, types that contain themselves, and writing a [[discriminant]] after its
payload. Read [bits and numbers](showcase.md) first.

## Lists without copying

`RefVec<'i, T>` is the zero-copy list that needs no allocator. It keeps a reference into the buffer, or a native
slice, and decodes items only as you iterate:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:ref_vec"
```

On the [[owned]] side, the same field becomes a `Vec<T>`. The [type mapping](derive.md#type-mapping) lists all such pairs.

## A tail without a length

`TailBytes<'i>` is a byte slice with no length in front of it. It must be the last thing in a message that is
[[evolvable]] already, because then the [[transport]] knows the length of the whole message:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:tail_bytes"
```

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:tail_bytes_bytes"
```

WireWeaver uses this for [[method]] arguments. They are serialized once into their own buffer and handed to the [[request]] as
`TailBytes`. There is no copy and no extra length.

The derive rejects `TailBytes` anywhere but the last field of a struct or an enum variant. Before another field it
would swallow that field, and nested in an `Option`, a list, a tuple or an array it has no end. A `sized` or
`final_structure` type that ends in `TailBytes` must be last up to the first evolvable type above it. That isn't
checked.

## Types that contain themselves

Rust needs a size known at compile time, so a struct can't directly contain itself. `RefBox<'i, T>` breaks the cycle
as `Box<T>` does, but without an allocator. It holds either a reference or the unparsed bytes of a value, and decodes
the value only when you call `read()`. Serializing a `RefBox` forwards straight to `T`, so it adds nothing to the
wire. One that was read is written as the bytes it has, so a program that passes it on keeps the fields it doesn't know:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:ref_box"
```

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:ref_box_bytes"
```

`RefBox` combines with `Option`, `Result` and enum variants like any field. The [[introspection]] crate describes types
this way. A reduced version of the same idea:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:ty"
```

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:ty_bytes"
```

A `RefVec<'i, Ty<'i>>` needs no `RefBox`, although `Ty` contains itself. A list never holds its items inline, only a
reference to where they are. A `RefBox` is for a single recursive field, never for a collection.

## Choosing the variant after the payload

Sometimes you don't know which variant you build until you have started writing it. A response builder may reserve
the kind of an [[event]] before it knows whether a call succeeds. The `discriminants` argument generates a fieldless enum
of the variants, and `save_state` and `restore_state` of the writer let you patch bits that you reserved earlier:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:patch_types"
```

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:patch"
```

Between `new` and `finish`, the caller writes the payload without knowing the kind. The bytes are those of building
the whole value first:

```rust
--8<-- "shrink_wrap/tests/book/showcase.rs:patch_use"
```

The next pages use [[ShrinkWrap]] outside an API, starting with [ring files](use_cases.md).
