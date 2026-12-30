//! Evidence-backed binary intelligence.
//!
//! Indicators are observations and search hits, never malware verdicts. Rule
//! packs are declarative JSON/YARA-subset data with strict bounds; no rule is
//! compiled into executable code or allowed to run arbitrary expressions.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Maximum rules in one imported signature pack.
pub const MAX_RULES_PER_PACK: usize = 10_000;
/// Maximum bytes in one signature needle.
pub const MAX_NEEDLE_BYTES: usize = 4096;
/// Maximum indicators emitted by one report.
pub const MAX_INDICATORS: usize = 10_000;
/// Maximum items in each intelligence input list (names/mnemonics/strings).
pub const MAX_INPUT_ITEMS: usize = 100_000;
/// Maximum bytes in one intelligence input item.
pub const MAX_INPUT_STRING_BYTES: usize = 64 * 1024;

/// Indicator taxonomy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndicatorKind {
    /// Compiler/runtime/library identification signal.
    Identification,
    /// Packer/obfuscation signal.
    Packer,
    /// Crypto-like static pattern.
    CryptoPattern,
    /// Suspicious behavior signal.
    SuspiciousBehavior,
    /// Anti-analysis signal.
    AntiAnalysis,
    /// Imported signature rule hit.
    SignatureMatch,
}

/// Qualitative indicator confidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndicatorConfidence {
    /// Multiple corroborating facts.
    High,
    /// A plausible static signal.
    Medium,
    /// Weak signal requiring analyst review.
    Low,
    /// Signal cannot be assessed.
    Unknown,
}

/// One evidence reference attached to an indicator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndicatorEvidence {
    /// Stable evidence id.
    pub evidence_id: String,
    /// Address/string/import locator in display form.
    pub locator: String,
    /// Why this fact supports the indicator.
    pub rationale: String,
}

/// A non-verdict binary indicator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Indicator {
    /// Stable indicator id.
    pub id: String,
    /// Indicator category.
    pub kind: IndicatorKind,
    /// Short label.
    pub label: String,
    /// Human-readable observation.
    pub observation: String,
    /// Qualitative confidence.
    pub confidence: IndicatorConfidence,
    /// Supporting evidence.
    pub evidence: Vec<IndicatorEvidence>,
    /// Always true for this schema; prevents UI from treating it as verdict.
    pub requires_analyst_review: bool,
}

impl Indicator {
    fn new(
        id: impl Into<String>,
        kind: IndicatorKind,
        label: impl Into<String>,
        observation: impl Into<String>,
        confidence: IndicatorConfidence,
        evidence: Vec<IndicatorEvidence>,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            observation: observation.into(),
            confidence,
            evidence,
            requires_analyst_review: true,
        }
    }
}

/// A static input signal set.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IntelligenceInput {
    /// Image id.
    pub image_id: String,
    /// Imported symbol/import names.
    pub names: Vec<String>,
    /// Normalized instruction mnemonics.
    pub mnemonics: Vec<String>,
    /// Extracted strings.
    pub strings: Vec<String>,
    /// Section-level entropy signals.
    pub sections: Vec<SectionSignal>,
}

/// Section signal used for bounded packer indicators.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionSignal {
    /// Section name.
    pub name: String,
    /// Shannon entropy bits/byte, when measured.
    pub entropy: Option<f32>,
    /// Executable flag.
    pub executable: bool,
}

/// Rule language supported by the safe importer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleLanguage {
    /// Declarative exact/substring rule.
    YaraSubset,
    /// Simple imported string signature.
    StringSignature,
}

/// One safe declarative signature rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureRule {
    /// Stable rule id.
    pub id: String,
    /// Rule language.
    pub language: RuleLanguage,
    /// Display label.
    pub label: String,
    /// Case-insensitive substring needle.
    pub needle: String,
    /// Indicator category on hit.
    pub kind: IndicatorKind,
}

impl SignatureRule {
    /// Validate a rule before storage or matching.
    pub fn validate(&self) -> Result<(), IntelligenceError> {
        if self.id.trim().is_empty() || self.label.trim().is_empty() {
            return Err(IntelligenceError::InvalidRule(
                "rule id and label are required".into(),
            ));
        }
        if self.needle.is_empty() || self.needle.len() > MAX_NEEDLE_BYTES {
            return Err(IntelligenceError::Limit("rule needle".into()));
        }
        if self.needle.contains('\0') {
            return Err(IntelligenceError::InvalidRule(
                "rule needle contains NUL".into(),
            ));
        }
        Ok(())
    }
}

/// Bounded imported rule pack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignaturePack {
    /// Pack identifier.
    pub id: String,
    /// Pack version.
    pub version: String,
    /// Rules.
    pub rules: Vec<SignatureRule>,
}

impl SignaturePack {
    /// Validate all rules and pack bounds.
    pub fn validate(&self) -> Result<(), IntelligenceError> {
        if self.id.trim().is_empty() || self.version.trim().is_empty() {
            return Err(IntelligenceError::InvalidRule(
                "signature pack id/version are required".into(),
            ));
        }
        if self.rules.len() > MAX_RULES_PER_PACK {
            return Err(IntelligenceError::Limit("signature rule count".into()));
        }
        let mut ids = BTreeSet::new();
        for rule in &self.rules {
            rule.validate()?;
            if !ids.insert(rule.id.clone()) {
                return Err(IntelligenceError::InvalidRule(
                    "duplicate signature rule id".into(),
                ));
            }
        }
        Ok(())
    }

    /// Parse only the declarative JSON schema; arbitrary YARA source is not
    /// executed or compiled by this crate.
    pub fn from_json(value: &str) -> Result<Self, IntelligenceError> {
        let pack: Self = serde_json::from_str(value)
            .map_err(|error| IntelligenceError::InvalidRule(error.to_string()))?;
        pack.validate()?;
        Ok(pack)
    }
}

/// Generated indicator report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IntelligenceReport {
    /// Image id.
    pub image_id: String,
    /// Indicators.
    pub indicators: Vec<Indicator>,
    /// Limitations and unassessed dimensions.
    pub limitations: Vec<String>,
    /// Explicit disclosure that indicators are not verdicts.
    pub disclosure: String,
}

/// Deterministic indicator engine.
#[derive(Clone, Debug, Default)]
pub struct IndicatorEngine {
    packs: Vec<SignaturePack>,
}

impl IndicatorEngine {
    /// New empty engine.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a validated declarative pack.
    pub fn add_pack(&mut self, pack: SignaturePack) -> Result<(), IntelligenceError> {
        pack.validate()?;
        self.packs.push(pack);
        Ok(())
    }

    /// Scan bounded static signals.
    pub fn scan(&self, input: &IntelligenceInput) -> Result<IntelligenceReport, IntelligenceError> {
        if input.image_id.trim().is_empty() {
            return Err(IntelligenceError::InvalidInput("image_id is empty".into()));
        }
        if input.names.len() > MAX_INPUT_ITEMS
            || input.mnemonics.len() > MAX_INPUT_ITEMS
            || input.strings.len() > MAX_INPUT_ITEMS
            || input
                .names
                .iter()
                .chain(input.mnemonics.iter())
                .chain(input.strings.iter())
                .any(|item| item.len() > MAX_INPUT_STRING_BYTES)
        {
            return Err(IntelligenceError::Limit("intelligence input bounds".into()));
        }
        let mut indicators = Vec::new();
        scan_names(input, &mut indicators);
        scan_mnemonics(input, &mut indicators);
        scan_strings(input, &mut indicators);
        let invalid_entropy = scan_sections(input, &mut indicators);
        scan_packs(&self.packs, input, &mut indicators);
        // Deterministic dedupe by indicator id: repeated facts (the same
        // mnemonic at thousands of sites) must not flood the report.
        let mut seen = BTreeSet::new();
        indicators.retain(|indicator| seen.insert(indicator.id.clone()));
        if indicators.len() > MAX_INDICATORS {
            indicators.truncate(MAX_INDICATORS);
        }
        let mut limitations = Vec::new();
        if invalid_entropy {
            limitations.push(
                "One or more sections had invalid entropy (outside 0..=8 bits/byte) and were ignored."
                    .into(),
            );
        }
        if input.names.is_empty() {
            limitations.push("No imported symbol or library names were supplied.".into());
        }
        if input.strings.is_empty() {
            limitations.push("No extracted strings were supplied.".into());
        }
        if input.sections.is_empty() {
            limitations.push("No section entropy signals were supplied.".into());
        }
        Ok(IntelligenceReport {
            image_id: input.image_id.clone(),
            indicators,
            limitations,
            disclosure: "Indicators are static observations requiring analyst review; they are not malware, packer, or algorithm verdicts.".into(),
        })
    }
}

fn evidence(kind: &str, value: &str, rationale: &str) -> Vec<IndicatorEvidence> {
    vec![IndicatorEvidence {
        evidence_id: format!("{kind}:{value}"),
        locator: value.into(),
        rationale: rationale.into(),
    }]
}

fn scan_names(input: &IntelligenceInput, output: &mut Vec<Indicator>) {
    for name in &input.names {
        let lower = name.to_ascii_lowercase();
        let (label, kind) = if lower.contains("msvc") || lower.contains("vcruntime") {
            ("Microsoft runtime/compiler signal", IndicatorKind::Identification)
        } else if lower.contains("glibc") || lower.contains("libstdc++") {
            ("GNU/Linux runtime/library signal", IndicatorKind::Identification)
        } else if lower.contains("openssl") || lower.contains("crypto") || lower.contains("bcrypt") {
            ("cryptography-related import/library signal", IndicatorKind::CryptoPattern)
        } else if lower.contains("ptrace") || lower.contains("debugger") || lower.contains("isdebuggerpresent") {
            ("debugger-detection API signal", IndicatorKind::AntiAnalysis)
        } else {
            continue;
        };
        output.push(Indicator::new(
            format!("name:{name}"),
            kind,
            label,
            format!("Observed imported or symbol name `{name}`."),
            IndicatorConfidence::Medium,
            evidence("name", name, "matched a bounded static name pattern"),
        ));
    }
}

fn scan_mnemonics(input: &IntelligenceInput, output: &mut Vec<Indicator>) {
    let crypto = ["aes", "sha", "pclmul", "pmull", "crc32"];
    for mnemonic in &input.mnemonics {
        let lower = mnemonic.to_ascii_lowercase();
        if crypto.iter().any(|needle| lower == *needle) {
            output.push(Indicator::new(
                format!("mnemonic:{mnemonic}"),
                IndicatorKind::CryptoPattern,
                "crypto-like instruction signal",
                format!("Observed mnemonic `{mnemonic}` in normalized instructions."),
                IndicatorConfidence::Low,
                evidence("mnemonic", mnemonic, "instruction mnemonic pattern only"),
            ));
        }
        if lower == "rdtsc" || lower == "int3" || lower == "brk" {
            output.push(Indicator::new(
                format!("anti-analysis:{mnemonic}"),
                IndicatorKind::AntiAnalysis,
                "anti-analysis-like instruction signal",
                format!("Observed `{mnemonic}`; context is required to interpret intent."),
                IndicatorConfidence::Low,
                evidence("mnemonic", mnemonic, "instruction mnemonic pattern only"),
            ));
        }
    }
}

fn scan_strings(input: &IntelligenceInput, output: &mut Vec<Indicator>) {
    const ANTI_ANALYSIS: [&str; 8] = [
        "isdebuggerpresent",
        "checkremotedebuggerpresent",
        "vmware",
        "virtualbox",
        "sandboxie",
        "frida",
        "x64dbg",
        "ollydbg",
    ];
    for string in &input.strings {
        let lower = string.to_ascii_lowercase();
        if ANTI_ANALYSIS.iter().any(|needle| lower.contains(needle)) {
            output.push(Indicator::new(
                format!("string:{string}"),
                IndicatorKind::AntiAnalysis,
                "anti-analysis-like string signal",
                format!("Observed extracted string `{string}`; context is required to interpret intent."),
                IndicatorConfidence::Low,
                evidence("string", string, "extracted string pattern only"),
            ));
        }
    }
}

/// Returns true when any supplied entropy value was outside the valid
/// 0..=8 bits/byte range and therefore ignored instead of signalled.
fn scan_sections(input: &IntelligenceInput, output: &mut Vec<Indicator>) -> bool {
    const PACKER_NAMES: [&str; 4] = ["UPX0", "UPX1", "ASPACK", "MPRESS"];
    let mut invalid_entropy = false;
    for section in &input.sections {
        let upper_name = section.name.trim().to_ascii_uppercase();
        if PACKER_NAMES.iter().any(|needle| upper_name.contains(needle)) {
            output.push(Indicator::new(
                format!("packer-section:{}", section.name),
                IndicatorKind::Packer,
                "known packer section-name signal",
                format!(
                    "Section `{}` matches a known packer section naming pattern.",
                    section.name
                ),
                IndicatorConfidence::Medium,
                evidence("section", &section.name, "packer section name pattern"),
            ));
        }
        if let Some(entropy) = section.entropy {
            if !entropy.is_finite() || !(0.0..=8.0).contains(&entropy) {
                invalid_entropy = true;
                continue;
            }
            if entropy >= 7.2 {
                output.push(Indicator::new(
                    format!("entropy:{}", section.name),
                    IndicatorKind::Packer,
                    "high-entropy section signal",
                    format!(
                        "Section `{}` has measured entropy {:.2} bits/byte; compression or encryption are possibilities, not conclusions.",
                        section.name, entropy
                    ),
                    IndicatorConfidence::Low,
                    evidence(
                        "section",
                        &section.name,
                        "section entropy threshold exceeded",
                    ),
                ));
            }
        }
    }
    invalid_entropy
}

fn scan_packs(
    packs: &[SignaturePack],
    input: &IntelligenceInput,
    output: &mut Vec<Indicator>,
) {
    let corpus = input
        .names
        .iter()
        .chain(input.strings.iter())
        .map(|value| value.to_ascii_lowercase())
        .collect::<Vec<_>>();
    for pack in packs {
        // Native fast path (PLAN-C-CPP NCC-03 adoption): eligible packs are
        // matched in one Aho-Corasick pass over the NUL-joined corpus.
        // Needles cannot contain NUL (rule validation), so a hit can never
        // span corpus entries. Any ineligibility or truncation falls back
        // to the legacy per-rule scan below — semantics identical either way.
        let matched = native_matched_rules(pack, &corpus).unwrap_or_else(|| {
            pack.rules
                .iter()
                .enumerate()
                .filter(|(_, rule)| {
                    let needle = rule.needle.to_ascii_lowercase();
                    corpus.iter().any(|value| value.contains(&needle))
                })
                .map(|(index, _)| index)
                .collect()
        });
        for (index, rule) in pack.rules.iter().enumerate() {
            if matched.contains(&index) {
                output.push(Indicator::new(
                    format!("signature:{}:{}", pack.id, rule.id),
                    rule.kind,
                    rule.label.clone(),
                    format!("Signature pack `{}` matched a bounded declarative needle.", pack.id),
                    IndicatorConfidence::Medium,
                    evidence("signature", &rule.id, "declarative substring match"),
                ));
            }
        }
    }
}

/// Returns the set of matching rule indices via the native Aho-Corasick
/// kernel, or `None` when the pack is ineligible (too many rules/bytes,
/// oversized corpus) or the native scan reports truncation — callers then
/// use the legacy scan so results are never silently incomplete.
fn native_matched_rules(
    pack: &SignaturePack,
    corpus: &[String],
) -> Option<std::collections::BTreeSet<usize>> {
    if pack.rules.len() > native_probe::MAX_AC_PATTERNS {
        return None;
    }
    let needles: Vec<String> = pack
        .rules
        .iter()
        .map(|rule| rule.needle.to_ascii_lowercase())
        .collect();
    let total_needle_bytes: usize = needles.iter().map(String::len).sum();
    if total_needle_bytes > native_probe::MAX_AC_PATTERN_BYTES {
        return None;
    }
    let corpus_bytes: usize = corpus.iter().map(|entry| entry.len() + 1).sum();
    if corpus_bytes > 16 * 1024 * 1024 {
        return None;
    }
    let blob = corpus.join("\0");
    let pattern_refs: Vec<&[u8]> = needles.iter().map(|needle| needle.as_bytes()).collect();
    let (hits, truncated) =
        native_probe::probe_aho_corasick(blob.as_bytes(), &pattern_refs, 100_000).ok()?;
    if truncated {
        return None;
    }
    Some(
        hits.into_iter()
            .map(|(_, pattern_idx)| pattern_idx as usize)
            .collect(),
    )
}

/// Intelligence errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntelligenceError {
    /// Invalid input.
    InvalidInput(String),
    /// Invalid rule/pack.
    InvalidRule(String),
    /// Hard cap exceeded.
    Limit(String),
}

impl std::fmt::Display for IntelligenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(message) | Self::InvalidRule(message) | Self::Limit(message) => {
                f.write_str(message)
            }
        }
    }
}

impl std::error::Error for IntelligenceError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn indicators_are_evidence_backed_and_not_verdicts() {
        let mut engine = IndicatorEngine::new();
        engine
            .add_pack(SignaturePack {
                id: "fixture-pack".into(),
                version: "1".into(),
                rules: vec![SignatureRule {
                    id: "rule-1".into(),
                    language: RuleLanguage::YaraSubset,
                    label: "fixture marker".into(),
                    needle: "suspicious_marker".into(),
                    kind: IndicatorKind::SuspiciousBehavior,
                }],
            })
            .expect("pack");
        let report = engine
            .scan(&IntelligenceInput {
                image_id: "image-1".into(),
                names: vec!["libcrypto.so".into()],
                mnemonics: vec!["rdtsc".into()],
                strings: vec!["suspicious_marker".into()],
                sections: vec![SectionSignal {
                    name: ".text".into(),
                    entropy: Some(7.4),
                    executable: true,
                }],
            })
            .expect("report");
        assert!(report.indicators.len() >= 4);
        assert!(report
            .indicators
            .iter()
            .all(|indicator| indicator.requires_analyst_review));
        assert!(report.disclosure.contains("not malware"));
    }

    #[test]
    fn invalid_signature_pack_is_rejected_before_matching() {
        let value = serde_json::json!({
            "id": "pack",
            "version": "1",
            "rules": [{
                "id": "rule",
                "language": "yara_subset",
                "label": "bad",
                "needle": "",
                "kind": "packer"
            }]
        });
        assert!(SignaturePack::from_json(&value.to_string()).is_err());
    }

    #[test]
    fn repeated_mnemonics_do_not_duplicate_indicators() {
        let report = IndicatorEngine::new()
            .scan(&IntelligenceInput {
                image_id: "image".into(),
                names: vec![],
                mnemonics: vec!["rdtsc".into(), "rdtsc".into(), "aes".into(), "aes".into()],
                strings: vec![],
                sections: vec![],
            })
            .expect("report");
        assert_eq!(report.indicators.len(), 2, "{report:?}");
    }

    #[test]
    fn invalid_entropy_is_disclosed_not_signalled() {
        let report = IndicatorEngine::new()
            .scan(&IntelligenceInput {
                image_id: "image".into(),
                names: vec![],
                mnemonics: vec![],
                strings: vec![],
                sections: vec![SectionSignal {
                    name: ".text".into(),
                    entropy: Some(42.0),
                    executable: true,
                }],
            })
            .expect("report");
        assert!(report
            .indicators
            .iter()
            .all(|indicator| indicator.kind != IndicatorKind::Packer));
        assert!(report
            .limitations
            .iter()
            .any(|value| value.contains("invalid entropy")));
    }

    #[test]
    fn oversized_intelligence_input_is_rejected_before_scanning() {
        let huge_string = IntelligenceInput {
            image_id: "image".into(),
            names: vec![],
            mnemonics: vec![],
            strings: vec!["x".repeat(MAX_INPUT_STRING_BYTES + 1)],
            sections: vec![],
        };
        assert!(matches!(
            IndicatorEngine::new().scan(&huge_string),
            Err(IntelligenceError::Limit(_))
        ));

        let huge_names = IntelligenceInput {
            image_id: "image".into(),
            names: vec!["a".into(); MAX_INPUT_ITEMS + 1],
            mnemonics: vec![],
            strings: vec![],
            sections: vec![],
        };
        assert!(IndicatorEngine::new().scan(&huge_names).is_err());
    }

    #[test]
    fn known_packer_section_names_are_medium_indicators() {
        let report = IndicatorEngine::new()
            .scan(&IntelligenceInput {
                image_id: "image".into(),
                names: vec![],
                mnemonics: vec![],
                strings: vec![],
                sections: vec![SectionSignal {
                    name: "UPX1".into(),
                    entropy: None,
                    executable: true,
                }],
            })
            .expect("report");
        assert!(report.indicators.iter().any(|indicator| {
            indicator.kind == IndicatorKind::Packer
                && indicator.confidence == IndicatorConfidence::Medium
        }));
    }

    #[test]
    fn anti_analysis_strings_are_scanned() {
        let report = IndicatorEngine::new()
            .scan(&IntelligenceInput {
                image_id: "image".into(),
                names: vec![],
                mnemonics: vec![],
                strings: vec![
                    "call IsDebuggerPresent now".into(),
                    "running under vmware".into(),
                ],
                sections: vec![],
            })
            .expect("report");
        assert_eq!(
            report
                .indicators
                .iter()
                .filter(|indicator| indicator.kind == IndicatorKind::AntiAnalysis)
                .count(),
            2,
            "{report:?}"
        );
    }

    #[test]
    fn signature_rule_category_is_honored() {
        let mut engine = IndicatorEngine::new();
        engine
            .add_pack(SignaturePack {
                id: "pack".into(),
                version: "1".into(),
                rules: vec![SignatureRule {
                    id: "rule-1".into(),
                    language: RuleLanguage::StringSignature,
                    label: "injection marker".into(),
                    needle: "virtualalloc".into(),
                    kind: IndicatorKind::SuspiciousBehavior,
                }],
            })
            .expect("pack");
        let report = engine
            .scan(&IntelligenceInput {
                image_id: "image".into(),
                names: vec![],
                mnemonics: vec![],
                strings: vec!["VirtualAlloc".into()],
                sections: vec![],
            })
            .expect("report");
        assert!(report.indicators.iter().any(|indicator| {
            indicator.kind == IndicatorKind::SuspiciousBehavior
        }));
    }

    #[test]
    fn multi_rule_pack_matches_only_matching_rules() {
        let mut engine = IndicatorEngine::new();
        engine
            .add_pack(SignaturePack {
                id: "pack".into(),
                version: "1".into(),
                rules: vec![
                    SignatureRule {
                        id: "hit-a".into(),
                        language: RuleLanguage::StringSignature,
                        label: "alpha".into(),
                        needle: "alpha".into(),
                        kind: IndicatorKind::SuspiciousBehavior,
                    },
                    SignatureRule {
                        id: "miss".into(),
                        language: RuleLanguage::StringSignature,
                        label: "absent".into(),
                        needle: "zzzz".into(),
                        kind: IndicatorKind::SignatureMatch,
                    },
                    SignatureRule {
                        id: "hit-b".into(),
                        language: RuleLanguage::StringSignature,
                        label: "beta".into(),
                        needle: "BETA".into(),
                        kind: IndicatorKind::AntiAnalysis,
                    },
                ],
            })
            .expect("pack");
        let report = engine
            .scan(&IntelligenceInput {
                image_id: "image".into(),
                names: vec!["ALPHA.dll".into()],
                mnemonics: vec![],
                strings: vec!["beta-marker".into()],
                sections: vec![],
            })
            .expect("report");
        let signature_ids: Vec<&str> = report
            .indicators
            .iter()
            .filter(|indicator| indicator.id.starts_with("signature:"))
            .map(|indicator| indicator.id.as_str())
            .collect();
        assert_eq!(signature_ids, vec!["signature:pack:hit-a", "signature:pack:hit-b"]);
        assert!(report
            .indicators
            .iter()
            .filter(|indicator| indicator.id.starts_with("signature:"))
            .all(|indicator| indicator.evidence.iter().all(|e| !e.locator.is_empty())));
    }

    #[test]
    fn high_entropy_alone_is_only_a_low_confidence_indicator() {
        let report = IndicatorEngine::new()
            .scan(&IntelligenceInput {
                image_id: "image".into(),
                names: vec![],
                mnemonics: vec![],
                strings: vec![],
                sections: vec![SectionSignal {
                    name: ".data".into(),
                    entropy: Some(7.8),
                    executable: false,
                }],
            })
            .expect("report");
        assert_eq!(report.indicators.len(), 1);
        assert_eq!(
            report.indicators[0].confidence,
            IndicatorConfidence::Low
        );
    }
}
