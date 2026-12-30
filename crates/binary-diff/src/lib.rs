//! Deterministic structural diffing for imported binary analysis snapshots.
//!
//! The engine compares persisted facts, not raw bytes alone. It matches
//! functions by stable entry RVA first, then by a bounded normalized
//! fingerprint, and labels uncertainty instead of inventing semantic
//! equivalence.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Maximum functions compared in one interactive diff.
pub const MAX_FUNCTIONS_PER_DIFF: usize = 100_000;
/// Maximum instruction tokens retained in one fingerprint.
pub const MAX_FINGERPRINT_TOKENS: usize = 4096;
/// Maximum CFG edges retained per function snapshot.
pub const MAX_CFG_EDGES_PER_FUNCTION: usize = 16_384;
/// Maximum string references or call targets retained per function.
pub const MAX_REFS_PER_FUNCTION: usize = 4096;
/// Maximum bytes in one string reference or call target entry.
pub const MAX_REF_BYTES: usize = 256;

/// Function-level structural snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunctionSnapshot {
    /// Stable function id in the source image.
    pub function_id: String,
    /// Entry RVA.
    pub entry_rva: String,
    /// Optional display name.
    pub name: Option<String>,
    /// Normalized instruction mnemonic/shape tokens.
    pub instruction_tokens: Vec<String>,
    /// CFG edges as `(from_block, to_block)` ids.
    pub cfg_edges: Vec<(u32, u32)>,
    /// Referenced string identifiers.
    pub string_refs: Vec<String>,
    /// Called function entry RVAs.
    pub call_targets: Vec<String>,
}

impl FunctionSnapshot {
    /// Validate bounded shape and required identity.
    pub fn validate(&self) -> Result<(), DiffError> {
        if self.function_id.trim().is_empty() || self.entry_rva.trim().is_empty() {
            return Err(DiffError::Invalid("function identity is incomplete".into()));
        }
        if self.instruction_tokens.len() > MAX_FINGERPRINT_TOKENS {
            return Err(DiffError::Limit("instruction fingerprint".into()));
        }
        if self
            .instruction_tokens
            .iter()
            .any(|token| token.is_empty() || token.len() > 128)
        {
            return Err(DiffError::Invalid("instruction token is invalid".into()));
        }
        if self.cfg_edges.len() > MAX_CFG_EDGES_PER_FUNCTION
            || self.string_refs.len() > MAX_REFS_PER_FUNCTION
            || self.call_targets.len() > MAX_REFS_PER_FUNCTION
            || self
                .string_refs
                .iter()
                .chain(self.call_targets.iter())
                .any(|value| value.len() > MAX_REF_BYTES)
        {
            return Err(DiffError::Limit("function reference collections".into()));
        }
        Ok(())
    }

    fn fingerprint(&self) -> Fingerprint {
        Fingerprint {
            instruction_tokens: self.instruction_tokens.clone(),
            cfg_edges: self.cfg_edges.iter().copied().collect(),
            string_refs: self.string_refs.iter().cloned().collect(),
            call_targets: self.call_targets.iter().cloned().collect(),
        }
    }
}

/// Bounded analysis snapshot used as diff input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinarySnapshot {
    /// Image id/hash label.
    pub image_id: String,
    /// Optional source SHA-256.
    pub sha256: Option<String>,
    /// Function facts.
    pub functions: Vec<FunctionSnapshot>,
}

impl BinarySnapshot {
    /// Validate one snapshot.
    pub fn validate(&self) -> Result<(), DiffError> {
        if self.image_id.trim().is_empty() {
            return Err(DiffError::Invalid("snapshot image_id is empty".into()));
        }
        if self.functions.len() > MAX_FUNCTIONS_PER_DIFF {
            return Err(DiffError::Limit("function count".into()));
        }
        let mut ids = BTreeSet::new();
        let mut entries = BTreeSet::new();
        for function in &self.functions {
            function.validate()?;
            if !ids.insert(function.function_id.clone()) {
                return Err(DiffError::Conflict("duplicate function id".into()));
            }
            if !entries.insert(function.entry_rva.clone()) {
                return Err(DiffError::Conflict("duplicate function entry RVA".into()));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Fingerprint {
    instruction_tokens: Vec<String>,
    cfg_edges: BTreeSet<(u32, u32)>,
    string_refs: BTreeSet<String>,
    call_targets: BTreeSet<String>,
}

/// Qualitative similarity band; not a probabilistic verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimilarityBand {
    /// Exact normalized structure.
    Exact,
    /// Strong structural match with bounded changes.
    High,
    /// Some common structure but analyst review is required.
    Medium,
    /// Weak structural overlap.
    Low,
    /// No reliable match.
    Unknown,
}

/// Function change category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FunctionChangeKind {
    /// Function exists only on the left.
    Removed,
    /// Function exists only on the right.
    Added,
    /// Function exists on both with no normalized changes.
    Unchanged,
    /// Function exists on both with structural changes.
    Changed,
    /// A right-side function was matched by fingerprint rather than entry RVA.
    Relocated,
}

/// A single structural function diff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunctionDiff {
    /// Left function id.
    pub left_function_id: Option<String>,
    /// Right function id.
    pub right_function_id: Option<String>,
    /// Left entry RVA.
    pub left_entry_rva: Option<String>,
    /// Right entry RVA.
    pub right_entry_rva: Option<String>,
    /// Change kind.
    pub kind: FunctionChangeKind,
    /// Qualitative similarity.
    pub similarity: SimilarityBand,
    /// Human-readable structural changes.
    pub changes: Vec<String>,
}

/// Whole snapshot structural diff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffReport {
    /// Left image id.
    pub left_image_id: String,
    /// Right image id.
    pub right_image_id: String,
    /// Function diffs.
    pub functions: Vec<FunctionDiff>,
    /// Whether either input was truncated before diff.
    pub truncated: bool,
    /// Algorithm/version provenance.
    pub algorithm: String,
}

/// Structural diff engine.
#[derive(Clone, Copy, Debug, Default)]
pub struct DiffEngine;

impl DiffEngine {
    /// Compare two bounded snapshots.
    pub fn compare(
        &self,
        left: &BinarySnapshot,
        right: &BinarySnapshot,
    ) -> Result<DiffReport, DiffError> {
        left.validate()?;
        right.validate()?;
        let mut left_by_entry = BTreeMap::new();
        let mut right_by_entry = BTreeMap::new();
        for function in &left.functions {
            left_by_entry.insert(function.entry_rva.clone(), function);
        }
        for function in &right.functions {
            right_by_entry.insert(function.entry_rva.clone(), function);
        }
        let mut matched_right = BTreeSet::new();
        let mut output = Vec::new();
        // Native fingerprint prefilter (PLAN-1 PHASE-16 adoption): hash
        // equality is a necessary condition for exact fingerprint equality,
        // so candidates from the index are still fully verified below.
        // Any native failure disables the index and the linear scan runs.
        let hash_index = build_hash_index(&right.functions);

        for function in &left.functions {
            if let Some(right_function) = right_by_entry.get(&function.entry_rva) {
                matched_right.insert(right_function.function_id.clone());
                output.push(diff_pair(function, right_function, false));
                continue;
            }
            if let Some(right_function) = find_fingerprint_match(function, &right.functions, &matched_right, hash_index.as_ref()) {
                matched_right.insert(right_function.function_id.clone());
                output.push(diff_pair(function, right_function, true));
            } else if let Some(right_function) =
                find_structural_match(function, &right.functions, &matched_right)
            {
                matched_right.insert(right_function.function_id.clone());
                output.push(diff_pair(function, right_function, true));
            } else {
                output.push(FunctionDiff {
                    left_function_id: Some(function.function_id.clone()),
                    right_function_id: None,
                    left_entry_rva: Some(function.entry_rva.clone()),
                    right_entry_rva: None,
                    kind: FunctionChangeKind::Removed,
                    similarity: SimilarityBand::Unknown,
                    changes: vec!["function is absent from right snapshot".into()],
                });
            }
        }
        for function in &right.functions {
            if !matched_right.contains(&function.function_id) {
                output.push(FunctionDiff {
                    left_function_id: None,
                    right_function_id: Some(function.function_id.clone()),
                    left_entry_rva: None,
                    right_entry_rva: Some(function.entry_rva.clone()),
                    kind: FunctionChangeKind::Added,
                    similarity: SimilarityBand::Unknown,
                    changes: vec!["function is absent from left snapshot".into()],
                });
            }
        }
        output.sort_by(|left, right| {
            left.left_entry_rva
                .cmp(&right.left_entry_rva)
                .then(left.right_entry_rva.cmp(&right.right_entry_rva))
        });
        Ok(DiffReport {
            left_image_id: left.image_id.clone(),
            right_image_id: right.image_id.clone(),
            functions: output,
            truncated: false,
            algorithm: "structural-cfg-v1".into(),
        })
    }
}

fn native_fingerprint(function: &FunctionSnapshot) -> Option<u64> {
    let tokens: Vec<&str> = function
        .instruction_tokens
        .iter()
        .map(String::as_str)
        .collect();
    let strings: Vec<&str> = function.string_refs.iter().map(String::as_str).collect();
    native_probe::probe_structural_fingerprint(&tokens, &function.cfg_edges, &strings).ok()
}

fn build_hash_index(
    right: &[FunctionSnapshot],
) -> Option<std::collections::HashMap<u64, Vec<usize>>> {
    let mut index: std::collections::HashMap<u64, Vec<usize>> =
        std::collections::HashMap::new();
    for (position, function) in right.iter().enumerate() {
        index.entry(native_fingerprint(function)?).or_default().push(position);
    }
    Some(index)
}

fn find_fingerprint_match<'a>(
    left: &FunctionSnapshot,
    right: &'a [FunctionSnapshot],
    matched_right: &BTreeSet<String>,
    hash_index: Option<&std::collections::HashMap<u64, Vec<usize>>>,
) -> Option<&'a FunctionSnapshot> {
    let fingerprint = left.fingerprint();
    if let Some(index) = hash_index {
        if let Some(hash) = native_fingerprint(left) {
            if let Some(candidates) = index.get(&hash) {
                return candidates
                    .iter()
                    .map(|position| &right[*position])
                    .find(|candidate| {
                        !matched_right.contains(&candidate.function_id)
                            && candidate.fingerprint() == fingerprint
                    });
            }
            return None;
        }
    }
    right.iter().find(|candidate| {
        !matched_right.contains(&candidate.function_id) && candidate.fingerprint() == fingerprint
    })
}

/// CFG-aware relocation fallback (TASK-16.01.002): when absolute call
/// targets were rewritten by relocation, exact fingerprints no longer
/// match. Match only on relocation-invariant structure — CFG edge set,
/// instruction-token multiset, and string-reference set — and only when a
/// single candidate qualifies; ambiguous structures stay Added/Removed.
fn find_structural_match<'a>(
    left: &FunctionSnapshot,
    right: &'a [FunctionSnapshot],
    matched_right: &BTreeSet<String>,
) -> Option<&'a FunctionSnapshot> {
    let sorted_tokens = |tokens: &[String]| {
        let mut sorted = tokens.to_vec();
        sorted.sort();
        sorted
    };
    let left_tokens = sorted_tokens(&left.instruction_tokens);
    let left_edges: BTreeSet<(u32, u32)> = left.cfg_edges.iter().copied().collect();
    let left_strings: BTreeSet<&String> = left.string_refs.iter().collect();
    let mut candidates = right.iter().filter(|candidate| {
        !matched_right.contains(&candidate.function_id)
            && candidate.cfg_edges.iter().copied().collect::<BTreeSet<_>>() == left_edges
            && sorted_tokens(&candidate.instruction_tokens) == left_tokens
            && candidate.string_refs.iter().collect::<BTreeSet<_>>() == left_strings
    });
    let first = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    Some(first)
}

fn diff_pair(left: &FunctionSnapshot, right: &FunctionSnapshot, relocated: bool) -> FunctionDiff {
    let mut changes = Vec::new();
    if left.instruction_tokens != right.instruction_tokens {
        changes.push("normalized instruction sequence changed".into());
    }
    if left.cfg_edges != right.cfg_edges {
        changes.push("control-flow edges changed".into());
    }
    if left.string_refs != right.string_refs {
        changes.push("referenced strings changed".into());
    }
    if left.call_targets != right.call_targets {
        changes.push("call targets changed".into());
    }
    let unchanged = changes.is_empty();
    let similarity = if unchanged {
        SimilarityBand::Exact
    } else if left.cfg_edges == right.cfg_edges && left.instruction_tokens.len() == right.instruction_tokens.len() {
        SimilarityBand::High
    } else if !left.instruction_tokens.is_empty() && !right.instruction_tokens.is_empty() {
        SimilarityBand::Medium
    } else {
        SimilarityBand::Low
    };
    FunctionDiff {
        left_function_id: Some(left.function_id.clone()),
        right_function_id: Some(right.function_id.clone()),
        left_entry_rva: Some(left.entry_rva.clone()),
        right_entry_rva: Some(right.entry_rva.clone()),
        kind: if unchanged {
            if relocated {
                FunctionChangeKind::Relocated
            } else {
                FunctionChangeKind::Unchanged
            }
        } else if relocated {
            FunctionChangeKind::Relocated
        } else {
            FunctionChangeKind::Changed
        },
        similarity,
        changes,
    }
}

/// Diff errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffError {
    /// Invalid snapshot data.
    Invalid(String),
    /// Hard limit exceeded.
    Limit(String),
    /// Conflicting identities.
    Conflict(String),
}

impl std::fmt::Display for DiffError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) | Self::Limit(message) | Self::Conflict(message) => {
                f.write_str(message)
            }
        }
    }
}

impl std::error::Error for DiffError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn function(id: &str, entry: &str, token: &str) -> FunctionSnapshot {
        FunctionSnapshot {
            function_id: id.into(),
            entry_rva: entry.into(),
            name: None,
            instruction_tokens: vec![token.into(), "ret".into()],
            cfg_edges: vec![(0, 1)],
            string_refs: vec!["str:ok".into()],
            call_targets: vec![],
        }
    }

    #[test]
    fn detects_changed_added_and_removed_functions() {
        let left = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![
                function("left-main", "0x1000", "mov"),
                function("left-old", "0x2000", "xor"),
            ],
        };
        let right = BinarySnapshot {
            image_id: "right".into(),
            sha256: None,
            functions: vec![
                function("right-main", "0x1000", "lea"),
                function("right-new", "0x3000", "call"),
            ],
        };
        let report = DiffEngine.compare(&left, &right).expect("diff");
        assert!(report
            .functions
            .iter()
            .any(|diff| diff.kind == FunctionChangeKind::Changed));
        assert!(report
            .functions
            .iter()
            .any(|diff| diff.kind == FunctionChangeKind::Removed));
        assert!(report
            .functions
            .iter()
            .any(|diff| diff.kind == FunctionChangeKind::Added));
    }

    #[test]
    fn matches_relocated_function_by_exact_fingerprint() {
        let left = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![function("left", "0x1000", "mov")],
        };
        let right = BinarySnapshot {
            image_id: "right".into(),
            sha256: None,
            functions: vec![function("right", "0x9000", "mov")],
        };
        let report = DiffEngine.compare(&left, &right).expect("diff");
        assert_eq!(report.functions[0].kind, FunctionChangeKind::Relocated);
        assert_eq!(report.functions[0].similarity, SimilarityBand::Exact);
    }

    #[test]
    fn relocated_match_survives_absolute_call_target_rewrites() {
        let mut left_fn = function("left", "0x1000", "mov");
        left_fn.call_targets = vec!["0x2000".into()];
        let mut right_fn = function("right", "0x9000", "mov");
        right_fn.call_targets = vec!["0xa000".into()];
        let left = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![left_fn],
        };
        let right = BinarySnapshot {
            image_id: "right".into(),
            sha256: None,
            functions: vec![right_fn],
        };
        let report = DiffEngine.compare(&left, &right).expect("diff");
        assert_eq!(report.functions.len(), 1, "{report:?}");
        assert_eq!(report.functions[0].kind, FunctionChangeKind::Relocated);
        assert_eq!(report.functions[0].similarity, SimilarityBand::High);
        assert!(report.functions[0]
            .changes
            .iter()
            .any(|change| change.contains("call targets")));
    }

    #[test]
    fn ambiguous_relocation_candidates_are_not_guessed() {
        let mut left_fn = function("left", "0x1000", "mov");
        left_fn.call_targets = vec!["0x2000".into()];
        let mut first = function("right-a", "0x9000", "mov");
        first.call_targets = vec!["0xa000".into()];
        let mut second = function("right-b", "0xb000", "mov");
        second.call_targets = vec!["0xc000".into()];
        let left = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![left_fn],
        };
        let right = BinarySnapshot {
            image_id: "right".into(),
            sha256: None,
            functions: vec![first, second],
        };
        let report = DiffEngine.compare(&left, &right).expect("diff");
        assert!(report
            .functions
            .iter()
            .all(|diff| diff.kind != FunctionChangeKind::Relocated));
    }

    #[test]
    fn duplicate_entry_rva_and_unbounded_collections_are_rejected() {
        let duplicate = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![
                function("a", "0x1000", "mov"),
                function("b", "0x1000", "xor"),
            ],
        };
        assert!(duplicate.validate().is_err());

        let mut exploded = function("left", "0x1000", "mov");
        exploded.cfg_edges = vec![(0, 1); MAX_CFG_EDGES_PER_FUNCTION + 1];
        let snapshot = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![exploded],
        };
        assert!(snapshot.validate().is_err());

        let mut chatty = function("left", "0x1000", "mov");
        chatty.string_refs = vec!["x".repeat(MAX_REF_BYTES + 1)];
        let snapshot = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![chatty],
        };
        assert!(snapshot.validate().is_err());
    }

    #[test]
    fn relocated_match_survives_large_right_snapshot() {
        let mut right_functions: Vec<FunctionSnapshot> = (0..2000)
            .map(|i| function(&format!("filler-{i}"), &format!("{:#x}", 0x10000 + i * 16), &format!("op{i}")))
            .collect();
        let mut target = function("right", "0x9000", "mov");
        target.call_targets = vec!["0xa000".into()];
        right_functions.push(target);
        let mut left_fn = function("left", "0x1000", "mov");
        left_fn.call_targets = vec!["0x2000".into()];
        let left = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![left_fn],
        };
        let right = BinarySnapshot {
            image_id: "right".into(),
            sha256: None,
            functions: right_functions,
        };
        let report = DiffEngine.compare(&left, &right).expect("diff");
        let relocated = report
            .functions
            .iter()
            .find(|diff| diff.left_function_id.as_deref() == Some("left"))
            .expect("left row");
        assert_eq!(relocated.kind, FunctionChangeKind::Relocated);
        assert_eq!(relocated.similarity, SimilarityBand::High);
    }

    #[test]
    fn rejects_unbounded_fingerprint() {
        let mut snapshot = BinarySnapshot {
            image_id: "left".into(),
            sha256: None,
            functions: vec![function("left", "0x1000", "mov")],
        };
        snapshot.functions[0].instruction_tokens = vec!["x".into(); MAX_FINGERPRINT_TOKENS + 1];
        assert!(DiffEngine.compare(&snapshot, &snapshot).is_err());
    }
}
