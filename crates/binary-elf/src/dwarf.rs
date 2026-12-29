//! DWARF ingestion (TASK-02.02.004): subprogram names + low_pc addresses
//! from `.debug_info`, as symbol records. Best-effort by design — a DWARF
//! stream gimli cannot read degrades to a note, never a parse failure of
//! the image itself (symbols from symtab/dynsym remain authoritative).

use gimli::{AttributeValue, BigEndian, Dwarf, EndianSlice, LittleEndian};
use std::collections::HashMap;

/// (name, address) pairs for DWARF subprograms.
pub struct DwarfSymbols {
    /// Collected subprograms.
    pub subprograms: Vec<(String, u64)>,
    /// Honest failure note when DWARF exists but could not be read.
    pub error_note: Option<String>,
}

/// Hard cap on collected DWARF symbols (loader limits are checked again by
/// the caller against `Limits.max_symbols`).
const MAX_DWARF_SYMBOLS: usize = 100_000;

/// Extract DWARF subprogram symbols from named debug sections.
/// `little_endian` comes from the ELF header EI_DATA byte.
pub fn extract(sections: &HashMap<String, &[u8]>, little_endian: bool) -> DwarfSymbols {
    if little_endian {
        extract_inner::<LittleEndian>(sections, LittleEndian)
    } else {
        extract_inner::<BigEndian>(sections, BigEndian)
    }
}

fn extract_inner<E>(sections: &HashMap<String, &[u8]>, endian: E) -> DwarfSymbols
where
    E: gimli::Endianity,
{
    let dwarf = match Dwarf::load(|id| -> Result<EndianSlice<E>, gimli::Error> {
        let name = id.name();
        Ok(match sections.get(name) {
            Some(bytes) => EndianSlice::new(bytes, endian),
            None => EndianSlice::new(&[], endian),
        })
    }) {
        Ok(d) => d,
        Err(e) => {
            return DwarfSymbols {
                subprograms: Vec::new(),
                error_note: Some(format!("DWARF unreadable: {e}")),
            };
        }
    };

    let mut out: Vec<(String, u64)> = Vec::new();
    let mut error_note: Option<String> = None;
    let mut units = dwarf.units();
    'units: loop {
        if out.len() >= MAX_DWARF_SYMBOLS {
            break;
        }
        let header = match units.next() {
            Ok(Some(h)) => h,
            Ok(None) => break,
            Err(e) => {
                error_note = Some(format!("DWARF unit walk stopped: {e}"));
                break;
            }
        };
        let unit = match dwarf.unit(header) {
            Ok(u) => u,
            Err(_) => continue,
        };
        let mut cursor = unit.entries();
        loop {
            if out.len() >= MAX_DWARF_SYMBOLS {
                break 'units;
            }
            match cursor.next_entry() {
                Ok(Some(())) => {}
                Ok(None) => break,
                Err(e) => {
                    error_note = Some(format!("DWARF entry walk stopped: {e}"));
                    break 'units;
                }
            }
            let Some(entry) = cursor.current() else {
                continue;
            };
            if entry.tag() != gimli::DW_TAG_subprogram {
                continue;
            }
            let mut name: Option<String> = None;
            let mut low_pc: Option<u64> = None;
            let mut attrs = entry.attrs();
            loop {
                let attr = match attrs.next() {
                    Ok(Some(a)) => a,
                    Ok(None) => break,
                    Err(_) => break,
                };
                match attr.name() {
                    gimli::DW_AT_name => {
                        // DWARF5 gcc emits DW_FORM_line_strp for names —
                        // resolve section-string refs, not just inline ones.
                        name = match attr.value() {
                            AttributeValue::String(s) => Some(s.to_string_lossy().into_owned()),
                            AttributeValue::DebugLineStrRef(off) => dwarf
                                .debug_line_str
                                .get_str(off)
                                .ok()
                                .map(|s| s.to_string_lossy().into_owned()),
                            AttributeValue::DebugStrRef(off) => dwarf
                                .debug_str
                                .get_str(off)
                                .ok()
                                .map(|s| s.to_string_lossy().into_owned()),
                            _ => None,
                        };
                    }
                    gimli::DW_AT_low_pc => {
                        if let AttributeValue::Addr(a) = attr.value() {
                            low_pc = Some(a);
                        }
                    }
                    _ => {}
                }
            }
            if let (Some(n), Some(pc)) = (name, low_pc) {
                out.push((n, pc));
            }
        }
    }

    DwarfSymbols {
        subprograms: out,
        error_note,
    }
}
