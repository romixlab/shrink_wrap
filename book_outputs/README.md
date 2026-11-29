# book_outputs

Golden outputs of the documentation's examples. A test calls `check` with what a reader would see, such as a figure
or a table, and the file under `docs/generated/` must hold the same text. `just book-outputs` writes the files again.

The crate is test support only (`publish = false`) and depends on nothing.
