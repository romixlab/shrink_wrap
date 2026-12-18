# shrink_wrap_benchmarks

Host benchmarks of shrink_wrap's readers. Not published; depends on `shrink_wrap` only.

```sh
cargo bench -p shrink_wrap_benchmarks
```

`vec_owned` reads an owned `Vec<T>` of plain numbers in bulk (SW-92) and element by element, the way every `Vec<T>`
was read before, and prints the median time of each as a Markdown table.
