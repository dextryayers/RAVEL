//! RAVEL `binary-elf` — ELF32/ELF64 parser (TASK-02.02.*, PLAN §7).
//!
//! Normalisation (App. B.2): preferred base = lowest PT_LOAD-style segment
//! address page-aligned down (0 for PIE); every section/symbol/entry VA is
//! stored as RVA = VA − base. Symbols come from `.symtab` **and** `.dynsym`
//! (stripped binaries only expose the latter — discovered in SPIKE-1);
//! DWARF subprograms (when `.debug_*` present) are appended as provenance
//! `Parser{dwarf}` symbols. All counts are LIMIT-checked before records
//! are built; malformed input is a typed `Parse` error.

mod dwarf;

use app_domain::{AddressSpace, SectionRecord, SymbolRecord};
use binary_formats::{check_count, parser_meta, BinaryFormat, ParsedBinary};
use object::{
    Object, ObjectSection, ObjectSegment, ObjectSymbol, SectionFlags, SymbolKind, SymbolScope,
};
use shared_types::{
    AddressSpaceId, Confidence, ImageId, Limits, RavelError, Rva,
};
use std::collections::HashMap;

/// ELF format implementation.
pub struct ElfFormat;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn parse_err(msg: String) -> RavelError {
    RavelError::Parse {
        kind: "elf".into(),
        offset: None,
        msg,
    }
}

/// Map `object::Architecture` to RAVEL normalised arch ids.
pub fn arch_id(arch: object::Architecture) -> Option<String> {
    use object::Architecture;
    let id = match arch {
        Architecture::X86_64 | Architecture::X86_64_X32 => "x86_64",
        Architecture::I386 => "x86",
        Architecture::Aarch64 | Architecture::Aarch64_Ilp32 => "aarch64",
        Architecture::Arm => "arm",
        Architecture::Riscv32 => "riscv32",
        Architecture::Riscv64 => "riscv64",
        Architecture::Mips => "mips",
        Architecture::Mips64 => "mips64",
        Architecture::PowerPc => "powerpc",
        Architecture::PowerPc64 => "powerpc64",
        Architecture::Sparc => "sparc",
        Architecture::Sparc64 => "sparc64",
        Architecture::S390x => "s390x",
        Architecture::LoongArch64 => "loongarch64",
        _ => return None,
    };
    Some(id.into())
}

fn section_kind_name(kind: object::SectionKind) -> &'static str {
    match kind {
        object::SectionKind::Text => "text",
        object::SectionKind::ReadOnlyData => "rodata",
        object::SectionKind::UninitializedData => "bss",
        object::SectionKind::Data => "data",
        object::SectionKind::Other => "other",
        _ => "data",
    }
}

fn section_perms<'d, S: ObjectSection<'d>>(sec: &S) -> u8 {
    // ELF sh_flags: WRITE=0x1, ALLOC=0x2, EXECINSTR=0x4.
    let mut perms: u8 = 0;
    if let SectionFlags::Elf { sh_flags } = sec.flags() {
        if sh_flags & 0x2 != 0 {
            perms |= 1;
        }
        if sh_flags & 0x1 != 0 {
            perms |= 2;
        }
        if sh_flags & 0x4 != 0 {
            perms |= 4;
        }
    }
    if perms == 0 && matches!(sec.kind(), object::SectionKind::Text) {
        perms = 5;
    }
    perms
}

fn symbol_binding<'d, S: ObjectSymbol<'d>>(sym: &S, dynamic: bool) -> &'static str {
    if sym.is_undefined() {
        if dynamic || sym.scope() == SymbolScope::Dynamic {
            "import"
        } else {
            "undefined"
        }
    } else if sym.is_global() && dynamic {
        "export"
    } else if sym.is_global() {
        "global"
    } else {
        "local"
    }
}

fn symbol_kind_name(kind: SymbolKind) -> Option<&'static str> {
    match kind {
        SymbolKind::Text => Some("function"),
        SymbolKind::Data | SymbolKind::Tls => Some("object"),
        SymbolKind::Label => Some("label"),
        SymbolKind::Unknown | SymbolKind::Section | SymbolKind::File => None,
        _ => Some("unknown"),
    }
}

impl BinaryFormat for ElfFormat {
    fn id(&self) -> &'static str {
        "elf"
    }

    fn sniff(&self, bytes: &[u8]) -> Option<u16> {
        if bytes.len() < 16 || bytes[0] != 0x7f || &bytes[1..4] != b"ELF" {
            return None;
        }
        // EI_CLASS (1=32-bit, 2=64-bit), EI_DATA (1=LE, 2=BE), EV_CURRENT=1.
        if !(bytes[4] == 1 || bytes[4] == 2) || !(bytes[5] == 1 || bytes[5] == 2) {
            return None;
        }
        Some(90)
    }

    fn parse(
        &self,
        image_id: ImageId,
        space_id: AddressSpaceId,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<ParsedBinary, RavelError> {
        let file = object::File::parse(bytes)
            .map_err(|e| parse_err(format!("object refused ELF: {e}")))?;
        if !matches!(file, object::File::Elf32(_) | object::File::Elf64(_)) {
            return Err(RavelError::Unsupported {
                feature: "elf parser".into(),
                reason: "object parsed a non-ELF file in the ELF slot".into(),
            });
        }

        let mut notes: Vec<String> = Vec::new();
        // Preferred base: lowest segment VA, page-aligned down (PIE => 0).
        let base = file
            .segments()
            .map(|s| s.address())
            .min()
            .map(|a| a & !0xfff)
            .unwrap_or(0);
        let to_rva = |va: u64| Rva(va.saturating_sub(base));

        let mut arch = arch_id(file.architecture());
        // Little-endian MIPS/PPC have no provider variant yet (BE engines
        // only): suffix the arch id so disassembly refuses honestly
        // instead of silently mis-decoding (architecture-support.md).
        if let Some(a) = &arch {
            if matches!(a.as_str(), "mips" | "mips64" | "powerpc" | "powerpc64")
                && file.is_little_endian()
            {
                notes.push(format!(
                    "little-endian {a} image: no LE provider yet (arch recorded as {a}le)"
                ));
                arch = Some(format!("{a}le"));
            }
        }
        if arch.is_none() {
            notes.push(format!(
                "unrecognised ELF architecture {:?} recorded as unknown",
                file.architecture()
            ));
        }

        let raw_sections: Vec<_> = file.sections().collect();
        check_count(
            "sections",
            limits.max_sections,
            raw_sections.len() as u64,
        )?;
        let relocation_count: u64 = raw_sections
            .iter()
            .map(|s| s.relocations().count() as u64)
            .sum();
        let mut sections: Vec<SectionRecord> = Vec::new();
        let mut dwarf_present = false;
        let mut dwarf_sections: HashMap<String, &[u8]> = HashMap::new();
        for sec in &raw_sections {
            let name = sec.name().unwrap_or_default().to_string();
            if name.starts_with(".debug_") {
                dwarf_present = true;
                if let Some((off, size)) = sec.file_range() {
                    let start = off as usize;
                    let end = start.saturating_add(size as usize);
                    if end <= bytes.len() {
                        dwarf_sections.insert(name.clone(), &bytes[start..end]);
                    }
                }
            }
            let (file_off, file_size) = sec
                .file_range()
                .map(|(o, s)| (o, s))
                .unwrap_or((0, 0));
            sections.push(SectionRecord {
                image_id,
                name,
                rva: to_rva(sec.address()),
                vsize: sec.size(),
                file_off,
                file_size,
                perms: section_perms(sec),
                kind: section_kind_name(sec.kind()).into(),
            });
        }

        let mut symbols: Vec<SymbolRecord> = Vec::new();
        for (dynamic, source) in [(false, "elf symtab"), (true, "elf dynsym")] {
            let iter: Vec<_> = if dynamic {
                file.dynamic_symbols().collect()
            } else {
                file.symbols().collect()
            };
            for sym in iter {
                let Some(kind) = symbol_kind_name(sym.kind()) else {
                    continue;
                };
                let Ok(name) = sym.name() else { continue };
                if name.is_empty() {
                    continue;
                }
                let addr = sym.address();
                symbols.push(SymbolRecord {
                    image_id,
                    rva: (addr != 0).then(|| to_rva(addr)),
                    name: name.to_string(),
                    demangled: None,
                    kind: kind.into(),
                    binding: symbol_binding(&sym, dynamic).into(),
                    meta: parser_meta(
                        "elf",
                        VERSION,
                        Confidence::Confirmed,
                        source,
                    ),
                });
            }
        }

        if dwarf_present {
            let little_endian = bytes.get(5) != Some(&2);
            let dwarf = dwarf::extract(&dwarf_sections, little_endian);
            if let Some(note) = dwarf.error_note {
                notes.push(note);
            }
            for (name, addr) in dwarf.subprograms {
                symbols.push(SymbolRecord {
                    image_id,
                    rva: (addr != 0).then(|| to_rva(addr)),
                    name,
                    demangled: None,
                    kind: "function".into(),
                    binding: "debug".into(),
                    meta: parser_meta(
                        "dwarf",
                        VERSION,
                        Confidence::High,
                        "DWARF subprogram (DW_AT_low_pc)",
                    ),
                });
            }
        }

        check_count("symbols", limits.max_symbols, symbols.len() as u64)?;

        let entry = file.entry();
        Ok(ParsedBinary {
            format: "elf".into(),
            arch,
            preferred_base: base,
            entry_rva: (entry != 0).then(|| to_rva(entry)),
            space: AddressSpace {
                id: space_id,
                image_id,
                name: "default".into(),
                base,
            },
            sections,
            symbols,
            relocation_count,
            dwarf_present,
            notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_requires_elf_magic_and_class() {
        let f = ElfFormat;
        assert_eq!(f.sniff(b"\x7fELF\x02\x01\x01\x00"), None); // too short? len=8 <16
        let mut ok = vec![0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(f.sniff(&ok), Some(90));
        ok[4] = 9;
        assert_eq!(f.sniff(&ok), None);
        ok[4] = 2;
        assert_eq!(f.sniff(b"MZ........"), None);
    }

    #[test]
    fn pie_preferred_base_is_zero_and_section_rvas_unshifted() {
        let bytes = include_bytes!("../../../fixtures/bin/hello-elf");
        let parsed = ElfFormat
            .parse(
                ImageId::new(),
                AddressSpaceId::new(),
                bytes,
                &Limits::default(),
            )
            .expect("fixture parses");
        assert_eq!(parsed.preferred_base, 0);
        assert_eq!(parsed.entry_rva, Some(Rva(0x1050)));
        let text = parsed
            .sections
            .iter()
            .find(|s| s.name == ".text")
            .expect(".text section present");
        assert_eq!(text.rva, Rva(0x1050));
    }

    #[test]
    fn host_garbage_is_typed_parse_error_never_panic() {
        let f = ElfFormat;
        let garbage = vec![0x7f, b'E', b'L', b'F', 2, 1, 1, 0];
        let mut buf = garbage.clone();
        buf.extend_from_slice(&[0xAA; 64]);
        let err = f
            .parse(ImageId::new(), AddressSpaceId::new(), &buf, &Limits::default())
            .expect_err("truncated ELF refused");
        assert!(matches!(err, RavelError::Parse { .. }), "{err:?}");
    }
}
