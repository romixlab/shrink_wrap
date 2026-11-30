---
level: advanced
---

# Lists written in place

A list normally needs its elements in a slice first, as in `RefVec::Slice`. `RefVecBuilder<T>` writes the list straight
into a `BufWriter` instead, one element at a time. It needs no memory for the elements, which suits a loop that reads
a sensor.

## Adding elements one by one

1. Create the builder with `RefVecBuilder::<T>::new(&mut wr)` where the list belongs. That can be the whole message, a
   field of a struct you write by hand, or an element of another list.
2. Add each element with `push`. To add everything an iterator gives, use `extend`.
3. Call `finish`, which writes the number of elements.

This example writes a number, three 12-bit samples and a flag. The samples come from a function:

```rust
--8<-- "shrink_wrap/tests/book/in_place_lists.rs:sample"
```

```rust
--8<-- "shrink_wrap/tests/book/in_place_lists.rs:samples"
```

The bytes are the same as for a `RefVec::Slice` of the three samples, so a reader can't tell the difference:

```rust
--8<-- "shrink_wrap/tests/book/in_place_lists.rs:samples_bytes"
```

The samples are packed bit after bit, like in any list. The flag takes the next bit, and the count `3` sits at the
back:

<figure class="vz-figure" markdown="0">
--8<-- "docs/generated/in_place_lists/samples.svg"
<figcaption>Three 12-bit samples written in place, then a flag.</figcaption>
</figure>

## Lists inside lists

`push_with` gives you the writer, so that you can write an element by other means. A list of lists uses it to start a
builder for each element:

```rust
--8<-- "shrink_wrap/tests/book/in_place_lists.rs:nested"
```

`push_with` writes the element as its own serializer would. For an [[evolvable]] element, the builder stores its size
around it.

## When something goes wrong

- A push that fails undoes what the element wrote and returns the error. This happens when the buffer is full, for
  example. The list still holds the earlier elements, and you can finish it.
- You must call `finish`. Until then the count is 0, although the elements are already in the buffer. The compiler
  warns about a builder that you never use, but not about a missing `finish`.
- For a `MaxLen<RefVec<'i, T>, N>`, start with `RefVecBuilder::with_max_len(&mut wr, N)`. The push after the `N`th
  fails with `Error::MaxLenExceeded` and writes nothing.
- Without the `len32` feature, a list holds at most 65,535 elements. The next push fails with `Error::LenTooLong`.

With `std`, `RefVecBuilderOwned<T>` is the same builder for a `BufWriterOwned`, and the bytes are the same.

## Lists of bytes

A `RefVecBuilder<u8>` has two more ways to add elements, which you can mix with `push`:

- `extend_from_slice` copies a whole slice at once.
- `write_bytes_with` counts every byte that your closure writes, whatever it writes. The list becomes a block of
  bytes that holds other values.

```rust
--8<-- "shrink_wrap/tests/book/in_place_lists.rs:blob"
```

In these bytes, `68 69` is `"hi"` and `42` is the number. The `02` that follows is the length of `"hi"`, which stays
inside the block of four bytes. Then come `99`, written after the list, and the count `04`.

`write_bytes_with` starts and ends on a byte boundary. A closure that writes nothing adds nothing, and after an error
the writer is back where it was. To read the values again, read the list as a `RefVec<u8>` and give its bytes to a
new `BufReader`.

The next page, [Sparse slots](sparse_slots.md), sends only some of many optional values.
