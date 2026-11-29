//! `docs/series.md`, `docs/series_sizes.md` and `docs/series_store.md`

use crate::figure::{Kind, Strip, byte_strips};
use hex_literal::hex;
use shrink_wrap::prelude::*;
use shrink_wrap::series::{
    CodecPolicy, Coder, FloatCodec, NumericCodec, Predictor, Series, SeriesColumns, SeriesOwned,
};

fn ser_len<S: SerializeShrinkWrap>(value: &S) -> usize {
    let mut buf = vec![0; 4096];
    value.to_ww_bytes(&mut buf).unwrap().len()
}

#[test]
fn numbers() {
    let mut buf = [0; 32];
    // --8<-- [start:numbers]
    let readings = [100_u8, 100, 101, 99, 200];
    let plain = readings.to_vec();
    assert_eq!(
        plain.to_ww_bytes(&mut buf).unwrap(),
        hex!("64 64 65 63 c8 05")
    );
    assert_eq!(
        Series::new(&readings).to_ww_bytes(&mut buf).unwrap(),
        hex!("54 64 40 a0 7e 50")
    );
    // --8<-- [end:numbers]
}

#[test]
fn timestamps_and_floats() {
    let mut buf = [0; 32];
    // --8<-- [start:timestamps]
    let stamps = [
        1_700_000_000_u32,
        1_700_000_010,
        1_700_000_020,
        1_700_000_030,
        1_700_000_041,
        1_700_000_050,
    ];
    // The smallest of the codecs, picked for you.
    let series = Series::new(&stamps);
    assert_eq!(
        series.to_ww_bytes(&mut buf).unwrap(),
        hex!("68 65 53 f1 00 8a 10 28 18")
    );
    // One codec for every column, chosen by you.
    let delta = CodecPolicy::fixed(
        NumericCodec::new(Predictor::Delta, Coder::Prefix),
        FloatCodec::Xor,
    );
    assert_eq!(
        Series::with_policy(&stamps, delta)
            .to_ww_bytes(&mut buf)
            .unwrap()
            .len(),
        11
    );
    // --8<-- [end:timestamps]
    // --8<-- [start:floats]
    let temperatures = [21.5_f32, 21.5, 21.5, 21.75, 21.75, 22.0];
    assert_eq!(
        Series::new(&temperatures).to_ww_bytes(&mut buf).unwrap(),
        hex!("61 41 ac 00 00 37 02 d6 3f")
    );
    // --8<-- [end:floats]
}

#[test]
fn book_output_figure() {
    let mut buf = [0; 32];
    let bytes = Series::new(&[100_u8, 100, 101, 99, 200])
        .to_ww_bytes(&mut buf)
        .unwrap()
        .to_vec();
    let svg = byte_strips(
        "Five readings as a Series",
        "Six bytes: the count 5, the header 4 that names the codec, the first value 100, one bit for a repeat, \
         9 bits for each of the steps +1 and -2, 10 bits for the step +101, and padding.",
        &[Strip {
            name: "Series<u8>",
            bytes,
            fields: &[
                (4, Kind::Format, "count"),
                (4, Kind::Format, "codec"),
                (8, Kind::Value, "100"),
                (1, Kind::Other, "+0"),
                (9, Kind::Value, "+1"),
                (9, Kind::Other, "-2"),
                (10, Kind::Value, "+101"),
                (3, Kind::Padding, "padding"),
            ],
        }],
    );
    book_outputs::check("series/numbers.svg", &svg);
}

mod items {
    use super::*;

    // --8<-- [start:types]
    #[derive_shrink_wrap(borrowed, owned, series, self_describing, ww_repr = unib32, derive(Clone, Copy, Debug, PartialEq))]
    pub enum Prefix {
        Unit,
        Milli,
        Micro,
    }

    #[derive_shrink_wrap(borrowed, owned, series, self_describing, ww_repr = unib32, derive(Clone, Copy, Debug, PartialEq))]
    pub enum NumericValue {
        U16(u16) = 2,
        I32(i32) = 6,
    }

    #[derive_shrink_wrap(
        borrowed,
        owned,
        series,
        final_structure,
        derive(Clone, Copy, Debug, PartialEq)
    )]
    pub struct Volt {
        pub prefix: Prefix,
        pub value: NumericValue,
    }

    #[derive_shrink_wrap(
        borrowed,
        owned,
        series,
        final_structure,
        derive(Clone, Copy, Debug, PartialEq)
    )]
    pub struct Ampere {
        pub prefix: Prefix,
        pub value: NumericValue,
    }

    #[derive_shrink_wrap(borrowed, owned, series, derive(Clone, Copy, Debug, PartialEq))]
    pub struct Sample {
        pub v: Volt,
        pub i: Ampere,
    }
    // --8<-- [end:types]

    fn sample(millivolts: u16, microamps: i32) -> Sample {
        Sample {
            v: Volt {
                prefix: Prefix::Milli,
                value: NumericValue::U16(millivolts),
            },
            i: Ampere {
                prefix: Prefix::Micro,
                value: NumericValue::I32(microamps),
            },
        }
    }

    #[test]
    fn four_samples() {
        // --8<-- [start:four]
        let items: Vec<Sample> = [3300, 3301, 3301, 3299]
            .into_iter()
            .zip([152_000, 152_002, 151_999, 152_001])
            .map(|(v, i)| sample(v, i))
            .collect();

        let bytes = Series::new(&items).to_ww_bytes_owned().unwrap();
        assert_eq!(bytes, hex!("42 11 14 33 90 51 91 8a 00 04 a3 80 1c b0"));

        // Reading goes item by item, with no allocation.
        let back: Vec<Sample> = Series::<Sample>::from_ww_bytes(&bytes)
            .unwrap()
            .iter()
            .collect();
        assert_eq!(back, items);
        // --8<-- [end:four]
    }

    #[test]
    fn size_against_a_list() {
        // --8<-- [start:steady]
        // 100 samples of a steady signal: the voltage within 1 mV, the current within 2 uA.
        let items: Vec<Sample> = (0..100)
            .map(|k| sample(3300 + (k % 3) as u16, 152_000 + (k % 5) as i32))
            .collect();
        let list = ser_len(&RefVec::Slice { slice: &items });
        let series = ser_len(&Series::new(&items));
        assert_eq!((list, series), (902, 91));
        // --8<-- [end:steady]

        // --8<-- [start:by_count]
        // The same signal cut to the first `n` samples: (n, list, series).
        let sizes: Vec<(usize, usize, usize)> = [1, 2, 4, 8, 16, 32, 64]
            .into_iter()
            .map(|n| {
                let part = &items[..n];
                let list = ser_len(&RefVec::Slice { slice: part });
                (n, list, ser_len(&Series::new(part)))
            })
            .collect();
        assert_eq!(
            sizes,
            [
                (1, 10, 10),
                (2, 19, 13),
                (4, 37, 13),
                (8, 73, 17),
                (16, 145, 24),
                (32, 289, 36),
                (64, 578, 62),
            ]
        );
        // --8<-- [end:by_count]
    }

    #[test]
    fn owned_round_trip() {
        let items = vec![sample(1, 2), sample(3, 4)];
        let bytes = Series::new(&items).to_ww_bytes_owned().unwrap();
        let owned = SeriesOwned::<Sample>::from_ww_bytes_owned(&bytes).unwrap();
        assert_eq!(owned.0, items);
        assert!(<Sample as SeriesColumns>::MAX_ITEM_BITS.is_some());
    }
}

mod store {
    use super::*;
    use shrink_wrap::series::{
        DeltaPacked, SeriesCells, SeriesStore, empty_cells, write_store_series,
    };

    // --8<-- [start:reading]
    #[derive_shrink_wrap(borrowed, owned, series(cells), derive(Clone, Copy, Debug, PartialEq))]
    pub struct Reading {
        pub time: u32,
        pub value: i16,
    }
    // --8<-- [end:reading]

    fn reading(k: usize) -> Reading {
        Reading {
            time: 1_000 + 10 * k as u32,
            value: 500 + (k % 3) as i16,
        }
    }

    #[test]
    fn collect_and_write() {
        // --8<-- [start:store]
        // Room for 32 readings: one array per field. Put it in a static on a device.
        let mut store = Reading::empty_store::<32>();
        for k in 0..32 {
            Reading::set(&mut store, k, &reading(k));
        }
        assert_eq!(Reading::get(&store, 5), reading(5));
        // --8<-- [end:store]

        // --8<-- [start:store_write]
        // Write the batch column by column, straight from the arrays.
        let mut buf = [0; 256];
        let mut wr = BufWriter::new(&mut buf);
        let written = write_store_series::<Reading, _, 32>(&mut wr, &store, 0..32, &DeltaPacked);
        assert_eq!(written, Ok(true));
        let bytes = wr.finish_and_take().unwrap();

        // The same bytes as the series of the items.
        let items: Vec<Reading> = (0..32).map(reading).collect();
        let mut again = [0; 256];
        assert_eq!(
            Series::with_policy(&items, DeltaPacked)
                .to_ww_bytes(&mut again)
                .unwrap(),
            bytes
        );
        // --8<-- [end:store_write]
    }

    #[test]
    fn cells_shared_with_an_interrupt() {
        // --8<-- [start:cells]
        // All zero bytes are a valid, empty set of cells, so this can be a `static`.
        let cells = empty_cells::<Reading, 8>();

        // One context puts rows with relaxed stores, through a shared reference.
        for k in 0..8 {
            Reading::put(&cells, k, &reading(k));
        }

        // Another context copies the rows it wants into a store.
        let mut store = Reading::empty_store::<8>();
        Reading::copy_rows(&cells, 0, &mut store, 0, 8);
        assert_eq!(Reading::get(&store, 7), reading(7));
        // --8<-- [end:cells]
    }

    #[test]
    fn size_bound() {
        // --8<-- [start:bound]
        // The most 32 readings can take, whatever they hold.
        let bound = Series::<Reading>::max_bytes(32);
        assert_eq!(bound, Some(244));

        let items: Vec<Reading> = (0..32).map(reading).collect();
        let used = ser_len(&Series::new(&items));
        assert_eq!(used, 20);
        // --8<-- [end:bound]
    }
}
