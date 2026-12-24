//! An owned `Vec<T>` of plain numbers: the bulk read (SW-92) and write (SW-93) against the element by element passes
//! they replaced. Prints the median time of one `from_ww_bytes_owned` or `to_ww_bytes_owned` per case.

use shrink_wrap::BufWriterOwned;
use shrink_wrap::prelude::*;
use shrink_wrap_benchmarks::PassVec;
use std::hint::black_box;
use std::time::{Duration, Instant};

/// Rounds per case; the median of them is printed.
const ROUNDS: usize = 51;

/// The median time of `f`, each round long enough for the clock to resolve it.
fn median(mut f: impl FnMut()) -> Duration {
    let mut iterations = 1u32;
    loop {
        let start = Instant::now();
        for _ in 0..iterations {
            f();
        }
        if start.elapsed() >= Duration::from_millis(2) {
            break;
        }
        iterations *= 2;
    }
    let mut times: Vec<Duration> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..iterations {
                f();
            }
            start.elapsed() / iterations
        })
        .collect();
    times.sort();
    times[ROUNDS / 2]
}

fn case<T>(name: &str, values: &[T])
where
    T: SerializeShrinkWrapOwned + DeserializeShrinkWrapOwned + Clone,
{
    let bytes = values.to_vec().to_ww_bytes_owned().expect("a list writes");
    let pass = median(|| {
        let list = PassVec::<T>::from_ww_bytes_owned(black_box(&bytes)).expect("the list reads");
        black_box(list);
    });
    let bulk = median(|| {
        let list = Vec::<T>::from_ww_bytes_owned(black_box(&bytes)).expect("the list reads");
        black_box(list);
    });
    row(&format!("read {name}"), bytes.len(), pass, bulk);

    let values = values.to_vec();
    let pass = median(|| {
        let values = black_box(&values);
        let mut wr = BufWriterOwned::new();
        wr.write_rev_len(values.len()).expect("a length writes");
        for value in values {
            wr.write(value).expect("a number writes");
        }
        black_box(wr.finish_and_take().expect("a list writes"));
    });
    let bulk = median(|| {
        let written = black_box(&values).to_ww_bytes_owned();
        black_box(written.expect("a list writes"));
    });
    row(&format!("write {name}"), bytes.len(), pass, bulk);
}

fn row(name: &str, len: usize, pass: Duration, bulk: Duration) {
    println!(
        "| {name} | {len} | {} ns | {} ns | {:.0}x |",
        pass.as_nanos(),
        bulk.as_nanos(),
        pass.as_secs_f64() / bulk.as_secs_f64()
    );
}

fn main() {
    println!("| case | bytes | element by element | bulk | speed-up |");
    println!("| --- | ---: | ---: | ---: | ---: |");
    let bytes: Vec<u8> = (0..120 * 1024).map(|i| i as u8).collect();
    case("`Vec<u8>` of 120 KiB", &bytes);
    case("`Vec<u8>` of 256", &bytes[..256]);
    let words: Vec<u32> = (0..30 * 1024).collect();
    case("`Vec<u32>` of 120 KiB", &words);
    let floats: Vec<f64> = (0..15 * 1024).map(|i| f64::from(i) / 3.0).collect();
    case("`Vec<f64>` of 120 KiB", &floats);
}
