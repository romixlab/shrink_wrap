---
level: advanced
---

# Collecting items on a device

A device that sends items in [[batches]] keeps them somewhere until the batch is written. `SeriesStore` is that place.
It holds room for `N` items as a struct of arrays, one array per leaf field. The `series` derive implements it, next
to `SeriesColumns`.

## A store

```rust
--8<-- "shrink_wrap/tests/book/series.rs:reading"
```

```rust
--8<-- "shrink_wrap/tests/book/series.rs:store"
```

Without padding between fields of different sizes, a store takes less memory than the items. Each kind of type is
kept like this:

- Numbers, `bool` and strings: an array of themselves.
- A struct or a tuple: the stores of its fields.
- An array `[X; M]`: `M` stores of `X`.
- An `Option<X>`: an array of flags and the store of `X`.
- An enum: an array of [[discriminants]] and the stores of the fields of every data variant.
- `PhantomData`: nothing.

The store of an enum with several data variants can be larger than the enum. For `enum { A(u32), B(u32) }`, a store
takes 9 bytes per item against 8. With `series(no_store)` the derive leaves the store out, and you write a better
one by hand. A type with an opaque field gets no store, and a type that contains such a type needs
`series(no_store)` too.

## Writing a batch from the store

`write_store_series` writes rows of a store column by column, straight from its arrays, without building the items.
The bytes are those of `Series::with_policy`:

```rust
--8<-- "shrink_wrap/tests/book/series.rs:store_write"
```

It needs every enum and `Option` in the rows to keep one variant, so that no column starts again. A [[prefix]] and a
number type are examples. Otherwise, and for strings, byte lists and variable-length numbers, it writes nothing and returns
`false`. You then walk the items as before. The [[batchers]] of `ww_stream` do this on their own.

[What a series costs](series_cost.md) shows how much CPU this saves.

## Cells: a store shared with an interrupt

With `series(cells)` the type also gets `SeriesCells`: the same struct of arrays, made of atomics. One context puts
items into rows with relaxed stores. Another copies rows into a `SeriesStore` with relaxed loads. Neither needs a lock
or a `static mut`.

```rust
--8<-- "shrink_wrap/tests/book/series.rs:cells"
```

A value of two words can mix two items in a row that is copied while it is written. The code that shares the cells has
to find and drop such rows. The [[observe cells]] count rows for this, see
[Sampling in an interrupt](../advanced/observe_cells.md).

All-zero bytes are an empty, valid set of cells. That is why `empty_cells()` can run in a `const fn`, and why the trait
is `unsafe` to implement. The option is off by default, because a type with a hand-written store inside needs cells of
its own. Strings, byte lists and opaque fields have none.

The next pages are a showcase of tricks that make messages small, starting with [bits and numbers](showcase.md).
