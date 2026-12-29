//! PHASE-01 spike build: compile the embedded C++ probe TU behind a C ABI.
//!
//! The C++ source lives inline only for this spike so the seam experiment
//! stays in three files; PHASE-04 replaces this with a reviewed native
//! build owner (CMake or cc) per ADR-0013.

use std::env;
use std::fs;
use std::path::PathBuf;

const PROBE_CPP: &str = r#"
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
