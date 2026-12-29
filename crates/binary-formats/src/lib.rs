//! RAVEL `binary-formats` — the format-parser seam (PLAN §7, App. C).
//!
//! `BinaryFormat` implementations (ELF/PE/Mach-O/raw in their own crates)
//! translate vendor bytes into RAVEL's normalised `ParsedBinary` — domain
//! records only, never vendor types past this seam. Detection is
//! magic + structure scored by `sniff`; the registry picks the best score
//! and refuses (typed `Unsupported`) when nothing matches, so unknown
//! files open in the honest unsupported state instead of a silent success.

use app_domain::{AddressSpace, SectionRecord, SymbolRecord};
use serde::{Deserialize, Serialize};
use shared_types::{AddressSpaceId, Confidence, FactMeta, ImageId, Limits, Provenance, RavelError, Rva};

/// Parser provenance helper: every symbol/section fact carries its parser.
pub fn parser_meta(
    format: &str,
    version: &str,
    confidence: Confidence,
    rationale: impl Into<String>,
) -> FactMeta {
    FactMeta::new(
        Provenance::Parser {
            format: format.into(),
            version: version.into(),
        },
        confidence,
        rationale,
    )
}

/// Normalised parse output shared by all format implementations.
/// Records carry the loader-assigned `image_id`/`space_id` so persistence
/// is a mechanical copy (PHASE-02 `project-store` repos).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParsedBinary {
    /// Format id (`elf`, `pe`, `mach-o`, `raw`, `coff`…).
    pub format: String,
    /// Normalised architecture id (`x86_64`, `aarch64`, …), when known.
    pub arch: Option<String>,
    /// Preferred load base every RVA was normalised against (App. B.2).
    pub preferred_base: u64,
    /// Entry-point RVA, when the format provides one.
    pub entry_rva: Option<Rva>,
    /// The (single, for now) address space created for this image.
    pub space: AddressSpace,
    /// Sections/segments in RVA-normalised form.
    pub sections: Vec<SectionRecord>,
    /// Symbols: defined, imports (undefined dynsym/import entries), exports.
    pub symbols: Vec<SymbolRecord>,
    /// Relocation count (records themselves land with analysis phases).
    pub relocation_count: u64,
    /// True when DWARF debug sections are present (ingestion may still be
    /// partial — see `notes`).
    pub dwarf_present: bool,
    /// Honest partial-parse notes (slice selection, deferred debug formats).
    pub notes: Vec<String>,
}

/// One format implementation behind the registry seam.
pub trait BinaryFormat: Send + Sync {
    /// Stable format id.
    fn id(&self) -> &'static str;
    /// Magic + structure sniff score: `Some(1..=100)`, higher is better.
    /// Cheap and allocation-free; never parses deeply.
    fn sniff(&self, bytes: &[u8]) -> Option<u16>;
    /// Parse `bytes` (already size-capped by the loader) into normalised
    /// records. Malformed input is a typed `Parse` error — never a panic.
    fn parse(
        &self,
        image_id: ImageId,
        space_id: AddressSpaceId,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<ParsedBinary, RavelError>;
}

/// Format registry: ordered implementations, best-sniff dispatch.
#[derive(Default)]
pub struct FormatRegistry {
    formats: Vec<Box<dyn BinaryFormat>>,
}

impl FormatRegistry {
    /// Empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register an implementation (later registrations lose sniff ties).
    pub fn register(&mut self, format: Box<dyn BinaryFormat>) {
        self.formats.push(format);
    }

    /// Registered format ids, in registration order.
    pub fn ids(&self) -> Vec<&'static str> {
        self.formats.iter().map(|f| f.id()).collect()
    }

    /// Best sniff match for `bytes`, if any format recognises the shape.
    pub fn detect(&self, bytes: &[u8]) -> Option<(usize, u16)> {
        let mut best: Option<(usize, u16)> = None;
        for (index, format) in self.formats.iter().enumerate() {
            if let Some(score) = format.sniff(bytes) {
                if best.is_none_or(|(_, b)| score > b) {
                    best = Some((index, score));
                }
            }
        }
        best
    }

    /// Detect + parse. Unrecognised input is `Unsupported` with an honest
    /// reason (the UI renders the unsupported-file state from this).
    pub fn parse(
        &self,
        image_id: ImageId,
        space_id: AddressSpaceId,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<ParsedBinary, RavelError> {
        match self.detect(bytes) {
            Some((index, _score)) => {
                self.formats[index].parse(image_id, space_id, bytes, limits)
            }
            None => Err(RavelError::Unsupported {
                feature: "unknown binary format".into(),
                reason: "magic does not match ELF/PE/Mach-O; supply raw load parameters to open as firmware"
                    .into(),
            }),
        }
    }
}

/// Enforce a count cap with the typed `Limit` error (never silent truncation).
pub fn check_count(resource: &'static str, limit: u64, observed: u64) -> Result<(), RavelError> {
    if observed > limit {
        return Err(RavelError::Limit {
            resource,
            limit,
            observed,
        });
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    struct FakeFormat;
    impl BinaryFormat for FakeFormat {
        fn id(&self) -> &'static str {
            "fake"
        }
        fn sniff(&self, bytes: &[u8]) -> Option<u16> {
            bytes.starts_with(b"FAKE").then_some(42)
        }
        fn parse(
            &self,
            image_id: ImageId,
            space_id: AddressSpaceId,
            _bytes: &[u8],
            _limits: &Limits,
        ) -> Result<ParsedBinary, RavelError> {
            Ok(ParsedBinary {
                format: "fake".into(),
                arch: None,
                preferred_base: 0,
                entry_rva: None,
                space: AddressSpace {
                    id: space_id,
                    image_id,
                    name: "default".into(),
                    base: 0,
                },
                sections: Vec::new(),
                symbols: Vec::new(),
                relocation_count: 0,
                dwarf_present: false,
                notes: Vec::new(),
            })
        }
    }

    #[test]
    fn registry_picks_best_sniff_and_refuses_unknown() {
        let mut reg = FormatRegistry::new();
        reg.register(Box::new(FakeFormat));
        assert_eq!(reg.ids(), vec!["fake"]);
        let limits = Limits::default();
        let parsed = reg
            .parse(ImageId::new(), AddressSpaceId::new(), b"FAKEdata", &limits)
            .expect("parse fake");
        assert_eq!(parsed.format, "fake");
        let err = reg
            .parse(ImageId::new(), AddressSpaceId::new(), b"NOPE....", &limits)
            .expect_err("unknown refused");
        assert!(matches!(err, RavelError::Unsupported { .. }), "{err:?}");
    }

    #[test]
    fn count_cap_is_typed_limit() {
        assert!(check_count("symbols", 10, 10).is_ok());
        let e = check_count("symbols", 10, 11).expect_err("over cap");
        assert_eq!(e.wire_code().as_str(), "LIMIT_EXCEEDED");
    }
}
