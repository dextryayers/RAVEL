//! Golden-fixture + malformed-corpus + fuzz-smoke tests (TASK-02.02.005,
//! 02.03.004, 02.04.003, 02.05.004). Fixtures are licence-clean self-built
//! binaries in `fixtures/bin/` (see `fixtures/src/hello.c`).

use binary_loader::{load_bytes, load_file, RawParams};
use shared_types::{Limits, ProjectId};

fn fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/bin")
        .join(name)
}

fn load_one(name: &str) -> binary_loader::LoadedImage {
    let bytes = std::fs::read(fixture_path(name)).expect("fixture readable");
    let limits = Limits::default();
    let mut out = load_bytes(&bytes, name, ProjectId::new(), &limits, None).expect("load fixture");
    assert_eq!(out.len(), 1, "{name} should load as one image");
    out.remove(0)
}

fn has_symbol(img: &binary_loader::LoadedImage, name: &str) -> bool {
    img.parsed.symbols.iter().any(|s| s.name == name)
}

#[test]
fn elf_unstripped_metadata_matches_reference_shape() {
    let img = load_one("hello-elf");
    assert_eq!(img.parsed.format, "elf");
    assert_eq!(img.image.arch.as_deref(), Some("x86_64"));
    assert!(img.image.entry_rva.is_some(), "entry present");
    assert!(
        img.parsed.sections.iter().any(|s| s.name == ".text" && s.is_executable()),
        "sections: {:?}",
        img.parsed.sections.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    // symtab: main defined; dynsym: printf import.
    assert!(has_symbol(&img, "main"), "main from symtab");
    assert!(
        img.parsed
            .symbols
            .iter()
            .any(|s| s.name == "printf" && s.binding == "import"),
        "printf import: {:?}",
        img.parsed
            .symbols
            .iter()
            .filter(|s| s.binding == "import")
            .map(|s| &s.name)
            .collect::<Vec<_>>()
    );
    // DWARF: helper_add is static (not in symtab exports) but present in DWARF.
    assert!(img.parsed.dwarf_present, "built with -g");
    assert!(
        img.parsed
            .symbols
            .iter()
            .any(|s| s.name == "helper_add" && s.binding == "debug"),
        "helper_add from DWARF: {:?} notes={:?}",
        img.parsed
            .symbols
            .iter()
            .filter(|s| s.name.contains("helper"))
            .map(|s| (&s.name, &s.binding))
            .collect::<Vec<_>>(),
        img.parsed.notes
    );
    // Strings: fixture token extracted with sane entropy.
    assert!(
        img.strings.iter().any(|s| s.text.contains("ravel-fixture-token")),
        "strings: {:?}",
        img.strings.iter().take(10).map(|s| &s.text).collect::<Vec<_>>()
    );
    for s in &img.strings {
        assert!(s.validate().is_ok(), "{s:?}");
    }
    assert_eq!(img.image.sha256.len(), 64);
}

#[test]
fn elf_stripped_keeps_dynsym_only() {
    let img = load_one("hello-elf-stripped");
    assert_eq!(img.parsed.format, "elf");
    assert!(
        !img.parsed
            .symbols
            .iter()
            .any(|s| s.name == "main" && s.rva.is_some()),
        "stripped: no defined main symbol"
    );
    assert!(
        img.parsed
            .symbols
            .iter()
            .any(|s| s.binding == "import"),
        "stripped keeps dynsym imports"
    );
    assert!(!img.parsed.dwarf_present);
}

#[test]
fn pe_and_coff_fixtures_parse() {
    let exe = load_one("hello-pe.exe");
    assert_eq!(exe.parsed.format, "pe");
    assert_eq!(exe.image.arch.as_deref(), Some("x86_64"));
    assert!(
        exe.parsed.sections.iter().any(|s| s.name == ".text"),
        "pe sections: {:?}",
        exe.parsed.sections.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert!(
        exe.parsed.symbols.iter().any(|s| s.binding == "import"),
        "pe imports present"
    );

    let obj = load_one("hello-coff.obj");
    assert_eq!(obj.parsed.format, "coff");
    assert!(
        obj.parsed.symbols.iter().any(|s| s.name.contains("main")),
        "coff symbols: {:?}",
        obj.parsed.symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
}

#[test]
fn mach_o_object_parses() {
    let img = load_one("hello-mach-o.o");
    assert_eq!(img.parsed.format, "mach-o");
    assert!(
        img.parsed
            .symbols
            .iter()
            .any(|s| s.name.contains("main")),
        "mach-o symbols: {:?}",
        img.parsed.symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
}

#[test]
fn archive_expands_members_and_raw_loads() {
    let bytes = std::fs::read(fixture_path("libhello.a")).expect("archive fixture");
    let out = load_bytes(&bytes, "libhello.a", ProjectId::new(), &Limits::default(), None)
        .expect("archive load");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].parsed.format, "elf");
    assert!(
        out[0].image.source_path.contains("hello-elf.o"),
        "member path: {}",
        out[0].image.source_path
    );

    let raw_bytes = std::fs::read(fixture_path("raw.bin")).expect("raw fixture");
    let params = RawParams {
        base: 0x0800_0000,
        arch: Some("arm".into()),
    };
    let out = load_bytes(&raw_bytes, "raw.bin", ProjectId::new(), &Limits::default(), Some(&params))
        .expect("raw load");
    assert_eq!(out[0].parsed.format, "raw");
    assert_eq!(out[0].parsed.sections[0].vsize, 512);
}

#[test]
fn load_file_and_unknown_and_truncated_are_typed() {
    let limits = Limits::default();
    let out = load_file(&fixture_path("hello-elf.o"), ProjectId::new(), &limits, None)
        .expect("load_file");
    assert_eq!(out.len(), 1);

    let err = load_bytes(
        b"this is not a binary file at all........",
        "notes.txt",
        ProjectId::new(),
        &limits,
        None,
    )
    .expect_err("unknown refused");
    assert_eq!(err.wire_code().as_str(), "UNSUPPORTED", "{err:?}");

    let elf = std::fs::read(fixture_path("hello-elf")).expect("elf fixture");
    for cut in [16usize, 48, 200, 1024] {
        let err = load_bytes(&elf[..cut], "trunc.elf", ProjectId::new(), &limits, None)
            .expect_err("truncated refused");
        assert!(
            matches!(
                err.wire_code().as_str(),
                "PARSE" | "UNSUPPORTED" | "LIMIT_EXCEEDED" | "STORE_ERROR"
            ),
            "cut={cut}: {err:?}"
        );
    }

    // Header with lying section sizes (flip bytes in first 128).
    let mut lying = elf.clone();
    for b in &mut lying[64..128] {
        *b ^= 0xFF;
    }
    let _ = load_bytes(&lying, "lying.elf", ProjectId::new(), &limits, None);
    // (Ok or typed Err both acceptable; panic is the failure mode.)
}

/// PLAN-1 PHASE-05 extension: the same seeded mutation discipline applied to
/// the PE and Mach-O fixtures (300 mutations each, never panic, caps hold).
#[test]
fn fuzz_smoke_pe_and_macho_mutations_never_panic() {
    let limits = Limits::default();
    for (name, seed) in [("hello-pe.exe", 0x5241_5645_4C32u64), ("hello-mach-o.o", 0x5241_5645_4C33u64)] {
        let base = std::fs::read(fixture_path(name)).expect("fixture readable");
        let mut state: u64 = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut next = move || {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            state.wrapping_mul(0x2545_F491_4F6C_DD1D)
        };
        let mut oks = 0u32;
        for _ in 0..300 {
            let mut buf = base.clone();
            let flips = 1 + (next() % 8) as usize;
            for _ in 0..flips {
                let idx = (next() as usize) % buf.len();
                buf[idx] ^= (next() as u8).max(1);
            }
            if next() % 4 == 0 && buf.len() > 32 {
                let cut = 16 + (next() as usize) % (buf.len() - 16);
                buf.truncate(cut);
            }
            if let Ok(loaded) = load_bytes(&buf, name, ProjectId::new(), &limits, None) {
                oks += 1;
                for img in &loaded {
                    assert_eq!(img.image.sha256.len(), 64);
                    assert!(img.parsed.symbols.len() as u64 <= limits.max_symbols);
                    assert!(img.parsed.sections.len() as u64 <= limits.max_sections);
                    assert!(img.strings.len() as u64 <= limits.max_strings);
                }
            }
        }
        assert!(oks > 0, "expected some mutated {name} fixtures to still parse");
    }
}

/// Deterministic mutation smoke (TASK-02.05.004): 600 seeded mutations of
/// the hello ELF must never panic; any Ok result must honour invariants.
/// The 10-minute fuzz campaign gate lives in PHASE-13 CI (PLAN §37).
#[test]
fn fuzz_smoke_mutations_never_panic() {
    let base = std::fs::read(fixture_path("hello-elf")).expect("elf fixture");
    let limits = Limits::default();
    let mut state: u64 = 0x5241_5645_4C31_u64.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = move || {
        // xorshift64*
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };
    let mut oks = 0u32;
    for _ in 0..600 {
        let mut buf = base.clone();
        let flips = 1 + (next() % 8) as usize;
        for _ in 0..flips {
            let idx = (next() as usize) % buf.len();
            buf[idx] ^= (next() as u8).max(1);
        }
        if next() % 4 == 0 {
            let cut = 16 + (next() as usize) % (buf.len() - 16);
            buf.truncate(cut);
        }
        if let Ok(loaded) = load_bytes(&buf, "fuzz.elf", ProjectId::new(), &limits, None) {
            oks += 1;
            for img in &loaded {
                assert_eq!(img.image.sha256.len(), 64);
                assert!(img.parsed.symbols.len() as u64 <= limits.max_symbols);
                assert!(img.parsed.sections.len() as u64 <= limits.max_sections);
                assert!(img.strings.len() as u64 <= limits.max_strings);
            }
        }
    }
    // Sanity: at least some mutations (tail flips) still parse.
    assert!(oks > 0, "expected some mutated ELFs to parse");
}
