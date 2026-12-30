//! Build the native probe translation units from real source files:
//! `native/ravel_probe.cpp` (C++ kernels) and `native/ravel_crc32.c`
//! (pure-C kernel), both behind a plain C ABI. Sources live on disk so they
//! can be audited, fuzzed, and compiled standalone like production native
//! code (ADR-0013); nothing native is embedded as a Rust string anymore.

fn main() {
    println!("cargo:rerun-if-changed=native/ravel_probe.cpp");
    println!("cargo:rerun-if-changed=native/ravel_crc32.c");
    println!("cargo:rerun-if-changed=native/ravel_probe.h");

    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .warnings(true)
        .include("native")
        .file("native/ravel_probe.cpp")
        .compile("ravel_probe");

    cc::Build::new()
        .warnings(true)
        .include("native")
        .file("native/ravel_crc32.c")
        .compile("ravel_crc32");
}
