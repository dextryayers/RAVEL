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
use shared_types::{AddressSpaceId, ImageId, Limits, RavelError, Rva};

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
}
