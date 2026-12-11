---
level: advanced
---

# Special types

The `shrink_wrap` crate has a few types for cases that numbers, strings, lists and your own structs don't cover. This
page helps you pick one. Each type then has a page that shows how to use it.

## Which type do you need?

| You want to                                                 | Type                               | Page                                                        |
|-------------------------------------------------------------|------------------------------------|-------------------------------------------------------------|
| read a value from a buffer that is longer than the value    | `TailSize<N>`                      | [Bounding a value](tail_size.md)                            |
| own a string or a list without an allocator                 | `ArrayString<N>`, `ArrayVec<T, N>` | [Strings and lists without an allocator](array_types.md)    |
| write a list one element at a time, without storing it      | `RefVecBuilder<T>`                 | [Lists written in place](in_place_lists.md)                 |
| send only some of many optional values                      | `OptionAnyVec`, `EitherAnyVec`     | [Sparse slots](sparse_slots.md)                             |
| compress a long run of readings                             | `Series<T>`                        | [Series](series.md)                                         |
| pass on a value whose type you don't know                   | `RawUnsized`                       | [Values kept as bytes](raw_values.md)                       |

None of them changes how the plain types are encoded. [Encodings of the special types](wire_format_encodings.md)
describes their exact bits, for readers who implement the format.
