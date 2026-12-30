//! Portable, bounded evidence notebook contracts for PHASE-15.
//!
//! A case bundle is a deterministic export of analyst evidence. Every entry
//! must retain its provenance; secrets are redacted at export time and the
//! integrity digest covers only canonical, redacted metadata.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fmt;

/// Current case-bundle schema revision.
pub const CURRENT_SCHEMA_REVISION: u32 = 1;
/// Hard ceiling on entries accepted in one exported or imported bundle.
pub const MAX_BUNDLE_ENTRIES: usize = 100_000;
/// Hard ceiling on one claim accepted in an exported or imported bundle.
pub const MAX_BUNDLE_CLAIM_BYTES: usize = 1024 * 1024;

/// Analyst confidence attached to an evidence claim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceConfidence {
    /// Directly observed or tool-verified evidence.
    High,
    /// Supported by one credible source.
    Medium,
    /// Weak or indirect support.
    Low,
    /// Explicitly not assessed.
    #[default]
    Unknown,
}

impl fmt::Display for EvidenceConfidence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Unknown => "unknown",
        })
    }
}

/// Where an evidence claim came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// Producing component, tool, or analyst workflow.
    pub source: String,
    /// Address, file-relative locator, or evidence reference.
    pub locator: String,
}

/// One evidence-first notebook entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceEntry {
    /// Stable entry identifier inside one case.
    pub id: String,
    /// Bounded claim text.
    pub claim: String,
    /// Confidence in the claim.
    pub confidence: EvidenceConfidence,
    /// Required provenance for the claim.
    pub provenance: Provenance,
}

/// Export/import bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseLimits {
    /// Maximum entries in one bundle.
    pub max_entries: usize,
    /// Maximum UTF-8 bytes in one claim.
    pub max_claim_bytes: usize,
}

impl Default for CaseLimits {
    fn default() -> Self {
        Self {
            max_entries: 512,
            max_claim_bytes: 16_384,
        }
    }
}

/// Deterministic, portable evidence bundle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseBundle {
    /// Case identifier supplied by the analyst/project.
    pub case_id: String,
    /// Schema revision.
    pub schema_revision: u32,
    /// Notebook revision at export time.
    pub notebook_revision: u64,
    /// Sorted evidence entries.
    pub entries: Vec<EvidenceEntry>,
    /// Canonical SHA-256 integrity digest.
    pub integrity: String,
}

impl CaseBundle {
    /// Export evidence after validation and redaction.
    pub fn export(
        case_id: &str,
        notebook_revision: u64,
        mut entries: Vec<EvidenceEntry>,
        redaction_tokens: &[String],
        limits: CaseLimits,
    ) -> Result<Self, CaseError> {
        if case_id.trim().is_empty() {
            return Err(CaseError::InvalidCaseId);
        }
        if limits.max_entries == 0
            || limits.max_claim_bytes == 0
            || limits.max_entries > MAX_BUNDLE_ENTRIES
            || limits.max_claim_bytes > MAX_BUNDLE_CLAIM_BYTES
        {
            return Err(CaseError::EvidenceLimit);
        }
        let safe_case_id = redact_text(case_id, redaction_tokens);
        if safe_case_id.trim().is_empty() {
            return Err(CaseError::InvalidCaseId);
        }
        if entries.len() > limits.max_entries {
            return Err(CaseError::EvidenceLimit);
        }

        entries.sort_by(|left, right| left.id.cmp(&right.id));
        let mut seen = BTreeSet::new();
        let mut redacted_entries = Vec::with_capacity(entries.len());
        for mut entry in entries {
            if !seen.insert(entry.id.clone()) {
                return Err(CaseError::DuplicateEvidenceId(entry.id));
            }
            validate_entry_shape(&entry)?;
            if entry.claim.len() > limits.max_claim_bytes {
                return Err(CaseError::EvidenceLimit);
            }
            entry.id = redact_text(&entry.id, redaction_tokens);
            entry.claim = redact_text(&entry.claim, redaction_tokens);
            entry.provenance.source = redact_text(&entry.provenance.source, redaction_tokens);
            entry.provenance.locator = redact_text(&entry.provenance.locator, redaction_tokens);
            validate_entry_shape(&entry)?;
            redacted_entries.push(entry);
        }

        let bundle = Self {
            case_id: safe_case_id,
            schema_revision: CURRENT_SCHEMA_REVISION,
            notebook_revision,
            entries: redacted_entries,
            integrity: String::new(),
        };
        Ok(Self {
            integrity: bundle.compute_integrity(),
            ..bundle
        })
    }

    /// Verify schema, ordering, uniqueness, shape, and integrity.
    pub fn verify(&self) -> Result<(), CaseError> {
        if self.schema_revision != CURRENT_SCHEMA_REVISION {
            return Err(CaseError::SchemaMismatch {
                expected: CURRENT_SCHEMA_REVISION,
                found: self.schema_revision,
            });
        }
        if self.case_id.trim().is_empty() {
            return Err(CaseError::InvalidCaseId);
        }
        if self.entries.len() > MAX_BUNDLE_ENTRIES {
            return Err(CaseError::EvidenceLimit);
        }
        let mut previous_id: Option<&str> = None;
        for entry in &self.entries {
            validate_entry_shape(entry)?;
            if entry.claim.len() > MAX_BUNDLE_CLAIM_BYTES {
                return Err(CaseError::EvidenceLimit);
            }
            if let Some(previous) = previous_id {
                if previous == entry.id {
                    return Err(CaseError::DuplicateEvidenceId(entry.id.clone()));
                }
                if previous > entry.id.as_str() {
                    return Err(CaseError::UnsortedEntries);
                }
            }
            previous_id = Some(entry.id.as_str());
        }
        if self.integrity != self.compute_integrity() {
            return Err(CaseError::IntegrityMismatch);
        }
        Ok(())
    }

    /// Serialize the verified bundle as deterministic JSON text.
    pub fn to_json(&self) -> Result<String, CaseError> {
        self.verify()?;
        serde_json::to_string_pretty(self).map_err(|error| CaseError::Serialization(error.to_string()))
    }

    /// Parse and verify a bundle supplied as JSON text.
    pub fn from_json(text: &str) -> Result<Self, CaseError> {
        if text.len() > MAX_CASE_JSON_BYTES {
            return Err(CaseError::EvidenceLimit);
        }
        let bundle: Self =
            serde_json::from_str(text).map_err(|error| CaseError::Serialization(error.to_string()))?;
        bundle.verify()?;
        Ok(bundle)
    }

    fn compute_integrity(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"ravel-case-bundle-v1\0");
        hasher.update(self.case_id.as_bytes());
        hasher.update([0]);
        hasher.update(self.schema_revision.to_le_bytes());
        hasher.update(self.notebook_revision.to_le_bytes());
        for entry in &self.entries {
            hasher.update(entry.id.as_bytes());
            hasher.update([0]);
            hasher.update(entry.claim.as_bytes());
            hasher.update([0]);
            hasher.update(entry.confidence.to_string().as_bytes());
            hasher.update([0]);
            hasher.update(entry.provenance.source.as_bytes());
            hasher.update([0]);
            hasher.update(entry.provenance.locator.as_bytes());
            hasher.update([0xff]);
        }
        format!("{:x}", hasher.finalize())
    }
}

/// Maximum serialized bundle accepted on import.
pub const MAX_CASE_JSON_BYTES: usize = 16 * 1024 * 1024;

fn validate_entry_shape(entry: &EvidenceEntry) -> Result<(), CaseError> {
    if entry.id.trim().is_empty()
        || !entry.id.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '-' | '_' | '.')
        })
    {
        return Err(CaseError::InvalidEvidenceId(entry.id.clone()));
    }
    if entry.claim.trim().is_empty() {
        return Err(CaseError::EmptyClaim(entry.id.clone()));
    }
    if entry.provenance.source.trim().is_empty()
        || entry.provenance.locator.trim().is_empty()
        || entry.provenance.source.len() > 256
        || entry.provenance.locator.len() > 512
        || entry.provenance.source.contains(['\0', '\n', '\r'])
        || entry.provenance.locator.contains(['\0', '\n', '\r'])
    {
        return Err(CaseError::InvalidProvenance(entry.id.clone()));
    }
    Ok(())
}

fn redact_text(value: &str, tokens: &[String]) -> String {
    tokens.iter().fold(value.to_owned(), |current, token| {
        if token.is_empty() {
            current
        } else {
            current.replace(token, "[REDACTED]")
        }
    })
}

/// Case-bundle validation and serialization errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaseError {
    /// Case identifier is empty.
    InvalidCaseId,
    /// Evidence identifier is empty or contains unsafe characters.
    InvalidEvidenceId(String),
    /// Evidence claim is empty after validation/redaction.
    EmptyClaim(String),
    /// Provenance is missing or oversized.
    InvalidProvenance(String),
    /// Entry count or claim size exceeds configured limits.
    EvidenceLimit,
    /// Two entries share one identifier.
    DuplicateEvidenceId(String),
    /// Imported entries are not in canonical order.
    UnsortedEntries,
    /// Imported schema is newer or otherwise unsupported.
    SchemaMismatch {
        /// Supported schema revision.
        expected: u32,
        /// Schema revision found in the bundle.
        found: u32,
    },
    /// Canonical digest does not match the bundle contents.
    IntegrityMismatch,
    /// JSON parsing or serialization failed.
    Serialization(String),
}

impl fmt::Display for CaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCaseId => formatter.write_str("case id must not be empty"),
            Self::InvalidEvidenceId(id) => write!(formatter, "invalid evidence id {id:?}"),
            Self::EmptyClaim(id) => write!(formatter, "evidence {id:?} has an empty claim"),
            Self::InvalidProvenance(id) => write!(formatter, "evidence {id:?} has invalid provenance"),
            Self::EvidenceLimit => formatter.write_str("case evidence exceeds configured limits"),
            Self::DuplicateEvidenceId(id) => write!(formatter, "duplicate evidence id {id:?}"),
            Self::UnsortedEntries => formatter.write_str("case entries are not in canonical order"),
            Self::SchemaMismatch { expected, found } => {
                write!(formatter, "case schema {found} is unsupported; expected {expected}")
            }
            Self::IntegrityMismatch => formatter.write_str("case bundle integrity verification failed"),
            Self::Serialization(message) => write!(formatter, "case bundle serialization failed: {message}"),
        }
    }
}

impl std::error::Error for CaseError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, claim: &str) -> EvidenceEntry {
        EvidenceEntry {
            id: id.into(),
            claim: claim.into(),
            confidence: EvidenceConfidence::High,
            provenance: Provenance {
                source: "binary-loader".into(),
                locator: "rva:0x401000".into(),
            },
        }
    }

    #[test]
    fn export_redacts_and_orders_evidence_deterministically() {
        let bundle = CaseBundle::export(
            "case-alpha",
            3,
            vec![
                entry("zeta", "secret=SECRET_VALUE"),
                entry("alpha", "entry point observed"),
            ],
            &["SECRET_VALUE".into()],
            CaseLimits::default(),
        )
        .expect("bundle");
        assert_eq!(bundle.entries[0].id, "alpha");
        assert!(!bundle.entries[1].claim.contains("SECRET_VALUE"));
        assert!(bundle.verify().is_ok());

        let json = bundle.to_json().expect("json");
        let imported = CaseBundle::from_json(&json).expect("import");
        assert_eq!(bundle.integrity, imported.integrity);
    }

    #[test]
    fn duplicate_ids_and_oversized_claims_are_rejected() {
        let duplicate = CaseBundle::export(
            "case-alpha",
            1,
            vec![entry("same", "one"), entry("same", "two")],
            &[],
            CaseLimits::default(),
        );
        assert!(matches!(duplicate, Err(CaseError::DuplicateEvidenceId(_))));

        let oversized = CaseBundle::export(
            "case-alpha",
            1,
            vec![entry("large", &"x".repeat(65_000))],
            &[],
            CaseLimits {
                max_entries: 10,
                max_claim_bytes: 128,
            },
        );
        assert!(matches!(oversized, Err(CaseError::EvidenceLimit)));
    }

    #[test]
    fn export_redacts_case_id_and_fails_closed_on_secret_in_entry_id() {
        let bundle = CaseBundle::export(
            "case-secretvalue",
            1,
            vec![entry("plain", "observed")],
            &["secretvalue".into()],
            CaseLimits::default(),
        )
        .expect("bundle");
        assert!(!bundle.case_id.contains("secretvalue"), "{}", bundle.case_id);

        let leaky_id = CaseBundle::export(
            "case-alpha",
            1,
            vec![entry("secretvalue-item", "observed")],
            &["secretvalue".into()],
            CaseLimits::default(),
        );
        assert!(leaky_id.is_err(), "secret-bearing entry id must fail closed, got {leaky_id:?}");
    }

    #[test]
    fn verify_enforces_hard_ceilings_on_imported_bundles() {
        let entries: Vec<EvidenceEntry> = (0..=MAX_BUNDLE_ENTRIES)
            .map(|index| entry(&format!("e{index:06}"), "claim"))
            .collect();
        let mut bundle = CaseBundle {
            case_id: "case-alpha".into(),
            schema_revision: CURRENT_SCHEMA_REVISION,
            notebook_revision: 1,
            entries,
            integrity: String::new(),
        };
        bundle.integrity = bundle.compute_integrity();
        assert!(matches!(bundle.verify(), Err(CaseError::EvidenceLimit)));
    }

    #[test]
    fn export_rejects_limits_above_hard_ceilings() {
        let result = CaseBundle::export(
            "case-alpha",
            1,
            vec![entry("one", "claim")],
            &[],
            CaseLimits {
                max_entries: MAX_BUNDLE_ENTRIES + 1,
                max_claim_bytes: 128,
            },
        );
        assert!(matches!(result, Err(CaseError::EvidenceLimit)));
    }

    #[test]
    fn schema_mismatch_and_tampering_fail_integrity_checks() {
        let mut bundle = CaseBundle::export(
            "case-alpha",
            1,
            vec![entry("one", "claim")],
            &[],
            CaseLimits::default(),
        )
        .expect("bundle");
        bundle.schema_revision = 99;
        assert!(matches!(bundle.verify(), Err(CaseError::SchemaMismatch { .. })));

        let mut bundle = CaseBundle::export(
            "case-alpha",
            1,
            vec![entry("one", "claim")],
            &[],
            CaseLimits::default(),
        )
        .expect("bundle");
        bundle.entries[0].claim = "changed".into();
        assert!(matches!(bundle.verify(), Err(CaseError::IntegrityMismatch)));
    }
}
