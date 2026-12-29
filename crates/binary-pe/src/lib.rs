//! RAVEL `binary-pe` — PE32/PE32+ and COFF object parser (TASK-02.03.*).
//!
//! Normalisation (App. B.2): section `address()` from `object` is already
//! the PE RVA; the preferred base is the optional-header image base (0 for
//! COFF objects). Entry RVA comes from AddressOfEntryPoint. Imports and
//! exports become symbols (`binding=import/export`); COFF `.obj` symbols
//! keep their storage-class binding. A debug directory (PDB reference) is
//! *recorded as a note* — PDB parsing is deferred (PLAN §7, research).

use app_domain::{AddressSpace, SectionRecord, SymbolRecord};
use binary_formats::{check_count, parser_meta, BinaryFormat, ParsedBinary};
use object::{Object, ObjectSection, ObjectSymbol};
use shared_types::{AddressSpaceId, Confidence, ImageId, Limits, RavelError, Rva};

/// PE/COFF format implementation.
pub struct PeFormat;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn parse_err(msg: String) -> RavelError {
    RavelError::Parse {
        kind: "pe".into(),
        offset: None,
        msg,
    }
}

fn pe_image_base<'d>(file: &object::File<'d, &'d [u8]>) -> u64 {
    // Object::relative_address_base is the PE image base (0 for COFF).
    file.relative_address_base()
}

impl BinaryFormat for PeFormat {
    fn id(&self) -> &'static str {
        "pe"
    }

    fn sniff(&self, bytes: &[u8]) -> Option<u16> {
        // MZ header + PE signature at e_lfanew (offset 0x3c, u32 LE).
        if bytes.len() >= 0x40 && &bytes[0..2] == b"MZ" {
            let pe_off = u32::from_le_bytes([bytes[0x3c], bytes[0x3d], bytes[0x3e], bytes[0x3f]]);
            let pe_off = pe_off as usize;
            if pe_off + 4 <= bytes.len() && &bytes[pe_off..pe_off + 4] == b"PE\0\0" {
                return Some(90);
            }
            return None;
        }
        // COFF object: known machine, sane counts, no optional header.
        if bytes.len() >= 20 {
            let machine = u16::from_le_bytes([bytes[0], bytes[1]]);
            let known = matches!(machine, 0x8664 | 0x014c | 0xaa64 | 0x01c0 | 0x01c4 | 0x0200);
            let n_sections = u16::from_le_bytes([bytes[2], bytes[3]]);
            let opt_size = u16::from_le_bytes([bytes[16], bytes[17]]);
            if known && (1..=96).contains(&n_sections) && opt_size == 0 {
                return Some(60);
            }
        }
        None
    }

    fn parse(
        &self,
        image_id: ImageId,
        space_id: AddressSpaceId,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<ParsedBinary, RavelError> {
        let file = object::File::parse(bytes)
            .map_err(|e| parse_err(format!("object refused PE/COFF: {e}")))?;
        let is_coff = matches!(file, object::File::Coff(_) | object::File::CoffBig(_));
        if !matches!(
            file,
            object::File::Pe32(_) | object::File::Pe64(_) | object::File::Coff(_) | object::File::CoffBig(_)
        ) {
            return Err(RavelError::Unsupported {
                feature: "pe parser".into(),
                reason: "object parsed a non-PE/COFF file in the PE slot".into(),
            });
        }

        let base = pe_image_base(&file);
        let to_rva = |va_or_rva: u64| -> Rva {
            // object reports PE section/symbol addresses as RVAs already;
            // VA-shaped values (>= base, base != 0) are rebased defensively.
            if base != 0 && va_or_rva >= base {
                Rva(va_or_rva - base)
            } else {
                Rva(va_or_rva)
            }
        };

        let mut arch = match file.architecture() {
            object::Architecture::X86_64 => Some("x86_64".into()),
            object::Architecture::I386 => Some("x86".into()),
            object::Architecture::Aarch64 | object::Architecture::Aarch64_Ilp32 => {
                Some("aarch64".into())
            }
            object::Architecture::Arm => Some("arm".into()),
            other => Some(format!("{other:?}").to_lowercase()),
        };
        // LE MIPS/PPC: no provider variant yet — suffix so disassembly
        // refuses honestly instead of mis-decoding with the BE engine.
        let mut endian_note: Option<String> = None;
        if let Some(a) = &arch {
            if matches!(a.as_str(), "mips" | "mips64" | "powerpc" | "powerpc64")
                && file.is_little_endian()
            {
                endian_note = Some(format!(
                    "little-endian {a} image: no LE provider yet (arch recorded as {a}le)"
                ));
                arch = Some(format!("{a}le"));
            }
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
        for sec in &raw_sections {
            let name = sec.name().unwrap_or_default().to_string();
            let (file_off, file_size) = sec.file_range().map(|(o, s)| (o, s)).unwrap_or((0, 0));
            // COFF characteristics: MEM_READ=0x40000000, MEM_WRITE=0x80000000,
            // MEM_EXECUTE=0x20000000 (also in SectionFlags::Coff).
            let mut perms: u8 = 1;
            if let object::SectionFlags::Coff { characteristics } = sec.flags() {
                if characteristics & 0x8000_0000 != 0 {
                    perms |= 2;
                }
                if characteristics & 0x2000_0000 != 0 {
                    perms |= 4;
                }
            }
            if sec.kind() == object::SectionKind::Text {
                perms |= 4;
            }
            sections.push(SectionRecord {
                image_id,
                name,
                rva: to_rva(sec.address()),
                vsize: sec.size(),
                file_off,
                file_size,
                perms,
                kind: match sec.kind() {
                    object::SectionKind::Text => "text".into(),
                    object::SectionKind::ReadOnlyData => "rodata".into(),
                    object::SectionKind::UninitializedData => "bss".into(),
                    _ => "data".into(),
                },
            });
        }

        let mut symbols: Vec<SymbolRecord> = Vec::new();
        // Static/COFF symbols.
        for sym in file.symbols() {
            let Ok(name) = sym.name() else { continue };
            if name.is_empty() {
                continue;
            }
            let kind = match sym.kind() {
                object::SymbolKind::Text => "function",
                object::SymbolKind::Data | object::SymbolKind::Tls => "object",
                _ => continue,
            };
            let addr = sym.address();
            symbols.push(SymbolRecord {
                image_id,
                rva: (addr != 0).then(|| to_rva(addr)),
                name: name.to_string(),
                demangled: None,
                kind: kind.into(),
                binding: if sym.is_undefined() {
                    "import"
                } else if sym.is_global() {
                    "global"
                } else {
                    "local"
                }
                .into(),
                meta: parser_meta("pe", VERSION, Confidence::Confirmed, "pe/coff symbol table"),
            });
        }
        // Imports (IAT entries; RVA is the thunk/slot address when known).
        for imp in file.imports().map_err(|e| parse_err(format!("pe imports: {e}")))? {
            let name = String::from_utf8_lossy(imp.name()).into_owned();
            if name.is_empty() {
                continue;
            }
            symbols.push(SymbolRecord {
                image_id,
                rva: None,
                name,
                demangled: None,
                kind: "function".into(),
                binding: "import".into(),
                meta: parser_meta("pe", VERSION, Confidence::Confirmed, "pe import directory"),
            });
        }
        // Exports.
        for exp in file.exports().map_err(|e| parse_err(format!("pe exports: {e}")))? {
            let name = String::from_utf8_lossy(exp.name()).into_owned();
            if name.is_empty() {
                continue;
            }
            symbols.push(SymbolRecord {
                image_id,
                rva: Some(to_rva(exp.address())),
                name,
                demangled: None,
                kind: "function".into(),
                binding: "export".into(),
                meta: parser_meta("pe", VERSION, Confidence::Confirmed, "pe export directory"),
            });
        }

        check_count("symbols", limits.max_symbols, symbols.len() as u64)?;

        let entry = file.entry();
        let mut notes: Vec<String> = Vec::new();
        if let Some(note) = endian_note {
            notes.push(note);
        }
        match file.pdb_info() {
            Ok(Some(codeview)) => {
                let pdb_path = String::from_utf8_lossy(codeview.path()).into_owned();
                notes.push(format!(
                    "PE debug directory references PDB {pdb_path:?} (recorded only; PDB parsing deferred to PHASE-11)"
                ));
            }
            Ok(None) => {}
            Err(e) => notes.push(format!("PE debug directory unreadable: {e}")),
        }
        if is_coff {
            notes.push("COFF object file (no image base/entry)".into());
        }

        Ok(ParsedBinary {
            format: if is_coff { "coff".into() } else { "pe".into() },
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
            dwarf_present: false,
            notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_mz_and_coff() {
        let f = PeFormat;
        let mut mz = vec![0u8; 0x90];
        mz[0] = b'M';
        mz[1] = b'Z';
        mz[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        mz[0x80..0x84].copy_from_slice(b"PE\0\0");
        assert_eq!(f.sniff(&mz), Some(90));
        mz[0x80] = b'X';
        assert_eq!(f.sniff(&mz), None);
        // COFF x86_64 object header shape.
        let mut coff = vec![0u8; 20];
        coff[0..2].copy_from_slice(&0x8664u16.to_le_bytes());
        coff[2..4].copy_from_slice(&3u16.to_le_bytes());
        assert_eq!(f.sniff(&coff), Some(60));
    }
}
