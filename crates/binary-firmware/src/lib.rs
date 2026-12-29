//! RAVEL `binary-firmware` — raw firmware image loader (TASK-02.05.001).
//!
//! Raw blobs carry no metadata, so the analyst supplies the load base and
//! architecture explicitly; RAVEL never guesses (PLAN §7: auto base/arch
//! detection is inherently limited and stays analyst-confirmed forever).
//! The whole blob becomes one read+execute section at RVA 0… The format
//! never sniffs (`sniff` is always `None`) — it is only reachable through
//! explicit raw-load parameters in the loader/service layer.

use app_domain::{AddressSpace, SectionRecord};
use binary_formats::{BinaryFormat, ParsedBinary};
use serde::{Deserialize, Serialize};
use shared_types::{AddressSpaceId, ImageId, Limits, RavelError, Rva};

/// Maximum records accepted by one textual firmware import.
pub const MAX_TEXT_RECORDS: usize = 100_000;
/// Maximum payload bytes accepted by one textual firmware import.
pub const MAX_TEXT_BYTES: usize = 256 * 1024 * 1024;

/// A checksum-verified record from Intel HEX or Motorola S-record text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareRecord {
    /// Source encoding.
    pub format: FirmwareTextFormat,
    /// Absolute address after applying format-specific extension records.
    pub address: u64,
    /// Data bytes. Metadata/end records have an empty payload and are omitted.
    pub data: Vec<u8>,
}

/// Supported textual firmware encodings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirmwareTextFormat {
    /// Intel HEX (`:llaaaatt...cc`).
    IntelHex,
    /// Motorola S-record (`S1...`, `S2...`, `S3...`).
    MotorolaSRecord,
}

/// Parse Intel HEX data records with strict length/checksum validation.
///
/// Extended-address and EOF records are consumed as format metadata. The
/// returned records are data-only and never imply an architecture or entry
/// point; those remain analyst-supplied facts.
pub fn parse_intel_hex(text: &str) -> Result<Vec<FirmwareRecord>, RavelError> {
    let mut records = Vec::new();
    let mut upper = 0_u64;
    let mut total_bytes = 0_usize;
    for (line_number, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if records.len() >= MAX_TEXT_RECORDS {
            return Err(text_limit(line_number + 1));
        }
        let bytes = decode_hex_line(line.strip_prefix(':').ok_or_else(|| text_parse(
            "intel_hex",
            line_number + 1,
            "record must start with ':'",
        ))?)?;
        if bytes.len() < 5 || usize::from(bytes[0]) + 5 != bytes.len() {
            return Err(text_parse("intel_hex", line_number + 1, "record length is invalid"));
        }
        if bytes.iter().fold(0_u8, |sum, byte| sum.wrapping_add(*byte)) != 0 {
            return Err(text_parse("intel_hex", line_number + 1, "checksum mismatch"));
        }
        let length = usize::from(bytes[0]);
        let address = u16::from_be_bytes([bytes[1], bytes[2]]);
        match bytes[3] {
            0x00 => {
                total_bytes = total_bytes
                    .checked_add(length)
                    .ok_or_else(|| text_limit(line_number + 1))?;
                if total_bytes > MAX_TEXT_BYTES {
                    return Err(text_limit(line_number + 1));
                }
                let absolute = upper
                    .checked_add(u64::from(address))
                    .ok_or_else(|| text_parse("intel_hex", line_number + 1, "address overflow"))?;
                records.push(FirmwareRecord {
                    format: FirmwareTextFormat::IntelHex,
                    address: absolute,
                    data: bytes[4..4 + length].to_vec(),
                });
            }
            0x01 if length == 0 => break,
            0x04 if length == 2 => {
                upper = u64::from(u16::from_be_bytes([bytes[4], bytes[5]])) << 16;
            }
            0x02 if length == 2 => {
                upper = u64::from(u16::from_be_bytes([bytes[4], bytes[5]])) << 4;
            }
            _ => {}
        }
    }
    Ok(records)
}

/// Parse Motorola S1/S2/S3 data records with strict length/checksum validation.
pub fn parse_s_records(text: &str) -> Result<Vec<FirmwareRecord>, RavelError> {
    let mut records = Vec::new();
    let mut total_bytes = 0_usize;
    for (line_number, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if records.len() >= MAX_TEXT_RECORDS {
            return Err(text_limit(line_number + 1));
        }
        let body = line.strip_prefix('S').ok_or_else(|| {
            text_parse("s_record", line_number + 1, "record must start with 'S'")
        })?;
        let record_type = body.chars().next().ok_or_else(|| {
            text_parse("s_record", line_number + 1, "record type is missing")
        })?;
        let bytes = decode_hex_line(&body[1..])?;
        if bytes.is_empty() || usize::from(bytes[0]) + 1 != bytes.len() {
            return Err(text_parse("s_record", line_number + 1, "record length is invalid"));
        }
        if bytes.iter().fold(0_u8, |sum, byte| sum.wrapping_add(*byte)) != 0xff {
            return Err(text_parse("s_record", line_number + 1, "checksum mismatch"));
        }
        let address_bytes = match record_type {
            '1' | '9' => 2,
            '2' | '8' => 3,
            '3' | '7' => 4,
            _ => continue,
        };
        let count = usize::from(bytes[0]);
        if count < address_bytes + 1 {
            return Err(text_parse("s_record", line_number + 1, "address width is invalid"));
        }
        if matches!(record_type, '7' | '8' | '9') {
            continue;
        }
        let address = bytes[1..1 + address_bytes]
            .iter()
            .fold(0_u64, |value, byte| (value << 8) | u64::from(*byte));
        let data_end = bytes.len() - 1;
        let data_start = 1 + address_bytes;
        let data = bytes[data_start..data_end].to_vec();
        total_bytes = total_bytes
            .checked_add(data.len())
            .ok_or_else(|| text_limit(line_number + 1))?;
        if total_bytes > MAX_TEXT_BYTES {
            return Err(text_limit(line_number + 1));
        }
        records.push(FirmwareRecord {
            format: FirmwareTextFormat::MotorolaSRecord,
            address,
            data,
        });
    }
    Ok(records)
}

fn decode_hex_line(value: &str) -> Result<Vec<u8>, RavelError> {
    if value.len() % 2 != 0 {
        return Err(text_parse("firmware_text", 0, "hex payload has odd length"));
    }
    let mut output = Vec::with_capacity(value.len() / 2);
    let bytes = value.as_bytes();
    for index in (0..bytes.len()).step_by(2) {
        let high = hex_nibble(bytes[index]).ok_or_else(|| {
            text_parse("firmware_text", 0, "hex payload contains an invalid digit")
        })?;
        let low = hex_nibble(bytes[index + 1]).ok_or_else(|| {
            text_parse("firmware_text", 0, "hex payload contains an invalid digit")
        })?;
        output.push((high << 4) | low);
    }
    Ok(output)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn text_parse(kind: &str, line: usize, msg: &str) -> RavelError {
    RavelError::Parse {
        kind: kind.into(),
        offset: (line > 0).then_some(line as u64),
        msg: msg.into(),
    }
}

fn text_limit(line: usize) -> RavelError {
    RavelError::Limit {
        resource: "firmware_text",
        limit: MAX_TEXT_BYTES as u64,
        observed: line as u64,
    }
}

/// Raw load parameters supplied by the analyst (service/IPC boundary).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawParams {
    /// Load base VA the blob is mapped at (display/VA derivation only;
    /// stored RVAs stay blob-relative, App. B.2 rule 3).
    pub base: u64,
    /// Analyst-selected normalised arch id (`x86_64`, `arm`, `riscv32`, …).
    pub arch: Option<String>,
}

/// Raw firmware format implementation.
pub struct RawFormat {
    /// Analyst parameters for this load.
    pub params: RawParams,
}

impl BinaryFormat for RawFormat {
    fn id(&self) -> &'static str {
        "raw"
    }

    fn sniff(&self, _bytes: &[u8]) -> Option<u16> {
        None // explicit selection only — never auto-detected
    }

    fn parse(
        &self,
        image_id: ImageId,
        space_id: AddressSpaceId,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<ParsedBinary, RavelError> {
        if bytes.is_empty() {
            return Err(RavelError::Parse {
                kind: "raw".into(),
                offset: None,
                msg: "empty raw image".into(),
            });
        }
        if bytes.len() as u64 > limits.max_file_bytes {
            return Err(RavelError::Limit {
                resource: "file_bytes",
                limit: limits.max_file_bytes,
                observed: bytes.len() as u64,
            });
        }
        Ok(ParsedBinary {
            format: "raw".into(),
            arch: self.params.arch.clone(),
            preferred_base: self.params.base,
            entry_rva: None,
            space: AddressSpace {
                id: space_id,
                image_id,
                name: "raw".into(),
                base: self.params.base,
            },
            sections: vec![SectionRecord {
                image_id,
                name: ".raw".into(),
                rva: Rva(0),
                vsize: bytes.len() as u64,
                file_off: 0,
                file_size: bytes.len() as u64,
                perms: 5,
                kind: "raw".into(),
            }],
            symbols: Vec::new(),
            relocation_count: 0,
            dwarf_present: false,
            notes: vec![
                "raw firmware: base/arch are analyst-supplied, not detected".into(),
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_never_sniffs_and_maps_whole_blob() {
        let f = RawFormat {
            params: RawParams {
                base: 0x0800_0000,
                arch: Some("arm".into()),
            },
        };
        assert_eq!(f.sniff(b"\x7fELF............"), None);
        let parsed = f
            .parse(
                ImageId::new(),
                AddressSpaceId::new(),
                &[1, 2, 3, 4],
                &Limits::default(),
            )
            .expect("raw parse");
        assert_eq!(parsed.format, "raw");
        assert_eq!(parsed.preferred_base, 0x0800_0000);
        assert_eq!(parsed.sections.len(), 1);
        assert_eq!(parsed.sections[0].vsize, 4);
        assert!(parsed.entry_rva.is_none());
    }

    #[test]
    fn intel_hex_applies_extended_address_and_verifies_checksum() {
        let text = ":020000040800F2\n:0400100001020304E2\n:00000001FF\n";
        let records = parse_intel_hex(text).expect("intel hex");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].address, 0x0800_0010);
        assert_eq!(records[0].data, vec![1, 2, 3, 4]);
        assert_eq!(records[0].format, FirmwareTextFormat::IntelHex);
    }

    #[test]
    fn intel_hex_rejects_checksum_corruption() {
        let error = parse_intel_hex(":0400100001020304E3\n").expect_err("checksum");
        assert!(matches!(error, RavelError::Parse { .. }));
    }

    #[test]
    fn s_record_supports_16_bit_data_records() {
        let records = parse_s_records("S10800100102030405D8\nS9030000FC\n").expect("s record");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].address, 0x0010);
        assert_eq!(records[0].data, vec![1, 2, 3, 4, 5]);
        assert_eq!(records[0].format, FirmwareTextFormat::MotorolaSRecord);
    }

    #[test]
    fn s_record_rejects_invalid_shape() {
        assert!(parse_s_records("S10800100102030405D9\n").is_err());
    }
}
