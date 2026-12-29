//! Bounded WebAssembly module metadata parsing.
//!
//! The parser intentionally stops at structural metadata. It does not execute
//! Wasm, evaluate custom sections, or claim semantic meaning from names.

use serde::{Deserialize, Serialize};

/// Maximum sections in one module.
pub const MAX_SECTIONS: usize = 100_000;
/// Maximum bytes in one module accepted by the metadata parser.
pub const MAX_MODULE_BYTES: usize = 256 * 1024 * 1024;
/// Maximum exported/imported names retained.
pub const MAX_NAMES: usize = 100_000;

/// Wasm section category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WasmSectionKind {
    /// Custom section with a name payload.
    Custom,
    /// Type section.
    Type,
    /// Import section.
    Import,
    /// Function declaration section.
    Function,
    /// Table section.
    Table,
    /// Memory section.
    Memory,
    /// Global section.
    Global,
    /// Export section.
    Export,
    /// Start section.
    Start,
    /// Element section.
    Element,
    /// Code section.
    Code,
    /// Data section.
    Data,
    /// Data-count section.
    DataCount,
    /// Tag section.
    Tag,
    /// Unknown future section id.
    Unknown,
}

/// One structural Wasm section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmSection {
    /// Numeric section id from the module.
    pub id: u8,
    /// Normalized kind.
    pub kind: WasmSectionKind,
    /// Byte offset of the section id.
    pub offset: u32,
    /// Payload size excluding id and size LEB.
    pub payload_len: u32,
    /// Custom section name, when present and valid UTF-8.
    pub custom_name: Option<String>,
}

/// One import declaration summary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmImport {
    /// Module namespace.
    pub module: String,
    /// Imported item name.
    pub name: String,
    /// External kind byte.
    pub kind: u8,
}

/// One export declaration summary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmExport {
    /// Exported name.
    pub name: String,
    /// External kind byte.
    pub kind: u8,
    /// Index in the corresponding index space.
    pub index: u32,
}

/// Bounded Wasm metadata report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmModule {
    /// Binary format version.
    pub version: u32,
    /// Structural sections.
    pub sections: Vec<WasmSection>,
    /// Import declarations.
    pub imports: Vec<WasmImport>,
    /// Export declarations.
    pub exports: Vec<WasmExport>,
    /// Declared function count from the function section.
    pub declared_functions: Option<u32>,
    /// Code body count from the code section.
    pub code_bodies: Option<u32>,
    /// Honest parser limitations.
    pub limitations: Vec<String>,
}

/// Parse Wasm header and bounded section metadata.
pub fn parse_module(bytes: &[u8]) -> Result<WasmModule, WasmError> {
    if bytes.len() > MAX_MODULE_BYTES {
        return Err(WasmError::Limit("module bytes".into()));
    }
    if bytes.len() < 8 || &bytes[..4] != b"\0asm" {
        return Err(WasmError::Invalid("missing Wasm magic".into()));
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| {
        WasmError::Invalid("version bytes are truncated".into())
    })?);
    let mut cursor = 8_usize;
    let mut sections = Vec::new();
    let mut imports = Vec::new();
    let mut exports = Vec::new();
    let mut declared_functions = None;
    let mut code_bodies = None;
    while cursor < bytes.len() {
        if sections.len() >= MAX_SECTIONS {
            return Err(WasmError::Limit("section count".into()));
        }
        let offset = cursor;
        let id = bytes[cursor];
        cursor += 1;
        let payload_len = read_leb_u32(bytes, &mut cursor)?;
        let payload_end = cursor
            .checked_add(payload_len as usize)
            .ok_or_else(|| WasmError::Limit("section offset".into()))?;
        if payload_end > bytes.len() {
            return Err(WasmError::Invalid("section payload is truncated".into()));
        }
        let payload = &bytes[cursor..payload_end];
        let kind = section_kind(id);
        let custom_name = if id == 0 {
            custom_name(payload)?
        } else {
            None
        };
        match id {
            2 => parse_imports(payload, &mut imports)?,
            3 => declared_functions = Some(read_vec_count(payload)?),
            7 => parse_exports(payload, &mut exports)?,
            10 => code_bodies = Some(read_vec_count(payload)?),
            _ => {}
        }
        sections.push(WasmSection {
            id,
            kind,
            offset: u32::try_from(offset).map_err(|_| WasmError::Limit("section offset".into()))?,
            payload_len,
            custom_name,
        });
        cursor = payload_end;
    }
    let mut limitations = Vec::new();
    if sections.iter().any(|section| section.kind == WasmSectionKind::Unknown) {
        limitations.push("Unknown/future Wasm section ids were retained structurally only.".into());
    }
    limitations.push("Instruction semantics and custom-section meaning were not evaluated.".into());
    Ok(WasmModule {
        version,
        sections,
        imports,
        exports,
        declared_functions,
        code_bodies,
        limitations,
    })
}

fn section_kind(id: u8) -> WasmSectionKind {
    match id {
        0 => WasmSectionKind::Custom,
        1 => WasmSectionKind::Type,
        2 => WasmSectionKind::Import,
        3 => WasmSectionKind::Function,
        4 => WasmSectionKind::Table,
        5 => WasmSectionKind::Memory,
        6 => WasmSectionKind::Global,
        7 => WasmSectionKind::Export,
        8 => WasmSectionKind::Start,
        9 => WasmSectionKind::Element,
        10 => WasmSectionKind::Code,
        11 => WasmSectionKind::Data,
        12 => WasmSectionKind::DataCount,
        13 => WasmSectionKind::Tag,
        _ => WasmSectionKind::Unknown,
    }
}

fn custom_name(payload: &[u8]) -> Result<Option<String>, WasmError> {
    let mut cursor = 0;
    let length = read_leb_u32(payload, &mut cursor)? as usize;
    let end = cursor
        .checked_add(length)
        .ok_or_else(|| WasmError::Limit("custom name".into()))?;
    if end > payload.len() {
        return Err(WasmError::Invalid("custom name is truncated".into()));
    }
    let value = std::str::from_utf8(&payload[cursor..end])
        .map_err(|_| WasmError::Invalid("custom name is not UTF-8".into()))?;
    Ok(Some(value.to_owned()))
}

fn parse_imports(payload: &[u8], output: &mut Vec<WasmImport>) -> Result<(), WasmError> {
    let mut cursor = 0;
    let count = read_leb_u32(payload, &mut cursor)? as usize;
    if count > MAX_NAMES {
        return Err(WasmError::Limit("import count".into()));
    }
    for _ in 0..count {
        let module = read_name(payload, &mut cursor)?;
        let name = read_name(payload, &mut cursor)?;
        let kind = *payload.get(cursor).ok_or_else(|| WasmError::Invalid(
            "import kind is truncated".into(),
        ))?;
        cursor += 1;
        skip_import_descriptor(payload, &mut cursor, kind)?;
        output.push(WasmImport { module, name, kind });
    }
    Ok(())
}

fn parse_exports(payload: &[u8], output: &mut Vec<WasmExport>) -> Result<(), WasmError> {
    let mut cursor = 0;
    let count = read_leb_u32(payload, &mut cursor)? as usize;
    if count > MAX_NAMES {
        return Err(WasmError::Limit("export count".into()));
    }
    for _ in 0..count {
        let name = read_name(payload, &mut cursor)?;
        let kind = *payload.get(cursor).ok_or_else(|| WasmError::Invalid(
            "export kind is truncated".into(),
        ))?;
        cursor += 1;
        let index = read_leb_u32(payload, &mut cursor)?;
        output.push(WasmExport { name, kind, index });
    }
    Ok(())
}

fn skip_import_descriptor(payload: &[u8], cursor: &mut usize, kind: u8) -> Result<(), WasmError> {
    match kind {
        0 => {
            let _ = read_leb_u32(payload, cursor)?;
        }
        1 => {
            *cursor = cursor.checked_add(1).ok_or_else(|| WasmError::Limit("table".into()))?;
            skip_limits(payload, cursor)?;
        }
        2 => skip_limits(payload, cursor)?,
        3 => {
            *cursor = cursor.checked_add(2).ok_or_else(|| WasmError::Limit("global".into()))?;
            if *cursor > payload.len() {
                return Err(WasmError::Invalid("global import is truncated".into()));
            }
        }
        _ => return Err(WasmError::Invalid("unknown import kind".into())),
    }
    Ok(())
}

fn skip_limits(payload: &[u8], cursor: &mut usize) -> Result<(), WasmError> {
    let flags = *payload.get(*cursor).ok_or_else(|| WasmError::Invalid(
        "limits flags are truncated".into(),
    ))?;
    *cursor += 1;
    let _ = read_leb_u32(payload, cursor)?;
    if flags & 0x01 != 0 {
        let _ = read_leb_u32(payload, cursor)?;
    }
    Ok(())
}

fn read_name(payload: &[u8], cursor: &mut usize) -> Result<String, WasmError> {
    let length = read_leb_u32(payload, cursor)? as usize;
    let end = cursor
        .checked_add(length)
        .ok_or_else(|| WasmError::Limit("name length".into()))?;
    if end > payload.len() {
        return Err(WasmError::Invalid("name is truncated".into()));
    }
    let value = std::str::from_utf8(&payload[*cursor..end])
        .map_err(|_| WasmError::Invalid("name is not UTF-8".into()))?;
    *cursor = end;
    Ok(value.to_owned())
}

fn read_vec_count(payload: &[u8]) -> Result<u32, WasmError> {
    let mut cursor = 0;
    read_leb_u32(payload, &mut cursor)
}

fn read_leb_u32(bytes: &[u8], cursor: &mut usize) -> Result<u32, WasmError> {
    let mut value = 0_u32;
    for shift in (0..35).step_by(7) {
        let byte = *bytes.get(*cursor).ok_or_else(|| WasmError::Invalid(
            "unsigned LEB is truncated".into(),
        ))?;
        *cursor += 1;
        if shift == 28 && byte & 0x70 != 0 {
            return Err(WasmError::Invalid("unsigned LEB overflows u32".into()));
        }
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(WasmError::Invalid("unsigned LEB is too long".into()))
}

/// Wasm parser errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WasmError {
    /// Malformed module.
    Invalid(String),
    /// Bounded input exceeded a cap.
    Limit(String),
}

impl std::fmt::Display for WasmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) | Self::Limit(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for WasmError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn leb(value: u32) -> Vec<u8> {
        if value < 128 {
            return vec![value as u8];
        }
        vec![(value as u8 & 0x7f) | 0x80, (value >> 7) as u8]
    }

    fn section(id: u8, payload: &[u8]) -> Vec<u8> {
        let mut value = vec![id];
        value.extend(leb(payload.len() as u32));
        value.extend(payload);
        value
    }

    #[test]
    fn parses_import_export_and_custom_metadata() {
        let mut module = b"\0asm\x01\0\0\0".to_vec();
        let mut custom = leb(4);
        custom.extend(b"name");
        module.extend(section(0, &custom));
        let mut export = leb(1);
        export.extend(leb(4));
        export.extend(b"main");
        export.extend([0, 0]);
        module.extend(section(7, &export));
        let parsed = parse_module(&module).expect("module");
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.exports[0].name, "main");
        assert_eq!(parsed.sections[0].custom_name.as_deref(), Some("name"));
    }

    #[test]
    fn rejects_truncated_or_non_wasm_input() {
        assert!(parse_module(b"not wasm").is_err());
        assert!(parse_module(b"\0asm\x01\0\0\0\x01\x04\x00").is_err());
    }

    #[test]
    fn retains_explicit_limitations() {
        let parsed = parse_module(b"\0asm\x01\0\0\0").expect("empty module");
        assert!(parsed.limitations.iter().any(|item| item.contains("semantics")));
    }
}
