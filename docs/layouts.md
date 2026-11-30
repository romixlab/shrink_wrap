---
level: advanced
---

# Fixed and sparse layouts

The default encoding writes one field after the other and keeps lengths at the back. Some jobs need something else,
such as a small bootloader that reads a header at constant offsets. Three directives change how a type is laid out on
the wire, and a fourth changes how an enum sits in memory.

## Which directive do you need?

| You need                                                       | Directive      | Wire bytes                      | Page                             |
|----------------------------------------------------------------|----------------|---------------------------------|----------------------------------|
| every field at a constant offset: headers, flash records       | `fixed_layout` | the same as without it          | [Fixed layout](fixed_layout.md)  |
| lists and strings that a tiny C or Rust reader walks in order  | `head_tail`    | a format of its own             | [Head and tail](head_tail.md)    |
| a struct of many optional fields, with only the present ones   | `sparse`       | a format of its own             | [Sparse structs](sparse.md)      |
| a smaller enum in memory                                       | `niche`        | the same as without it          | [below](#niche-a-smaller-enum-in-memory) |

## `niche`: a smaller enum in memory

The derive gives an enum the Rust representation that matches its `ww_repr`. A `ww_repr = unib32` enum therefore
has a 32-bit [[discriminant]] in memory, even if it has two variants. The `niche` directive leaves the representation
out. Rust can then keep the discriminant in the spare values of a field, such as the values that a small enum never
takes:

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:niche"
```

```rust
--8<-- "shrink_wrap/tests/book/layouts.rs:niche_sizes"
```

The wire bytes don't change. [The derive reference](derive_reference.md#niche-enums-only) has the rules.

[`fixed_layout`](fixed_layout.md), the next page, gives each field of a struct a constant offset, for readers that load a field without parsing what comes before it.
