//! Build the native probe translation units from real source files:
//! `native/ravel_probe.cpp` (C++ kernels) and `native/ravel_crc32.c`
//! (pure-C kernel), both behind a plain C ABI. Sources live on disk so they
//! can be audited, fuzzed, and compiled standalone like production native
//! code (ADR-0013, PLAN-C-CPP NCC-00); nothing native is embedded as a
//! Rust string anymore.
//!
//! Mandatory profiles (NCC-00.02):
//! - C: C11, warnings as errors.
//! - C++: C++17, warnings as errors, exceptions and RTTI disabled,
//!   default symbol visibility hidden (only symbols reached by the Rust
//!   static link remain linkable; nothing extra is exported dynamically).

use std::env;

fn target_is_windows() -> bool {
    env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows")
}

fn main() {
    println!("cargo:rerun-if-env-changed=RAVEL_SANITIZE");
    println!("cargo:rerun-if-changed=native/ravel_probe.cpp");
    println!("cargo:rerun-if-changed=native/ravel_graph.cpp");
    println!("cargo:rerun-if-changed=native/ravel_debug_linux.cpp");
    println!("cargo:rerun-if-changed=native/ravel_crc32.c");
    println!("cargo:rerun-if-changed=native/ravel_checksums.c");
    println!("cargo:rerun-if-changed=native/ravel_strings.c");
    println!("cargo:rerun-if-changed=native/ravel_probe.h");

    // Opt-in sanitizer build (NCC-00.04): RAVEL_SANITIZE=1 instruments the
    // native TUs with ASan+UBSan and forwards the flags to the final link.
    // Off by default; CI's native-sanitizer job turns it on.
    let sanitize = env::var_os("RAVEL_SANITIZE").is_some_and(|value| value != "0");

    let mut cpp = cc::Build::new();
    cpp.cpp(true)
        .std("c++17")
        .warnings(true)
        .include("native")
        .file("native/ravel_probe.cpp");
    if target_is_windows() {
        cpp.flag("/WX").flag("/W4").flag("/EHs-c-").flag("/GR-");
    } else {
        cpp.flag_if_supported("-Werror")
            .flag_if_supported("-fno-exceptions")
            .flag_if_supported("-fno-rtti")
            .flag_if_supported("-fvisibility=hidden");
    }
    if sanitize && !target_is_windows() {
        cpp.flag("-fsanitize=address,undefined").flag("-g");
        println!("cargo:rustc-link-arg=-lasan");
        println!("cargo:rustc-link-arg=-lubsan");
    }
    cpp.compile("ravel_probe");

    let mut graph = cc::Build::new();
    graph
        .cpp(true)
        .std("c++17")
        .warnings(true)
        .include("native")
        .file("native/ravel_graph.cpp");
    if target_is_windows() {
        graph.flag("/WX").flag("/W4").flag("/EHs-c-").flag("/GR-");
    } else {
        graph
            .flag_if_supported("-Werror")
            .flag_if_supported("-fno-exceptions")
            .flag_if_supported("-fno-rtti")
            .flag_if_supported("-fvisibility=hidden");
        if sanitize {
            graph.flag("-fsanitize=address,undefined").flag("-g");
        }
    }
    graph.compile("ravel_graph");

    let mut c = cc::Build::new();
    c.std("c11")
        .warnings(true)
        .include("native")
        .file("native/ravel_crc32.c");
    if target_is_windows() {
        c.flag("/WX").flag("/W4");
    } else {
        c.flag_if_supported("-Werror")
            .flag_if_supported("-fvisibility=hidden");
    }
    if sanitize && !target_is_windows() {
        c.flag("-fsanitize=address,undefined").flag("-g");
    }
    c.compile("ravel_crc32");

    let mut checksums = cc::Build::new();
    checksums
        .std("c11")
        .warnings(true)
        .include("native")
        .file("native/ravel_checksums.c");
    if target_is_windows() {
        checksums.flag("/WX").flag("/W4");
    } else {
        checksums.flag_if_supported("-Werror").flag_if_supported("-fvisibility=hidden");
        if sanitize {
            checksums.flag("-fsanitize=address,undefined").flag("-g");
        }
    }
    checksums.compile("ravel_checksums");

    // Linux-only debug helper (NCC-09.02); other hosts get the typed
    // unsupported-platform error from the Rust wrappers instead.
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        let mut dbg = cc::Build::new();
        dbg.cpp(true)
            .std("c++17")
            .warnings(true)
            .include("native")
            .file("native/ravel_debug_linux.cpp")
            .flag_if_supported("-Werror")
            .flag_if_supported("-fno-exceptions")
            .flag_if_supported("-fno-rtti")
            .flag_if_supported("-fvisibility=hidden");
        if sanitize {
            dbg.flag("-fsanitize=address,undefined").flag("-g");
        }
        dbg.compile("ravel_debug_linux");
    }

    let mut strings = cc::Build::new();
    strings
        .std("c11")
        .warnings(true)
        .include("native")
        .file("native/ravel_strings.c");
    if target_is_windows() {
        strings.flag("/WX").flag("/W4");
    } else {
        strings.flag_if_supported("-Werror").flag_if_supported("-fvisibility=hidden");
        if sanitize {
            strings.flag("-fsanitize=address,undefined").flag("-g");
        }
    }
    strings.compile("ravel_strings");
}
