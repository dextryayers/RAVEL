//! Build the native probe translation unit from the real source file
//! `native/ravel_probe.cpp` (C++ kernels behind a plain C ABI). The source
//! lives on disk so it can
//! be audited, fuzzed, and compiled standalone like production native code
//! (ADR-0013); nothing native is embedded as a Rust string anymore.

fn main() {
    println!("cargo:rerun-if-changed=native/ravel_probe.cpp");
    println!("cargo:rerun-if-changed=native/ravel_probe.h");

    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .warnings(true)
        .include("native")
        .file("native/ravel_probe.cpp")
        .compile("ravel_probe");
}
