use crate::{
    BufReader, BufWriter, BufWriterOwned, DeserializeShrinkWrap, DeserializeShrinkWrapOwned,
    ElementSize, Error, SerializeShrinkWrap, SerializeShrinkWrapOwned,
};

impl<T: SerializeShrinkWrap> SerializeShrinkWrap for Vec<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        wr.write_rev_len(self.len())?;
        for item in self {
            wr.write(item)?;
        }
        Ok(())
    }
}

impl<T: SerializeShrinkWrapOwned> SerializeShrinkWrapOwned for Vec<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn ser_shrink_wrap_owned(&self, wr: &mut BufWriterOwned) -> Result<(), Error> {
        wr.write_rev_len(self.len())?;
        for item in self {
            wr.write(item)?;
        }
        Ok(())
    }
}

impl<'i, T: DeserializeShrinkWrap<'i>> DeserializeShrinkWrap<'i> for Vec<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        let elements_count = rd.read_rev_len()?;

        let mut items = vec![];
        for _ in 0..elements_count {
            let item = rd.read()?;
            items.push(item);
        }
        Ok(items)
    }
}

impl<T: DeserializeShrinkWrapOwned> DeserializeShrinkWrapOwned for Vec<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        let elements_count = rd.read_rev_len()?;

        // u8..u128, i8..i128, f32, f64 only (SW-92), as RefVec does for its end (SW-37): reading one is
        // `read_raw_slice(size)` and nothing else, so all of them succeed exactly when one read of count * size
        // bytes does, and that one leaves the reader where they would (tests/vec_owned_plain.rs compares the two
        // on result and reader state). A count whose size overflows, or a list that is too short, goes on to the
        // pass below from the reader as it was, which gives the error and the reader state it always gave.
        if let Some(size) = T::PLAIN_BYTES {
            let before = *rd;
            if let Some(items) = read_plain_list(rd, elements_count, size)
                .and_then(|bytes| T::vec_from_plain_bytes(bytes))
            {
                return Ok(items);
            }
            *rd = before;
        }

        let mut items = Vec::with_capacity(capacity_max::<T>(rd, elements_count));
        for _ in 0..elements_count {
            let item = rd.read_owned()?;
            items.push(item);
        }
        Ok(items)
    }
}

/// The `count * size` bytes of a list of plain elements, or `None` when they are not there (the reader may then
/// have aligned to a byte). An empty list reads nothing, so it does not align either. Not generic, so every list
/// of plain numbers shares it.
fn read_plain_list<'i>(rd: &mut BufReader<'i>, count: usize, size: usize) -> Option<&'i [u8]> {
    match count.checked_mul(size)? {
        0 => Some(&[]),
        len => rd.read_raw_slice(len).ok(),
    }
}

/// How many elements of `T` to reserve for a list of `count` read from `rd`, bounded by the input on two counts,
/// as the count comes from untrusted input: no more elements than the bits left could hold (an element takes
/// `size_bits` bits when it is `Sized`, at least one otherwise), and no more memory than the input's size in bytes.
/// The pass grows the list past this where the input holds more (bit-packed or large elements); a zero-sized
/// element does not allocate anyway.
fn capacity_max<T: DeserializeShrinkWrapOwned>(rd: &BufReader<'_>, count: usize) -> usize {
    let element_bits = match T::ELEMENT_SIZE {
        ElementSize::Sized { size_bits } => size_bits.max(1),
        _ => 1,
    };
    let bits_left = rd.bits_left();
    let by_bits = bits_left / element_bits;
    let by_memory = bits_left.div_ceil(8) / size_of::<T>().max(1);
    count.min(by_bits).min(by_memory)
}

impl SerializeShrinkWrap for String {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        wr.write_str(self.as_str())
    }
}

impl SerializeShrinkWrapOwned for String {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn ser_shrink_wrap_owned(&self, wr: &mut BufWriterOwned) -> Result<(), Error> {
        wr.write_str(self.as_str())
    }
}

impl<'i> DeserializeShrinkWrap<'i> for String {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        Ok(String::from(rd.read_str()?))
    }
}

impl DeserializeShrinkWrapOwned for String {
    const ELEMENT_SIZE: ElementSize = ElementSize::UnsizedFinalStructure;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        Ok(String::from(rd.read_str()?))
    }
}

impl<T: SerializeShrinkWrap> SerializeShrinkWrap for Box<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;
    const PUSHES_LEN: bool = T::PUSHES_LEN;

    fn ser_shrink_wrap(&self, wr: &mut BufWriter) -> Result<(), Error> {
        T::ser_shrink_wrap(self, wr)
    }
}

impl<T: SerializeShrinkWrapOwned> SerializeShrinkWrapOwned for Box<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn ser_shrink_wrap_owned(&self, wr: &mut BufWriterOwned) -> Result<(), Error> {
        T::ser_shrink_wrap_owned(self, wr)
    }
}

impl<'i, T: DeserializeShrinkWrap<'i>> DeserializeShrinkWrap<'i> for Box<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn des_shrink_wrap<'di>(rd: &'di mut BufReader<'i>) -> Result<Self, Error> {
        let value = T::des_shrink_wrap(rd)?;
        Ok(Box::new(value))
    }
}

impl<T: DeserializeShrinkWrapOwned> DeserializeShrinkWrapOwned for Box<T> {
    const ELEMENT_SIZE: ElementSize = ElementSize::Unsized;

    fn des_shrink_wrap_owned(rd: &mut BufReader<'_>) -> Result<Self, Error> {
        let value = T::des_shrink_wrap_owned(rd)?;
        Ok(Box::new(value))
    }
}
