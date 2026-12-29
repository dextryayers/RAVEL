//! PHASE-04 seam benchmark: native probe vs pure-Rust equivalents.
//! Custom harness (no criterion): prints timings; run `cargo bench -p native-probe`.
//! Numbers are dev-machine evidence for ADR-0013/0014-style adoption gates,
//! not release budgets (ratified in PHASE-18).

use std::hint::black_box;
use std::time::Instant;

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn rust_sum(values: &[i64]) -> i64 {
    values.iter().fold(0i64, |acc, value| acc.wrapping_add(*value))
}

fn rust_fnv1a32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 2_166_136_261;
    for byte in bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

fn main() {
    let values: Vec<i64> = (0..1024i64).map(|i| i % 97 - 48).collect();
    let bytes: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
    const ITERS: usize = 2000;

    let expected_sum = rust_sum(&values);
    let start = Instant::now();
    for _ in 0..ITERS {
        let got = native_probe::probe_sum(black_box(&values)).expect("native sum");
        assert_eq!(got, expected_sum);
    }
    println!("native sum (1024 i64) x{ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..ITERS {
        let got = black_box(rust_sum(black_box(&values)));
        assert_eq!(got, expected_sum);
    }
    println!("rust   sum (1024 i64) x{ITERS}: {:.2} ms", ms(start));

    let expected_hash = rust_fnv1a32(&bytes);
    let start = Instant::now();
    for _ in 0..ITERS {
        let got = native_probe::probe_fnv1a32(black_box(&bytes)).expect("native fnv");
        assert_eq!(got, expected_hash);
    }
    println!("native fnv1a32 (4096 B) x{ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..ITERS {
        let got = black_box(rust_fnv1a32(black_box(&bytes)));
        assert_eq!(got, expected_hash);
    }
    println!("rust   fnv1a32 (4096 B) x{ITERS}: {:.2} ms", ms(start));
    println!("ffi bench OK");
}
