//! RAVEL `binary-loader` — safe ingestion front door (PLAN §7/§17).
//!
//! Pipeline: bounded size check → format detection (registry) → parse to
//! normalised records → SHA-256 identity (`BinaryImage`) → string
//! extraction. `.a` archives expand to member images (bounded count);
//! unknown files are typed `Unsupported` unless the analyst supplies raw
//! firmware parameters. **Nothing here ever executes target bytes.**

mod strings;

pub use binary_firmware::RawParams;
pub use strings::extract_strings;

use app_domain::{BinaryImage, StringRecord};
use binary_elf::ElfFormat;
use binary_formats::{BinaryFormat, FormatRegistry, ParsedBinary};
use binary_firmware::RawFormat;
use binary_mach_o::MachOFormat;
use binary_pe::PeFormat;
use sha2::{Digest, Sha256};
use shared_types::{AddressSpaceId, ImageId, Limits, ProjectId, RavelError};
use std::path::Path;

/// Hard cap on archive members expanded in one load (documented internal
/// bound; a member-count lie is a typed `Limit` error, not a huge alloc).
const MAX_ARCHIVE_MEMBERS: usize = 1024;

/// One loaded image: domain identity + normalised parse + strings.
#[derive(Clone, Debug)]
pub struct LoadedImage {
    /// Domain image record (hash identity, no copied bytes).
    pub image: BinaryImage,
    /// Normalised parse output (sections/symbols/space/notes).
    pub parsed: ParsedBinary,
    /// Extracted strings with RVAs + entropy.
    pub strings: Vec<StringRecord>,
}

/// SHA-256 of `bytes` as lowercase hex (image identity, PLAN §17 step 1).
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Registry with the PHASE-02 format implementations, best-sniff first by
/// score (order only breaks ties).
pub fn default_registry() -> FormatRegistry {
    let mut reg = FormatRegistry::new();
    reg.register(Box::new(ElfFormat));
    reg.register(Box::new(PeFormat));
    reg.register(Box::new(MachOFormat));
    reg
}

fn size_check(len: u64, limits: &Limits) -> Result<(), RavelError> {
    if len == 0 {
        return Err(RavelError::Parse {
            kind: "binary loader".into(),
            offset: None,
            msg: "empty file cannot be an image".into(),
        });
    }
    if len > limits.max_file_bytes {
        return Err(RavelError::Limit {
            resource: "file_bytes",
            limit: limits.max_file_bytes,
            observed: len,
        });
    }
    Ok(())
}

fn parse_single(
    bytes: &[u8],
    source_path: &str,
    project_id: ProjectId,
    limits: &Limits,
    raw: Option<&RawParams>,
    registry: &FormatRegistry,
) -> Result<LoadedImage, RavelError> {
    let image_id = ImageId::new();
    let space_id = AddressSpaceId::new();
    let parsed = match raw {
        Some(params) => RawFormat {
            params: params.clone(),
        }
        .parse(image_id, space_id, bytes, limits)?,
        None => registry.parse(image_id, space_id, bytes, limits)?,
    };
    let mut image = BinaryImage::new(
        image_id,
        project_id,
        sha256_hex(bytes),
        source_path,
        bytes.len() as u64,
        parsed.format.clone(),
    )?;
    image.arch = parsed.arch.clone();
    image.preferred_base = parsed.preferred_base;
    image.entry_rva = parsed.entry_rva;

    let strings = extract_strings(bytes, &parsed.sections, image_id, limits)?;
    Ok(LoadedImage {
        image,
        parsed,
        strings,
    })
}

/// Load in-memory bytes as one image (or N images for `.a` archives).
/// `source_path` is display identity only — the SHA-256 is the identity.
pub fn load_bytes(
    bytes: &[u8],
    source_path: &str,
    project_id: ProjectId,
    limits: &Limits,
    raw: Option<&RawParams>,
) -> Result<Vec<LoadedImage>, RavelError> {
    size_check(bytes.len() as u64, limits)?;
    let registry = default_registry();
    if is_ar_archive(bytes) {
        let members = expand_ar_archive(bytes)?;
        let mut out = Vec::with_capacity(members.len());
        for (name, data) in members {
            let member_path = format!("{source_path}({name})");
            out.push(parse_single(data, &member_path, project_id, limits, None, &registry)?);
        }
        return Ok(out);
    }
    Ok(vec![parse_single(
        bytes, source_path, project_id, limits, raw, &registry,
    )?])
}

/// Load a file with a pre-read size check (TOCTOU-safe: length is
/// re-checked on the bytes actually read).
pub fn load_file(
    path: &Path,
    project_id: ProjectId,
    limits: &Limits,
    raw: Option<&RawParams>,
) -> Result<Vec<LoadedImage>, RavelError> {
    let len = std::fs::metadata(path)?.len();
    size_check(len, limits)?;
    let bytes = std::fs::read(path)?;
    size_check(bytes.len() as u64, limits)?;
    let display = path.to_string_lossy().into_owned();
    load_bytes(&bytes, &display, project_id, limits, raw)
}

fn is_ar_archive(bytes: &[u8]) -> bool {
    bytes.starts_with(b"!<arch>\n") || bytes.starts_with(b"!<thin>\n")
}

/// Minimal bounded `ar` reader (SysV/GNU variant + BSD `#1/` names +
/// `//` long-name table). Thin archives are rejected: members would be
/// external paths, and following them is out of scope for the loader.
fn expand_ar_archive(bytes: &[u8]) -> Result<Vec<(String, &[u8])>, RavelError> {
    if bytes.starts_with(b"!<thin>\n") {
        return Err(RavelError::Unsupported {
            feature: "thin archive".into(),
            reason: "thin archive members are external files; extract them first".into(),
        });
    }
    let bad = |msg: &str| RavelError::Parse {
        kind: "ar archive".into(),
        offset: None,
        msg: msg.into(),
    };
    let mut out: Vec<(String, &[u8])> = Vec::new();
    let mut long_names: &[u8] = b"";
    let mut off = 8usize;
    while off < bytes.len() {
        if out.len() >= MAX_ARCHIVE_MEMBERS {
            return Err(RavelError::Limit {
                resource: "archive_members",
                limit: MAX_ARCHIVE_MEMBERS as u64,
                observed: out.len() as u64 + 1,
            });
        }
        let header = bytes
            .get(off..off + 60)
            .ok_or_else(|| bad("truncated archive member header"))?;
        if &header[58..60] != b"`\n" {
            return Err(bad("archive member header magic mismatch"));
        }
        let name_raw = std::str::from_utf8(&header[0..16]).map_err(|_| bad("member name not UTF-8"))?;
        let size_str = std::str::from_utf8(&header[48..58])
            .map_err(|_| bad("member size not ASCII"))?
            .trim();
        let size: usize = size_str
            .parse()
            .map_err(|_| bad("member size not a number"))?;
        let data_start = off + 60;
        let data_end = data_start
            .checked_add(size)
            .ok_or_else(|| bad("member size overflow"))?;
        let data = bytes
            .get(data_start..data_end)
            .ok_or_else(|| bad("truncated archive member data"))?;

        let name_field = name_raw.trim_end();
        if name_field == "//" {
            long_names = data;
        } else if name_field == "/" {
            // Symbol table member — not an image, skip silently by design.
        } else if let Some(rest) = name_field.strip_prefix("#1/") {
            let name_len: usize = rest
                .parse()
                .map_err(|_| bad("BSD long-name length invalid"))?;
            if name_len > data.len() {
                return Err(bad("BSD long name exceeds member size"));
            }
            let name = String::from_utf8_lossy(&data[..name_len]).into_owned();
            out.push((name, &data[name_len..]));
        } else if let Some(rest) = name_field.strip_prefix('/') {
            let name_off: usize = rest
                .trim()
                .parse()
                .map_err(|_| bad("GNU long-name offset invalid"))?;
            let table = long_names
                .get(name_off..)
                .ok_or_else(|| bad("GNU long-name offset out of range"))?;
            let end = table
                .iter()
                .position(|b| *b == b'\n' || *b == b'/')
                .unwrap_or(table.len());
            out.push((String::from_utf8_lossy(&table[..end]).into_owned(), data));
        } else {
            out.push((name_field.trim_end_matches('/').to_string(), data));
        }

        // Members are 2-byte aligned.
        off = data_end + (size % 2);
    }
    if out.is_empty() {
        return Err(bad("archive contains no members"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vector() {
        // SHA-256("abc") — FIPS 180-4 example.
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn ar_manual_archive_parses() {
        // Build a tiny ar with one member "x.o/" containing "DATA".
        let mut ar = b"!<arch>\n".to_vec();
        let mut header = [b' '; 60];
        header[0..4].copy_from_slice(b"x.o/");
        header[48..58].copy_from_slice(b"4         ");
        header[58..60].copy_from_slice(b"`\n");
        ar.extend_from_slice(&header);
        ar.extend_from_slice(b"DATA");
        let members = expand_ar_archive(&ar).expect("ar");
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].0, "x.o");
        assert_eq!(members[0].1, b"DATA");
    }

    #[test]
    fn oversize_is_limit_before_parse() {
        let mut limits = Limits::default();
        limits.max_file_bytes = 4;
        let err = load_bytes(b"\x7fELF........", "x", ProjectId::new(), &limits, None)
            .expect_err("oversize");
        assert_eq!(err.wire_code().as_str(), "LIMIT_EXCEEDED");
    }
}
