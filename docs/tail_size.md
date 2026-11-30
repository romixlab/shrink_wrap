---
level: advanced
---

# Bounding a value with `TailSize`

A message usually fills its buffer exactly. `shrink_wrap` relies on that, because it keeps the lengths of strings and
lists at the back of the buffer, as [Types that change](../basic/types_that_change.md) shows. A value that sits in a
longer buffer breaks this rule. A header at the start of a file and a record at a fixed place in a ring file are two
examples.

`TailSize<N>` is a field that bounds such a value from the inside. The writer fills it with the number of bytes from
the end of the field to the end of the value. The reader uses that number to cut the buffer there.

## Declaring the slot

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:tail_size"
```

`N` is the number of bytes that the field takes, from 1 to 5, and it is 5 if you leave it out. It limits how large the
rest of the value can be:

| `N`         | 1         | 2     | 3    | 4      | 5    |
|-------------|-----------|-------|------|--------|------|
| Largest size | 127 bytes | 16 KB | 2 MB | 256 MB | 4 GB |

A larger value fails with `Error::LenTooLong`.

## Writing and reading

Write the value into a region that is longer than it, then read the whole region back:

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:tail_size_read"
```

These are the bytes of the value:

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:tail_size_bytes"
```

`CD AB` is `magic`. `80 07` is the slot, which says that seven bytes follow it. Those are `61 62` for `"ab"`,
`07 00 00 00` for `count`, and `02`, the length of `"ab"` at the back of the value.

With the slot, a reader gets these guarantees:

- A buffer longer than the value stops at the end of the value.
- A buffer that is cut off fails with `Error::OutOfBoundsSplit` instead of giving wrong data.
- Fields that a newer writer added after the ones you know are skipped, as for any [[evolvable]] type.

## Values inside values

Each value can have a slot of its own. An outer slot then covers the inner value and its slot:

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:nested"
```

```rust
--8<-- "shrink_wrap/tests/book/special_types.rs:nested_bytes"
```

The first five bytes are the slot of `Outer`: eight bytes follow it. They are `01` (`a`), then the slot of `Inner`
(`04`), the text `78 79 7A` and its length `03`. After them come `09` (`after`) and `06`, the size of `inner` that
`Outer` stores.

## The rules the macro checks

- A struct or an enum variant has at most one `TailSize`, as a plain field. It can't be inside an `Option`, a list, a
  tuple or an array.
- Only [[evolvable]] types can have one. A `sized`, `final_structure` or `self_describing` type has no end of its own on
  the wire.
- Every field before the slot has a size that a reader knows without the back of the buffer (`sized` or
  `self_describing`). A string, a list or an evolvable type there keeps its length at the back, which isn't where the
  value ends.

The slot, its position and `N` are part of the layout, so add the slot in the first version of a type. The
[ring file use case](use_cases.md) shows records that rely on it.

The next page, [Strings and lists without an allocator](array_types.md), owns strings and lists in a fixed capacity.
