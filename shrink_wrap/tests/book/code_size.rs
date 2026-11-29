//! `docs/code_size.md`, `docs/code_size_bytes.md`, `docs/code_size_hot_paths.md` and `docs/code_size_left.md`

use crate::figure::flash_bars;

#[test]
fn book_output_flash_bars() {
    // The same numbers as the "All cases after the changes" table in `docs/code_size.md#results`.
    let cases: &[(&str, u32, u32)] = &[
        ("empty", 38, 44),
        ("rw_ser", 462, 384),
        ("struct_ser", 964, 830),
        ("busgen, final", 8062, 6512),
        ("busgen_hand", 5762, 4408),
    ];
    let svg = flash_bars(
        "Flash per feature on Cortex-M0+ and RISC-V",
        "Bytes of .text and .rodata for five cases, on thumbv6m (Cortex-M0+) and rv32ic, after the five changes of \
         this page: from an empty image, through a writer with no lengths and a struct, to the full derived codec \
         and the hand-written one it is measured against.",
        cases,
    );
    book_outputs::check("code_size/flash_bars.svg", &svg);
}
