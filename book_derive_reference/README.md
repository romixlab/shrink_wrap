# book_derive_reference

The code of [the derive reference](../docs/derive_reference.md). The page includes the marked sections of the
integration test in `tests/it`, so every example on it compiles, and the tests next to each one check what the page
says about it.

The crate declares the cargo features the examples name (`std`, `defmt`, `serde`, `f32`, `u128`, `shrink_wrap`), as
a type crate of a user would.
