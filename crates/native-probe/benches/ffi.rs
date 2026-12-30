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

fn rust_entropy_milli(bytes: &[u8]) -> u32 {
    if bytes.is_empty() {
        return 0;
    }
    let mut counts = [0u64; 256];
    for byte in bytes {
        counts[usize::from(*byte)] += 1;
    }
    let len = bytes.len() as f64;
    let entropy: f64 = counts
        .iter()
        .filter(|count| **count > 0)
        .map(|count| {
            let p = *count as f64 / len;
            -p * p.log2()
        })
        .sum();
    (entropy * 1000.0).round() as u32
}

fn rust_crc32(bytes: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, entry) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *entry = c;
    }
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in bytes {
        crc = table[((crc ^ u32::from(*byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn rust_adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b): (u32, u32) = (1, 0);
    for chunk in bytes.chunks(5552) {
        for byte in chunk {
            a += u32::from(*byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

fn rust_histogram(bytes: &[u8]) -> [u64; 256] {
    let mut counts = [0u64; 256];
    for byte in bytes {
        counts[usize::from(*byte)] += 1;
    }
    counts
}

fn rust_find(haystack: &[u8], needle: &[u8]) -> Option<u64> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|index| index as u64)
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

    // RE-relevant kernels: section entropy + signature substring search over
    // a 1 MiB buffer (needle planted near the end).
    let mut big: Vec<u8> = (0..1024 * 1024u32).map(|i| (i % 251) as u8).collect();
    let needle: &[u8] = b"RAVEL-ANCHOR-PATTERN";
    let plant_at = big.len() - 4096;
    big[plant_at..plant_at + needle.len()].copy_from_slice(needle);
    const BIG_ITERS: usize = 200;

    let expected_entropy = rust_entropy_milli(&big);
    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = native_probe::probe_entropy_milli(black_box(&big)).expect("native entropy");
        assert_eq!(got, expected_entropy);
    }
    println!("native entropy (1 MiB) x{BIG_ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = black_box(rust_entropy_milli(black_box(&big)));
        assert_eq!(got, expected_entropy);
    }
    println!("rust   entropy (1 MiB) x{BIG_ITERS}: {:.2} ms", ms(start));

    let expected_at = rust_find(&big, needle);
    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = native_probe::probe_find_substring(black_box(&big), black_box(needle))
            .expect("native find");
        assert_eq!(got, expected_at);
    }
    println!("native find (1 MiB, BMH) x{BIG_ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = black_box(rust_find(black_box(&big), black_box(needle)));
        assert_eq!(got, expected_at);
    }
    println!("rust   find (1 MiB, naive windows) x{BIG_ITERS}: {:.2} ms", ms(start));

    let expected_crc = rust_crc32(&big);
    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = native_probe::probe_crc32(black_box(&big)).expect("native crc32");
        assert_eq!(got, expected_crc);
    }
    println!("native crc32 (1 MiB, C) x{BIG_ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = black_box(rust_crc32(black_box(&big)));
        assert_eq!(got, expected_crc);
    }
    println!("rust   crc32 (1 MiB, table) x{BIG_ITERS}: {:.2} ms", ms(start));

    let expected_adler = rust_adler32(&big);
    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = native_probe::probe_adler32(black_box(&big)).expect("native adler32");
        assert_eq!(got, expected_adler);
    }
    println!("native adler32 (1 MiB, C) x{BIG_ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = black_box(rust_adler32(black_box(&big)));
        assert_eq!(got, expected_adler);
    }
    println!("rust   adler32 (1 MiB) x{BIG_ITERS}: {:.2} ms", ms(start));

    let expected_hist = rust_histogram(&big);
    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = native_probe::probe_byte_histogram(black_box(&big)).expect("native histogram");
        assert_eq!(got, expected_hist);
    }
    println!("native histogram (1 MiB, C) x{BIG_ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..BIG_ITERS {
        let got = black_box(rust_histogram(black_box(&big)));
        assert_eq!(got, expected_hist);
    }
    println!("rust   histogram (1 MiB) x{BIG_ITERS}: {:.2} ms", ms(start));
    println!("ffi bench OK");
}
