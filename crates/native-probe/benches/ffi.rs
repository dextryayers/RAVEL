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

fn rust_find_all(haystack: &[u8], needle: &[u8]) -> Vec<u64> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return Vec::new();
    }
    haystack
        .windows(needle.len())
        .enumerate()
        .filter(|(_, window)| *window == needle)
        .map(|(index, _)| index as u64)
        .collect()
}

fn rust_ac_naive(haystack: &[u8], patterns: &[&[u8]]) -> Vec<(u64, u64)> {
    let mut hits = Vec::new();
    for (pattern_idx, pattern) in patterns.iter().enumerate() {
        for offset in rust_find_all(haystack, pattern) {
            hits.push((offset, pattern_idx as u64));
        }
    }
    hits.sort();
    hits
}

fn rust_entropy_windows(bytes: &[u8], window: usize, stride: usize) -> Vec<u32> {
    if window == 0 || bytes.len() < window {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start + window <= bytes.len() {
        out.push(rust_entropy_milli(&bytes[start..start + window]));
        start += stride;
    }
    out
}

fn rust_fingerprint(tokens: &[&str], edges: &[(u32, u32)], strings: &[&str]) -> u64 {
    fn mix(hash: &mut u64, byte: u8) {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    fn mix_u64(hash: &mut u64, value: u64) {
        for shift in [0, 8, 16, 24, 32, 40, 48, 56] {
            mix(hash, ((value >> shift) & 0xFF) as u8);
        }
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    mix(&mut hash, b'T');
    for token in tokens {
        mix_u64(&mut hash, token.len() as u64);
        for byte in token.bytes() {
            mix(&mut hash, byte);
        }
    }
    let mut edge_set: Vec<(u32, u32)> = edges.to_vec();
    edge_set.sort_unstable();
    edge_set.dedup();
    mix(&mut hash, b'E');
    mix_u64(&mut hash, edge_set.len() as u64);
    for (from, to) in &edge_set {
        mix_u64(&mut hash, u64::from(*from));
        mix_u64(&mut hash, u64::from(*to));
    }
    let mut string_set: Vec<&str> = strings.to_vec();
    string_set.sort_unstable();
    string_set.dedup();
    mix(&mut hash, b'S');
    for value in &string_set {
        mix_u64(&mut hash, value.len() as u64);
        for byte in value.bytes() {
            mix(&mut hash, byte);
        }
    }
    hash
}

fn rust_fold(ops: &[(u32, u64, u64, u32)]) -> Vec<(u64, bool)> {
    ops.iter()
        .map(|&(kind, a, b, width)| {
            let mask: u64 = if width >= 64 { u64::MAX } else { (1u64 << width) - 1 };
            let (left, right) = (a & mask, b & mask);
            let folded = match kind {
                0 => Some(left.wrapping_add(right) & mask),
                1 => Some(left.wrapping_sub(right) & mask),
                2 => Some(left.wrapping_mul(right) & mask),
                3 => Some(left & right),
                4 => Some(left | right),
                5 => Some(left ^ right),
                6 if right < 128 => Some(((left as u128) << right) as u64 & mask),
                7 if right < 128 => Some(left >> right),
                7 => Some(0),
                _ => None,
            };
            folded.map_or((a, false), |value| (value, true))
        })
        .collect()
}

fn rust_dominators(edges: &[(u32, u32)], node_count: u32) -> Vec<Vec<u32>> {
    use std::collections::{BTreeSet, HashMap};
    let mut preds: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(from, to) in edges {
        preds.entry(to).or_default().push(from);
    }
    // reachable from 0
    let mut reach = BTreeSet::new();
    let mut stack = vec![0u32];
    reach.insert(0);
    while let Some(node) = stack.pop() {
        for &(from, to) in edges {
            if from == node && reach.insert(to) {
                stack.push(to);
            }
        }
    }
    let mut dom: Vec<BTreeSet<u32>> = (0..node_count)
        .map(|node| {
            if node == 0 {
                BTreeSet::from([0])
            } else if reach.contains(&node) {
                reach.clone()
            } else {
                BTreeSet::new()
            }
        })
        .collect();
    loop {
        let mut changed = false;
        for node in 1..node_count {
            if !reach.contains(&node) {
                continue;
            }
            let mut next: Option<BTreeSet<u32>> = None;
            if let Some(list) = preds.get(&node) {
                for pred in list {
                    if !reach.contains(pred) {
                        continue;
                    }
                    next = Some(match next {
                        None => dom[*pred as usize].clone(),
                        Some(current) => current.intersection(&dom[*pred as usize]).copied().collect(),
                    });
                }
            }
            if let Some(mut set) = next {
                set.insert(node);
                if set != dom[node as usize] {
                    dom[node as usize] = set;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    dom.into_iter().map(|set| set.into_iter().collect()).collect()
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

    const SMALL_ITERS: usize = 50;
    let expected_all = rust_find_all(&big, needle);
    let start = Instant::now();
    for _ in 0..SMALL_ITERS {
        let (got, truncated) =
            native_probe::probe_find_substring_all(black_box(&big), black_box(needle), 1024)
                .expect("native find all");
        assert_eq!(got, expected_all);
        assert!(!truncated);
    }
    println!("native find-all (1 MiB, BMH) x{SMALL_ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..SMALL_ITERS {
        let got = black_box(rust_find_all(black_box(&big), black_box(needle)));
        assert_eq!(got, expected_all);
    }
    println!("rust   find-all (1 MiB, naive windows) x{SMALL_ITERS}: {:.2} ms", ms(start));

    let patterns: [&[u8]; 3] = [b"RAVEL-ANCHOR-PATTERN", b"ANCHOR", b"PATTERN"];
    let expected_ac = rust_ac_naive(&big, &patterns);
    let start = Instant::now();
    for _ in 0..SMALL_ITERS {
        let (got, truncated) =
            native_probe::probe_aho_corasick(black_box(&big), &patterns, 4096)
                .expect("native ac");
        let mut sorted = got.clone();
        sorted.sort();
        assert_eq!(sorted, expected_ac);
        assert!(!truncated);
    }
    println!("native aho-corasick (1 MiB, 3 patterns) x{SMALL_ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..SMALL_ITERS {
        let got = black_box(rust_ac_naive(black_box(&big), &patterns));
        assert_eq!(got, expected_ac);
    }
    println!("rust   ac-naive (1 MiB, 3 patterns) x{SMALL_ITERS}: {:.2} ms", ms(start));

    let expected_windows = rust_entropy_windows(&big, 4096, 4096);
    let start = Instant::now();
    for _ in 0..SMALL_ITERS {
        let (got, truncated) =
            native_probe::probe_entropy_windows(black_box(&big), 4096, 4096, 4096)
                .expect("native windows");
        assert_eq!(got, expected_windows);
        assert!(!truncated);
    }
    println!("native entropy-windows (1 MiB/4KiB) x{SMALL_ITERS}: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..SMALL_ITERS {
        let got = black_box(rust_entropy_windows(black_box(&big), 4096, 4096));
        assert_eq!(got, expected_windows);
    }
    println!("rust   entropy-windows (1 MiB/4KiB) x{SMALL_ITERS}: {:.2} ms", ms(start));

    let tokens: Vec<String> = (0..512).map(|i| format!("op{i}")).collect();
    let token_refs: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let edges: Vec<(u32, u32)> = (0..511).map(|i| (i, i + 1)).collect();
    let strings: Vec<String> = (0..128).map(|i| format!("str-{i}")).collect();
    let string_refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    let expected_fp = rust_fingerprint(&token_refs, &edges, &string_refs);
    let start = Instant::now();
    for _ in 0..2000 {
        let got = native_probe::probe_structural_fingerprint(
            black_box(&token_refs),
            black_box(&edges),
            black_box(&string_refs),
        )
        .expect("native fingerprint");
        assert_eq!(got, expected_fp);
    }
    println!("native fingerprint (512 tok) x2000: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..2000 {
        let got = black_box(rust_fingerprint(black_box(&token_refs), black_box(&edges), black_box(&string_refs)));
        assert_eq!(got, expected_fp);
    }
    println!("rust   fingerprint (512 tok) x2000: {:.2} ms", ms(start));

    let ops: Vec<(u32, u64, u64, u32)> = (0..10_000u64)
        .map(|i| ((i % 8) as u32, i.wrapping_mul(0x9E37_79B9), i >> 3, 32))
        .collect();
    let expected_fold = rust_fold(&ops);
    let start = Instant::now();
    for _ in 0..200 {
        let got = native_probe::probe_fold_constants(black_box(&ops)).expect("native fold");
        assert_eq!(got, expected_fold);
    }
    println!("native fold-constants (10k ops, C++) x200: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..200 {
        let got = black_box(rust_fold(black_box(&ops)));
        assert_eq!(got, expected_fold);
    }
    println!("rust   fold-constants (10k ops) x200: {:.2} ms", ms(start));

    let chain: Vec<(u32, u32)> = (0..1999).map(|i| (i, i + 1)).collect();
    let expected_dom = rust_dominators(&chain, 2000);
    let start = Instant::now();
    for _ in 0..20 {
        let got = native_probe::probe_dominators(black_box(&chain), 2000, 0).expect("native dom");
        assert_eq!(got, expected_dom);
    }
    println!("native dominators (chain 2000) x20: {:.2} ms", ms(start));

    let start = Instant::now();
    for _ in 0..20 {
        let got = black_box(rust_dominators(black_box(&chain), 2000));
        assert_eq!(got, expected_dom);
    }
    println!("rust   dominators (chain 2000) x20: {:.2} ms", ms(start));
    println!("ffi bench OK");
}
