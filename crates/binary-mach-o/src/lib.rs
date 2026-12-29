//! RAVEL `binary-mach-o` — Mach-O 32/64 + fat parser (TASK-02.04.*).
//!
//! Fat binaries: PHASE-02 selects slice 0 and records the choice in
//! `notes` (analyst slice selection in the UI is PHASE-06 work). Preferred
//! base = `__TEXT` segment vmaddr when present, else the lowest segment;
//! symbols/imports/exports normalise to RVAs exactly like ELF/PE.

use app_domain::{AddressSpace, SectionRecord, SymbolRecord};
use binary_formats::{check_count, parser_meta, BinaryFormat, ParsedBinary};
use object::{Object, ObjectSection, ObjectSegment, ObjectSymbol};
use shared_types::{AddressSpaceId, Confidence, ImageId, Limits, RavelError, Rva};

/// Mach-O format implementation.
pub struct MachOFormat;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn parse_err(msg: String) -> RavelError {
    RavelError::Parse {
        kind: "mach-o".into(),
        offset: None,
        msg,
    }
}

const FAT_MAGIC: [u8; 4] = [0xCA, 0xFE, 0xBA, 0xBE];
const FAT_MAGIC_64: [u8; 4] = [0xCA, 0xFE, 0xBA, 0xBF];

fn u32_be(bytes: &[u8], off: usize) -> Option<u32> {
    bytes
        .get(off..off + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn u64_be(bytes: &[u8], off: usize) -> Option<u64> {
    bytes
        .get(off..off + 8)
        .map(|b| u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
}

/// If `bytes` is a fat binary, return (slice_bytes, note).
fn fat_slice(bytes: &[u8]) -> Option<(&[u8], String)> {
    let is64 = bytes.starts_with(&FAT_MAGIC_64);
    if !is64 && !bytes.starts_with(&FAT_MAGIC) {
        return None;
    }
    let nfat = u32_be(bytes, 4)? as usize;
    if nfat == 0 || nfat > 32 {
        return None;
    }
    // First arch entry with an in-bounds slice wins.
    for i in 0..nfat {
        let entry = 8 + i * if is64 { 32 } else { 20 };
        let (offset, size) = if is64 {
            (u64_be(bytes, entry + 8)?, u64_be(bytes, entry + 16)?)
        } else {
            (
                u64::from(u32_be(bytes, entry + 8)?),
                u64::from(u32_be(bytes, entry + 12)?),
            )
        };
        let (offset, size) = (offset as usize, size as usize);
        if let Some(slice) = bytes.get(offset..offset.checked_add(size)?) {
            return Some((
                slice,
                format!("fat binary: slice {i} of {nfat} selected (slice picker lands PHASE-06)"),
            ));
        }
    }
    None
}

impl BinaryFormat for MachOFormat {
    fn id(&self) -> &'static str {
        "mach-o"
    }

    fn sniff(&self, bytes: &[u8]) -> Option<u16> {
        if bytes.starts_with(&FAT_MAGIC) || bytes.starts_with(&FAT_MAGIC_64) {
            return Some(85);
        }
        // Thin magics: FE ED FA CE/CF (big-endian files) or CE/CF FA ED FE.
        let thin = matches!(
            &bytes[..4.min(bytes.len())],
            [0xFE, 0xED, 0xFA, 0xCE]
                | [0xFE, 0xED, 0xFA, 0xCF]
                | [0xCE, 0xFA, 0xED, 0xFE]
                | [0xCF, 0xFA, 0xED, 0xFE]
        );
        thin.then_some(90)
    }

    fn parse(
        &self,
        image_id: ImageId,
        space_id: AddressSpaceId,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<ParsedBinary, RavelError> {
        let mut notes: Vec<String> = Vec::new();
        let thin: &[u8] = match fat_slice(bytes) {
            Some((slice, note)) => {
                notes.push(note);
                slice
            }
            None => bytes,
        };
        let file = object::File::parse(thin)
            .map_err(|e| parse_err(format!("object refused Mach-O: {e}")))?;
        if !matches!(
            file,
            object::File::MachO32(_) | object::File::MachO64(_)
        ) {
            return Err(RavelError::Unsupported {
                feature: "mach-o parser".into(),
                reason: "object parsed a non-Mach-O thin image in the Mach-O slot".into(),
            });
        }

        // Preferred base: __TEXT vmaddr if present, else lowest segment.
        let mut text_base: Option<u64> = None;
        let mut lowest: Option<u64> = None;
        for seg in file.segments() {
            let addr = seg.address();
            if addr == 0 {
                continue;
            }
            lowest = Some(lowest.map_or(addr, |m: u64| m.min(addr)));
            if seg.name().ok().flatten() == Some("__TEXT") {
                text_base = Some(addr);
            }
        }
        let base = text_base.or(lowest).unwrap_or(0);
        let to_rva = |va: u64| Rva(va.saturating_sub(base));

        let arch = match file.architecture() {
            object::Architecture::X86_64 => Some("x86_64".into()),
            object::Architecture::I386 => Some("x86".into()),
            object::Architecture::Aarch64 | object::Architecture::Aarch64_Ilp32 => {
                Some("aarch64".into())
            }
            object::Architecture::Arm => Some("arm".into()),
            other => Some(format!("{other:?}").to_lowercase()),
        };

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
            sections.push(SectionRecord {
                image_id,
                name,
                rva: to_rva(sec.address()),
                vsize: sec.size(),
                file_off,
                file_size,
                perms: match sec.kind() {
                    object::SectionKind::Text => 5,
                    object::SectionKind::UninitializedData => 3,
                    _ => 1,
                },
                kind: match sec.kind() {
                    object::SectionKind::Text => "text".into(),
                    object::SectionKind::ReadOnlyData => "rodata".into(),
                    object::SectionKind::UninitializedData => "bss".into(),
                    _ => "data".into(),
                },
            });
        }

        let mut symbols: Vec<SymbolRecord> = Vec::new();
        for sym in file.symbols() {
            let Ok(name) = sym.name() else { continue };
            if name.is_empty() {
                continue;
            }
            let kind = match sym.kind() {
                object::SymbolKind::Text => "function",
                object::SymbolKind::Data | object::SymbolKind::Tls => "object",
                object::SymbolKind::Label => "label",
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
                meta: parser_meta("mach-o", VERSION, Confidence::Confirmed, "mach-o symbol table"),
            });
        }
        for imp in file.imports().map_err(|e| parse_err(format!("mach-o imports: {e}")))? {
            let name = String::from_utf8_lossy(imp.name()).into_owned();
            if name.is_empty() || symbols.iter().any(|s| s.name == name) {
                continue;
            }
            symbols.push(SymbolRecord {
                image_id,
                rva: None,
                name,
                demangled: None,
                kind: "function".into(),
                binding: "import".into(),
                meta: parser_meta("mach-o", VERSION, Confidence::Confirmed, "mach-o dyld binding"),
            });
        }
        for exp in file.exports().map_err(|e| parse_err(format!("mach-o exports: {e}")))? {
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
                meta: parser_meta("mach-o", VERSION, Confidence::Confirmed, "mach-o export trie"),
            });
        }

        check_count("symbols", limits.max_symbols, symbols.len() as u64)?;
        let entry = file.entry();
        Ok(ParsedBinary {
            format: "mach-o".into(),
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
    fn sniff_thin_and_fat_magics() {
        let f = MachOFormat;
        assert_eq!(f.sniff(&[0xCF, 0xFA, 0xED, 0xFE, 0, 0, 0, 0]), Some(90));
        assert_eq!(f.sniff(&[0xFE, 0xED, 0xFA, 0xCE]), Some(90));
        assert_eq!(f.sniff(&[0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 1]), Some(85));
        assert_eq!(f.sniff(b"\x7fELF...."), None);
        assert_eq!(f.sniff(&[]), None);
    }

    #[test]
    fn fat_slice_bounds_are_checked() {
        // Fat header claiming a slice beyond the buffer: refuses (None),
        // so the thin parse path surfaces a typed error instead of UB.
        let mut fat = vec![0u8; 28];
        fat[0..4].copy_from_slice(&FAT_MAGIC);
        fat[4..8].copy_from_slice(&1u32.to_be_bytes());
        fat[16..20].copy_from_slice(&9999u32.to_be_bytes()); // offset
        fat[20..24].copy_from_slice(&100u32.to_be_bytes()); // size
        assert!(fat_slice(&fat).is_none());
    }
}
