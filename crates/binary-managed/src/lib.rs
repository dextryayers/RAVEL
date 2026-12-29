//! Bounded managed-runtime metadata detection.
//!
//! This crate reports structural facts available from a byte slice. It does
//! not execute IL/bytecode, resolve a classpath, unpack APK resources, or
//! treat a magic marker as proof of a complete managed parse.

use serde::{Deserialize, Serialize};

/// Maximum bytes scanned for a .NET metadata marker.
pub const MAX_DOTNET_SCAN_BYTES: usize = 16 * 1024 * 1024;
/// Maximum DEX identifiers retained as counts.
pub const MAX_DEX_IDS: u32 = 10_000_000;
/// Maximum JVM constant-pool entries accepted.
pub const MAX_JVM_CONSTANT_POOL: u16 = 65_535;

/// Managed/container artifact family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManagedKind {
    /// Portable Executable with a CLI metadata signature.
    DotNet,
    /// JVM class file.
    JavaClass,
    /// Dalvik/ART DEX file.
    Dex,
    /// ZIP-based Android application container.
    ApkContainer,
}

/// Shared managed metadata summary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedSummary {
    /// Detected family.
    pub kind: ManagedKind,
    /// Version or format label, when available.
    pub version: Option<String>,
    /// Structural counts, not semantic claims.
    pub counts: ManagedCounts,
    /// Byte offset of the primary metadata marker.
    pub marker_offset: Option<u64>,
    /// Whether bytecode/IL records are available from this parser.
    pub il_available: bool,
    /// Honest limitations.
    pub limitations: Vec<String>,
}

/// Format-specific metadata counts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedCounts {
    /// JVM constant-pool entries.
    pub constant_pool: Option<u32>,
    /// DEX string identifiers.
    pub strings: Option<u32>,
    /// DEX method identifiers.
    pub methods: Option<u32>,
    /// DEX class definitions.
    pub classes: Option<u32>,
}

/// Detect and summarize one managed artifact.
pub fn inspect(bytes: &[u8]) -> Result<Option<ManagedSummary>, ManagedError> {
    if bytes.starts_with(b"dex\n") {
        return inspect_dex(bytes).map(Some);
    }
    if bytes.starts_with(b"\xca\xfe\xba\xbe") {
        return inspect_java_class(bytes).map(Some);
    }
    if bytes.starts_with(b"PK\x03\x04") {
        return Ok(Some(ManagedSummary {
            kind: ManagedKind::ApkContainer,
            version: None,
            counts: ManagedCounts::default(),
            marker_offset: Some(0),
            il_available: false,
            limitations: vec![
                "ZIP container detected; Android manifest/resources require a bounded ZIP parser.".into(),
                "No DEX entry was unpacked or executed by this inspection.".into(),
            ],
        }));
    }
    let scan_len = bytes.len().min(MAX_DOTNET_SCAN_BYTES);
    if let Some(offset) = bytes[..scan_len].windows(4).position(|window| window == b"BSJB") {
        return Ok(Some(ManagedSummary {
            kind: ManagedKind::DotNet,
            version: None,
            counts: ManagedCounts::default(),
            marker_offset: Some(offset as u64),
            il_available: false,
            limitations: vec![
                "CLI metadata signature detected; PE/CLI table decoding is not enabled in this parser.".into(),
                "IL is not exposed until a bounded metadata table parser is connected.".into(),
            ],
        }));
    }
    Ok(None)
}

fn inspect_java_class(bytes: &[u8]) -> Result<ManagedSummary, ManagedError> {
    if bytes.len() < 10 {
        return Err(ManagedError::Invalid("Java class header is truncated".into()));
    }
    let minor = u16::from_be_bytes([bytes[4], bytes[5]]);
    let major = u16::from_be_bytes([bytes[6], bytes[7]]);
    let constant_pool = u16::from_be_bytes([bytes[8], bytes[9]]);
    if constant_pool == 0 || constant_pool > MAX_JVM_CONSTANT_POOL {
        return Err(ManagedError::Invalid("Java constant-pool count is invalid".into()));
    }
    Ok(ManagedSummary {
        kind: ManagedKind::JavaClass,
        version: Some(format!("{major}.{minor}")),
        counts: ManagedCounts {
            constant_pool: Some(u32::from(constant_pool)),
            ..ManagedCounts::default()
        },
        marker_offset: Some(0),
        il_available: true,
        limitations: vec![
            "Constant-pool count is structural; method bytecode offsets are not decoded yet.".into(),
            "Class dependencies are not resolved.".into(),
        ],
    })
}

fn inspect_dex(bytes: &[u8]) -> Result<ManagedSummary, ManagedError> {
    if bytes.len() < 0x70 {
        return Err(ManagedError::Invalid("DEX header is truncated".into()));
    }
    let version = std::str::from_utf8(&bytes[4..7])
        .map_err(|_| ManagedError::Invalid("DEX version is not ASCII".into()))?;
    let endian = u32::from_le_bytes(bytes[0x28..0x2c].try_into().map_err(|_| {
        ManagedError::Invalid("DEX endian tag is truncated".into())
    })?);
    if endian != 0x1234_5678 && endian != 0x7856_3412 {
        return Err(ManagedError::Invalid("DEX endian tag is invalid".into()));
    }
    let strings = read_u32(bytes, 0x38)?;
    let methods = read_u32(bytes, 0x58)?;
    let classes = read_u32(bytes, 0x60)?;
    if strings > MAX_DEX_IDS || methods > MAX_DEX_IDS || classes > MAX_DEX_IDS {
        return Err(ManagedError::Limit("DEX identifier count".into()));
    }
    Ok(ManagedSummary {
        kind: ManagedKind::Dex,
        version: Some(version.into()),
        counts: ManagedCounts {
            strings: Some(strings),
            methods: Some(methods),
            classes: Some(classes),
            ..ManagedCounts::default()
        },
        marker_offset: Some(0),
        il_available: true,
        limitations: vec![
            "DEX header counts are available; class-data and instruction decoding remain bounded follow-up work.".into(),
            "No bytecode was executed.".into(),
        ],
    })
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, ManagedError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| ManagedError::Invalid("metadata offset overflow".into()))?;
    let value = bytes
        .get(offset..end)
        .ok_or_else(|| ManagedError::Invalid("metadata field is truncated".into()))?;
    Ok(u32::from_le_bytes(
        value
            .try_into()
            .map_err(|_| ManagedError::Invalid("metadata field is truncated".into()))?,
    ))
}

/// Managed metadata errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManagedError {
    /// Malformed recognized format.
    Invalid(String),
    /// Bounded input exceeded a cap.
    Limit(String),
}

impl std::fmt::Display for ManagedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) | Self::Limit(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ManagedError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn detects_java_class_with_structural_version_and_pool_count() {
        let bytes = b"\xca\xfe\xba\xbe\0\0\0=\0\x03";
        let summary = inspect(bytes).expect("inspect").expect("java");
        assert_eq!(summary.kind, ManagedKind::JavaClass);
        assert_eq!(summary.version.as_deref(), Some("61.0"));
        assert_eq!(summary.counts.constant_pool, Some(3));
        assert!(summary.il_available);
    }

    #[test]
    fn detects_dex_counts_without_executing_code() {
        let mut bytes = vec![0_u8; 0x70];
        bytes[..7].copy_from_slice(b"dex\n035");
        bytes[0x28..0x2c].copy_from_slice(&0x1234_5678_u32.to_le_bytes());
        bytes[0x38..0x3c].copy_from_slice(&3_u32.to_le_bytes());
        bytes[0x58..0x5c].copy_from_slice(&4_u32.to_le_bytes());
        bytes[0x60..0x64].copy_from_slice(&2_u32.to_le_bytes());
        let summary = inspect(&bytes).expect("inspect").expect("dex");
        assert_eq!(summary.kind, ManagedKind::Dex);
        assert_eq!(summary.counts.methods, Some(4));
        assert!(summary.limitations.iter().any(|item| item.contains("executed")));
    }

    #[test]
    fn detects_apk_as_container_not_as_unpacked_dex() {
        let summary = inspect(b"PK\x03\x04payload").expect("inspect").expect("apk");
        assert_eq!(summary.kind, ManagedKind::ApkContainer);
        assert!(!summary.il_available);
    }

    #[test]
    fn malformed_recognized_headers_are_rejected() {
        assert!(inspect(b"dex\n035").is_err());
        assert!(inspect(b"\xca\xfe\xba\xbe\0\0\0=\0\0").is_err());
    }
}
