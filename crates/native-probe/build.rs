//! PHASE-01 spike build: compile the embedded C++ probe TU behind a C ABI.
//!
//! The C++ source lives inline only for this spike so the seam experiment
//! stays in three files; PHASE-04 replaces this with a reviewed native
//! build owner (CMake or cc) per ADR-0013.

use std::env;
use std::fs;
use std::path::PathBuf;

const PROBE_CPP: &str = r#"
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <new>

extern "C" {

uint32_t ravel_probe_abi_version() {
    return 1u;
}

int32_t ravel_probe_sum_i64(const int64_t* data, uint64_t len, int64_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    __int128 acc = 0;
    for (uint64_t i = 0; i < len; ++i) {
        acc += static_cast<__int128>(data[i]);
    }
    if (acc > INT64_MAX || acc < INT64_MIN) {
        return -3;
    }
    *out = static_cast<int64_t>(acc);
    return 0;
}

int32_t ravel_probe_fnv1a32(const uint8_t* data, uint64_t len, uint32_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    uint32_t h = 2166136261u;
    for (uint64_t i = 0; i < len; ++i) {
        h ^= static_cast<uint32_t>(data[i]);
        h *= 16777619u;
    }
    *out = h;
    return 0;
}

struct ProbeCtx {
    uint64_t calls = 0;
};

ProbeCtx* ravel_probe_create() {
    return new (std::nothrow) ProbeCtx();
}

void ravel_probe_destroy(ProbeCtx* ctx) {
    delete ctx;
}

int32_t ravel_probe_context_sum(ProbeCtx* ctx, const int64_t* data, uint64_t len, int64_t* out) {
    if (ctx == nullptr) {
        return -4;
    }
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    __int128 acc = 0;
    for (uint64_t i = 0; i < len; ++i) {
        acc += static_cast<__int128>(data[i]);
    }
    if (acc > INT64_MAX || acc < INT64_MIN) {
        return -3;
    }
    ctx->calls += 1;
    *out = static_cast<int64_t>(acc);
    return 0;
}

int32_t ravel_probe_context_fnv1a32(ProbeCtx* ctx, const uint8_t* data, uint64_t len, uint32_t* out) {
    if (ctx == nullptr) {
        return -4;
    }
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    uint32_t h = 2166136261u;
    for (uint64_t i = 0; i < len; ++i) {
        h ^= static_cast<uint32_t>(data[i]);
        h *= 16777619u;
    }
    ctx->calls += 1;
    *out = h;
    return 0;
}

uint64_t ravel_probe_context_calls(const ProbeCtx* ctx) {
    return ctx == nullptr ? 0 : ctx->calls;
}

int32_t ravel_probe_entropy_milli(const uint8_t* data, uint64_t len, uint32_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if (len > 0 && data == nullptr) {
        return -2;
    }
    if (len == 0) {
        *out = 0;
        return 0;
    }
    uint64_t counts[256] = {};
    for (uint64_t i = 0; i < len; ++i) {
        counts[data[i]] += 1;
    }
    double entropy = 0.0;
    for (int b = 0; b < 256; ++b) {
        if (counts[b] == 0) {
            continue;
        }
        const double p = static_cast<double>(counts[b]) / static_cast<double>(len);
        entropy -= p * (std::log(p) / std::log(2.0));
    }
    long rounded = std::lround(entropy * 1000.0);
    if (rounded < 0) {
        rounded = 0;
    }
    if (rounded > 8000) {
        rounded = 8000;
    }
    *out = static_cast<uint32_t>(rounded);
    return 0;
}

// Boyer-Moore-Horspool substring search. Returns 0 with *out = first match
// index, 1 when the needle is absent, or a negative contract error.
int32_t ravel_probe_find_substring(const uint8_t* haystack, uint64_t hay_len,
                                   const uint8_t* needle, uint64_t needle_len,
                                   uint64_t* out) {
    if (out == nullptr) {
        return -1;
    }
    if ((hay_len > 0 && haystack == nullptr) || (needle_len > 0 && needle == nullptr)) {
        return -2;
    }
    if (needle_len == 0) {
        *out = 0;
        return 0;
    }
    if (needle_len > hay_len) {
        return 1;
    }
    uint64_t shift[256];
    for (int b = 0; b < 256; ++b) {
        shift[b] = needle_len;
    }
    for (uint64_t i = 0; i + 1 < needle_len; ++i) {
        shift[needle[i]] = needle_len - 1 - i;
    }
    uint64_t i = 0;
    const uint64_t last_start = hay_len - needle_len;
    while (i <= last_start) {
        int64_t j = static_cast<int64_t>(needle_len) - 1;
        while (j >= 0 && needle[static_cast<size_t>(j)] == haystack[i + static_cast<size_t>(j)]) {
            --j;
        }
        if (j < 0) {
            *out = i;
            return 0;
        }
        i += shift[haystack[i + needle_len - 1]];
    }
    return 1;
}

}  // extern "C"
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR set by cargo"));
    let source_path = out_dir.join("ravel_probe.cpp");
    fs::write(&source_path, PROBE_CPP).expect("write probe C++ source");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .warnings(true)
        .file(&source_path)
        .compile("ravel_probe");
}
