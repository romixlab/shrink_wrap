---
level: advanced
---

# Strings and lists without an allocator

A `&str` or a `RefVec` borrows from the buffer it was read from, and `String` and `Vec<T>` need an allocator. Neither
suits a field that has to own its bytes on a device without one. A setting that stays in memory between two loads is
an example.

`ArrayString<N>` and `ArrayVec<T, N>` are [[owned]] types with a fixed capacity. Each is an array of `N` places and a
length. They write the same bytes as `&str` and `Vec<T>`, so a field can move between the [[borrowed]], owned and array
forms without changing a byte.

## An owned string

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:array_string"
```

## An owned list

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:array_vec"
```

`T` doesn't have to be `Copy`. The list drops its elements in place, like any other container.

## What the capacity does

A value longer than `N` is never cut. You get `Error::MaxLenExceeded` in all of these cases:

- `push` or `push_str` would go past `N`.
- `ArrayString::try_from` gets a longer text.
- Reading finds a value that is too long for your `N`. This is the check that
  [`MaxLen`](../advanced/bounded_values.md#bounded-lists-and-strings-maxlent-n) makes.

Both types have a `CAPACITY` constant, and you use them as a `str` or a slice. Because `N` is a bound, a type built
from them has a [worst-case size](../advanced/bounded_values.md#worst-case-size-at-compile-time) that is known at
compile time.

The two types exist only on the Rust side. An API describes such a field as a plain string or list.

The next page, [Lists written in place](in_place_lists.md), writes a list without storing its elements first.
