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
use object::read::pe::{ImageNtHeaders, ImageThunkData, PeFile};
use object::{LittleEndian as LE, Object, ObjectSection, ObjectSymbol};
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

fn delay_import_symbols<'d, Pe>(
    file: &PeFile<'d, Pe, &'d [u8]>,
    image_id: ImageId,
    max_symbols: usize,
) -> Result<Vec<SymbolRecord>, RavelError>
where
    Pe: ImageNtHeaders,
{
    let directories = file.data_directories();
    let sections = file.section_table();
    let Some(table) = directories
        .delay_load_import_table(file.data(), &sections)
        .map_err(|error| parse_err(format!("pe delay-load import directory: {error}")))?
    else {
        return Ok(Vec::new());
    };

    let mut symbols = Vec::new();
    let mut descriptors = table
        .descriptors()
        .map_err(|error| parse_err(format!("pe delay-load descriptors: {error}")))?;
    while let Some(descriptor) = descriptors
        .next()
        .map_err(|error| parse_err(format!("pe delay-load descriptor: {error}")))?
    {
        let library = table
            .name(descriptor.dll_name_rva.get(LE))
            .map_err(|error| parse_err(format!("pe delay-load library name: {error}")))?;
        let library = String::from_utf8_lossy(library).into_owned();

        let mut thunk_rva = descriptor.import_name_table_rva.get(LE);
        if thunk_rva == 0 {
            thunk_rva = descriptor.import_address_table_rva.get(LE);
        }
        let mut thunks = table
            .thunks(thunk_rva)
            .map_err(|error| parse_err(format!("pe delay-load thunks: {error}")))?;
        while let Some(thunk) = thunks
            .next::<Pe>()
            .map_err(|error| parse_err(format!("pe delay-load thunk: {error}")))?
        {
            if symbols.len() >= max_symbols {
                return Err(RavelError::Limit {
                    resource: "pe delay-import symbols",
                    limit: max_symbols as u64,
                    observed: symbols.len() as u64 + 1,
                });
            }
            let name = if thunk.is_ordinal() {
                format!("Ordinal#{}", thunk.ordinal())
            } else {
                let (_hint, raw_name) = table
                    .hint_name(thunk.address())
                    .map_err(|error| parse_err(format!("pe delay-load hint/name: {error}")))?;
                let name = String::from_utf8_lossy(raw_name).into_owned();
                if name.is_empty() {
                    continue;
                }
                name
            };
            symbols.push(SymbolRecord {
                image_id,
                rva: None,
                name,
                demangled: None,
                kind: "function".into(),
                binding: "delay-import".into(),
                meta: parser_meta(
                    "pe",
                    VERSION,
                    Confidence::Confirmed,
                    &format!("pe delay-load import directory ({library})"),
                ),
            });
        }
    }
    Ok(symbols)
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
        // Delay-load imports are not returned by Object::imports(); parse the
        // delay-load data directory explicitly and keep them distinct.
        let max_delay_symbols = usize::try_from(limits.max_symbols).unwrap_or(usize::MAX);
        let delay_symbols = match &file {
            object::File::Pe32(pe_file) => {
                delay_import_symbols(pe_file, image_id, max_delay_symbols)?
            }
            object::File::Pe64(pe_file) => {
                delay_import_symbols(pe_file, image_id, max_delay_symbols)?
            }
            _ => Vec::new(),
        };
        symbols.extend(delay_symbols);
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

    fn delay_load_pe_fixture() -> Vec<u8> {
        let mut bytes = vec![0u8; 0x400];
        bytes[0] = b'M';
        bytes[1] = b'Z';
        bytes[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");

        let coff = 0x84;
        bytes[coff..coff + 2].copy_from_slice(&0x8664u16.to_le_bytes());
        bytes[coff + 2..coff + 4].copy_from_slice(&1u16.to_le_bytes());
        bytes[coff + 16..coff + 18].copy_from_slice(&240u16.to_le_bytes());

        let opt = coff + 20;
        bytes[opt..opt + 2].copy_from_slice(&0x020bu16.to_le_bytes());
        bytes[opt + 24..opt + 32].copy_from_slice(&0x1_4000_0000u64.to_le_bytes());
        bytes[opt + 32..opt + 36].copy_from_slice(&0x1000u32.to_le_bytes());
        bytes[opt + 36..opt + 40].copy_from_slice(&0x200u32.to_le_bytes());
        bytes[opt + 56..opt + 60].copy_from_slice(&0x2000u32.to_le_bytes());
        bytes[opt + 60..opt + 64].copy_from_slice(&0x200u32.to_le_bytes());
        bytes[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes());
        let delay_dir = opt + 112 + 13 * 8;
        bytes[delay_dir..delay_dir + 4].copy_from_slice(&0x1000u32.to_le_bytes());
        bytes[delay_dir + 4..delay_dir + 8].copy_from_slice(&0x100u32.to_le_bytes());

        let sec = opt + 240;
        bytes[sec..sec + 8].copy_from_slice(b".idata\0\0");
        bytes[sec + 8..sec + 12].copy_from_slice(&0x200u32.to_le_bytes());
        bytes[sec + 12..sec + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        bytes[sec + 16..sec + 20].copy_from_slice(&0x200u32.to_le_bytes());
        bytes[sec + 20..sec + 24].copy_from_slice(&0x200u32.to_le_bytes());
        bytes[sec + 36..sec + 40].copy_from_slice(&0x4000_0040u32.to_le_bytes());

        let raw = 0x200usize;
        // Delay-load descriptor at RVA 0x1000.
        let desc = raw;
        bytes[desc..desc + 4].copy_from_slice(&1u32.to_le_bytes());
        bytes[desc + 4..desc + 8].copy_from_slice(&0x1040u32.to_le_bytes());
        bytes[desc + 12..desc + 16].copy_from_slice(&0x1080u32.to_le_bytes());
        bytes[desc + 16..desc + 20].copy_from_slice(&0x1060u32.to_le_bytes());
        // Null descriptor follows at desc + 32 (already zeroed).
        bytes[raw + 0x40..raw + 0x40 + 12].copy_from_slice(b"DELAYED.dll\0");
        // Import name table at RVA 0x1060: two PE32+ thunks, then null.
        bytes[raw + 0x60..raw + 0x68].copy_from_slice(&0x10a0u64.to_le_bytes());
        bytes[raw + 0x68..raw + 0x70].copy_from_slice(&0x10b8u64.to_le_bytes());
        // Hint/name strings.
        bytes[raw + 0xa0..raw + 0xa2].copy_from_slice(&3u16.to_le_bytes());
        bytes[raw + 0xa2..raw + 0xa2 + 11].copy_from_slice(b"DelayFirst\0");
        bytes[raw + 0xb8..raw + 0xba].copy_from_slice(&7u16.to_le_bytes());
        bytes[raw + 0xba..raw + 0xba + 12].copy_from_slice(b"DelaySecond\0");
        bytes
    }

    #[test]
    fn parses_delay_load_imports_as_delay_import_symbols() {
        let parsed = PeFormat
            .parse(
                ImageId::new(),
                AddressSpaceId::new(),
                &delay_load_pe_fixture(),
                &Limits::default(),
            )
            .expect("delay-load PE fixture");
        let delay: Vec<_> = parsed
            .symbols
            .iter()
            .filter(|symbol| symbol.binding == "delay-import")
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert_eq!(delay, ["DelayFirst", "DelaySecond"]);
    }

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
