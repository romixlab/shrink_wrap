# shrink_wrap_benchmarks

Host benchmarks of shrink_wrap's readers and writers. Not published; depends on `shrink_wrap` only.

```sh
cargo bench -p shrink_wrap_benchmarks
```

`vec_owned` reads and writes an owned `Vec<T>` of plain numbers in bulk (SW-92, SW-93) and element by element, as
before, and prints the median time of each as a Markdown table.
