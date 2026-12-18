//! Host benchmarks of shrink_wrap's readers, in `benches/`: `cargo bench -p shrink_wrap_benchmarks`.
//!
//! The library holds what the benchmarks share: the reads they compare against.

use shrink_wrap::{BufReader, DeserializeShrinkWrapOwned, ElementSize, Error};

/// `Vec<T>` read element by element, as every `Vec<T>` was read before SW-92: the baseline of the bulk read.
pub struct PassVec<T>(pub Vec<T>);

impl<T: DeserializeShrinkWrapOwned> DeserializeShrinkWrapOwned for PassVec<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        let elements_count = rd.read_rev_len()?;
        let mut items = vec![];
        for _ in 0..elements_count {
            items.push(rd.read_owned()?);
        }
        Ok(PassVec(items))
    }
}
