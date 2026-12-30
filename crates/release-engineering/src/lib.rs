//! Evidence-first release and support policy contracts.
//!
//! This crate is deliberately IO-free. Signers, artifact stores, platform
//! runners, clocks, and update transports are injected by the shell/CI layer.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Component, Path};
use std::fmt;

/// Maximum accepted artifact size in a release record.
pub const MAX_ARTIFACT_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Maximum support-bundle entries a caller may configure.
pub const MAX_SUPPORT_ENTRIES: usize = 10_000;
/// Maximum support-bundle bytes a caller may configure.
pub const MAX_SUPPORT_BYTES: usize = 64 * 1024 * 1024;
/// Maximum redaction tokens accepted for support/case exports.
pub const MAX_REDACTION_TOKENS: usize = 1024;

/// Release distribution channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReleaseChannel {
    /// Unstable CI artifacts; unsigned artifacts may be listed but not promoted.
    Nightly,
    /// Opt-in pre-release channel.
    Beta,
    /// Stable channel; signed artifacts and all mandatory gates are required.
    Stable,
}

/// Supported desktop release target platform.
///
/// The matrix covers current 32-bit and 64-bit x86 Windows builds, Linux
/// i686/x86-64/AArch64 builds, and both Intel and Apple Silicon macOS builds.
/// A target being modelled here is not evidence that a platform runner has
/// produced or installed an artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TargetPlatform {
    /// Windows 32-bit x86 (`i686-pc-windows-msvc`).
    WindowsI686,
    /// Windows x86-64 (`x86_64-pc-windows-msvc`).
    WindowsX64,
    /// Windows AArch64 (`aarch64-pc-windows-msvc`).
    WindowsArm64,
    /// Linux 32-bit x86 (`i686-unknown-linux-gnu`).
    LinuxI686,
    /// Linux x86-64 (`x86_64-unknown-linux-gnu`).
    LinuxX64,
    /// Linux AArch64 (`aarch64-unknown-linux-gnu`).
    LinuxArm64,
    /// macOS Intel (`x86_64-apple-darwin`).
    MacosX64,
    /// macOS Apple Silicon (`aarch64-apple-darwin`).
    MacosArm64,
}

impl TargetPlatform {
    /// Every desktop target in the release matrix.
    pub const ALL_DESKTOP: [Self; 8] = [
        Self::WindowsI686,
        Self::WindowsX64,
        Self::WindowsArm64,
        Self::LinuxI686,
        Self::LinuxX64,
        Self::LinuxArm64,
        Self::MacosX64,
        Self::MacosArm64,
    ];

    /// Canonical Rust target triple for this platform.
    pub const fn triple(self) -> &'static str {
        match self {
            Self::WindowsI686 => "i686-pc-windows-msvc",
            Self::WindowsX64 => "x86_64-pc-windows-msvc",
            Self::WindowsArm64 => "aarch64-pc-windows-msvc",
            Self::LinuxI686 => "i686-unknown-linux-gnu",
            Self::LinuxX64 => "x86_64-unknown-linux-gnu",
            Self::LinuxArm64 => "aarch64-unknown-linux-gnu",
            Self::MacosX64 => "x86_64-apple-darwin",
            Self::MacosArm64 => "aarch64-apple-darwin",
        }
    }

    /// Parse one canonical desktop target triple.
    pub fn from_triple(triple: &str) -> Result<Self, ReleaseError> {
        Self::ALL_DESKTOP
            .into_iter()
            .find(|platform| platform.triple() == triple)
            .ok_or_else(|| ReleaseError::UnknownTargetTriple(triple.to_owned()))
    }

    /// Whether this is a 32-bit x86 desktop target.
    pub const fn is_32_bit(self) -> bool {
        matches!(self, Self::WindowsI686 | Self::LinuxI686)
    }
}

/// Compact semantic release version.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Version {
    /// Major version.
    pub major: u64,
    /// Minor version.
    pub minor: u64,
    /// Patch version.
    pub patch: u64,
}

impl Version {
    /// Parse exactly `major.minor.patch`; prerelease strings are represented by
    /// the release channel instead.
    pub fn parse(value: &str) -> Result<Self, ReleaseError> {
        let parts: Vec<&str> = value.split('.').collect();
        if parts.len() != 3 || parts.iter().any(|part| part.is_empty()) {
            return Err(ReleaseError::InvalidVersion(value.into()));
        }
        let parse_part = |part: &str| {
            if !part.chars().all(|character| character.is_ascii_digit()) {
                return Err(ReleaseError::InvalidVersion(value.into()));
            }
            part.parse::<u64>()
                .map_err(|_| ReleaseError::InvalidVersion(value.into()))
        };
        Ok(Self {
            major: parse_part(parts[0])?,
            minor: parse_part(parts[1])?,
            patch: parse_part(parts[2])?,
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Signature verification state supplied by a real verifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureState {
    /// Signature was verified against the configured trust policy.
    Verified,
    /// Artifact has no signature.
    Missing,
    /// Signature exists but verification failed.
    Invalid,
    /// No verifier evidence exists.
    NotAssessed,
}

/// Bounded artifact metadata; the bytes stay outside the policy crate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactRecord {
    /// Stable artifact identifier.
    pub id: String,
    /// Artifact version.
    pub version: Version,
    /// Artifact channel.
    pub channel: ReleaseChannel,
    /// Target platform.
    pub platform: TargetPlatform,
    /// Lowercase SHA-256 digest.
    pub sha256: String,
    /// Signature evidence.
    pub signature: SignatureState,
    /// Redacted provenance locator.
    pub provenance: String,
    /// Artifact byte length.
    pub size_bytes: u64,
}

impl ArtifactRecord {
    fn validate(&self) -> Result<(), ReleaseError> {
        if self.id.trim().is_empty()
            || self.provenance.trim().is_empty()
            || self.size_bytes == 0
            || self.size_bytes > MAX_ARTIFACT_BYTES
            || self.sha256.len() != 64
            || !self
                .sha256
                .chars()
                .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase())
        {
            return Err(ReleaseError::InvalidArtifact(self.id.clone()));
        }
        if self.provenance.contains("..") || self.provenance.contains('\0') {
            return Err(ReleaseError::UnsafeProvenance(self.id.clone()));
        }
        Ok(())
    }
}

/// Release gate state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateStatus {
    /// Verified evidence satisfies the gate.
    Passed,
    /// Verified evidence fails the gate.
    Failed,
    /// An approved time-bound exception exists.
    Waived,
    /// No verified evidence was supplied.
    Unavailable,
}

/// Explicit exception for a failed or unavailable gate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiver {
    /// Human actor responsible for the exception.
    pub actor: String,
    /// Specific reason and compensating control.
    pub reason: String,
    /// Unix epoch at which the waiver expires.
    pub expires_at_epoch: u64,
}

impl Waiver {
    fn valid_at(&self, now_epoch: u64) -> bool {
        !self.actor.trim().is_empty()
            && !self.reason.trim().is_empty()
            && self.expires_at_epoch > now_epoch
    }
}

/// One release gate result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateResult {
    /// Stable gate identifier.
    pub id: String,
    /// Whether this gate blocks promotion.
    pub mandatory: bool,
    /// Observed state.
    pub status: GateStatus,
    /// Evidence locators or bounded explanations.
    pub evidence: Vec<String>,
    /// Optional explicit exception.
    pub waiver: Option<Waiver>,
}

/// Candidate promotion input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseCandidate {
    /// Candidate version.
    pub version: Version,
    /// Destination channel.
    pub channel: ReleaseChannel,
    /// Platform artifacts.
    pub artifacts: Vec<ArtifactRecord>,
    /// CI/release gate results.
    pub gates: Vec<GateResult>,
}

/// Release promotion decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseDecision {
    /// True only when the candidate may be promoted.
    pub approved: bool,
    /// Candidate channel.
    pub channel: ReleaseChannel,
    /// Stable reasons for the decision.
    pub reasons: Vec<String>,
    /// Gate records retained for the audit surface.
    pub gates: Vec<GateResult>,
}

impl ReleaseCandidate {
    /// Evaluate a candidate at a supplied clock value.
    pub fn evaluate(&self, now_epoch: u64) -> ReleaseDecision {
        let mut reasons = Vec::new();
        let mut approved = true;
        let gates = self.gates.clone();
        if gates.is_empty() {
            approved = false;
            reasons.push("no release gates supplied".into());
        }
        let mut seen_gate_ids = std::collections::BTreeSet::new();
        for gate in &gates {
            if !seen_gate_ids.insert(gate.id.clone()) {
                approved = false;
                reasons.push(format!("duplicate gate id {}", gate.id));
                continue;
            }
            match gate.status {
                GateStatus::Passed => {
                    if gate.evidence.iter().any(|item| !item.trim().is_empty()) {
                        reasons.push(format!("{} passed", gate.id));
                    } else if gate.mandatory {
                        approved = false;
                        reasons.push(format!("{} passed without evidence", gate.id));
                    } else {
                        reasons.push(format!("{} passed without evidence (non-blocking)", gate.id));
                    }
                }
                GateStatus::Waived => {
                    if gate.waiver.as_ref().is_some_and(|waiver| waiver.valid_at(now_epoch)) {
                        reasons.push(format!("{} waived with an unexpired exception", gate.id));
                    } else if gate.mandatory {
                        approved = false;
                        reasons.push(format!("{} waiver is missing or expired", gate.id));
                    }
                }
                GateStatus::Failed | GateStatus::Unavailable if gate.mandatory => {
                    approved = false;
                    reasons.push(format!("{} is {:?}", gate.id, gate.status).to_lowercase());
                }
                GateStatus::Failed | GateStatus::Unavailable => {
                    reasons.push(format!("{} is non-blocking {:?}", gate.id, gate.status).to_lowercase());
                }
            }
        }
        let matching_artifacts = self
            .artifacts
            .iter()
            .filter(|artifact| artifact.version == self.version && artifact.channel == self.channel)
            .collect::<Vec<_>>();
        if matching_artifacts.is_empty() {
            approved = false;
            reasons.push("no artifact matches candidate version and channel".into());
        }
        for artifact in &self.artifacts {
            if let Err(error) = artifact.validate() {
                approved = false;
                reasons.push(error.to_string());
            }
        }
        if self.channel != ReleaseChannel::Nightly
            && matching_artifacts
                .iter()
                .any(|artifact| artifact.signature != SignatureState::Verified)
        {
            approved = false;
            reasons.push("beta/stable promotion requires verified artifact signatures".into());
        }
        ReleaseDecision {
            approved,
            channel: self.channel,
            reasons,
            gates,
        }
    }
}

/// Update selection policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePolicy {
    /// Whether nightly artifacts may be selected by a nightly installation.
    pub allow_nightly: bool,
}

impl Default for UpdatePolicy {
    fn default() -> Self {
        Self { allow_nightly: true }
    }
}

impl UpdatePolicy {
    /// Select the highest newer, same-channel, signed, platform-compatible
    /// artifact. Stable and beta never accept unsigned records.
    pub fn select(
        &self,
        current: &Version,
        channel: ReleaseChannel,
        platform: TargetPlatform,
        candidates: &[ArtifactRecord],
    ) -> Result<ArtifactRecord, ReleaseError> {
        if channel == ReleaseChannel::Nightly && !self.allow_nightly {
            return Err(ReleaseError::UpdatesDisabled);
        }
        candidates
            .iter()
            .filter(|artifact| {
                artifact.platform == platform
                    && artifact.channel == channel
                    && artifact.version > *current
                    && artifact.validate().is_ok()
                    && (channel == ReleaseChannel::Nightly
                        || artifact.signature == SignatureState::Verified)
            })
            .max_by(|left, right| left.version.cmp(&right.version))
            .cloned()
            .ok_or(ReleaseError::NoCompatibleUpdate)
    }
}

/// Auditable rollback operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackRecord {
    /// Version being left.
    pub from: Version,
    /// Previously verified version being restored.
    pub to: Version,
    /// Human actor or automated release job.
    pub actor: String,
    /// Reason for rollback.
    pub reason: String,
    /// Record time.
    pub recorded_at_epoch: u64,
}

impl RollbackRecord {
    /// Validate rollback provenance and prevent a no-op rollback.
    pub fn validate(&self) -> Result<(), ReleaseError> {
        if self.from <= self.to || self.actor.trim().is_empty() || self.reason.trim().is_empty() {
            return Err(ReleaseError::InvalidRollback);
        }
        Ok(())
    }
}

/// Bounded support-bundle input record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupportRecord {
    /// Relative diagnostic label; host paths are not accepted.
    pub path: String,
    /// Diagnostic text or structured JSON rendered as text.
    pub content: String,
    /// Whether the entire value must be redacted.
    pub sensitive: bool,
}

/// Support-bundle limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupportBundleLimits {
    /// Maximum records retained.
    pub max_entries: usize,
    /// Maximum UTF-8 bytes retained across entries.
    pub max_bytes: usize,
}

impl Default for SupportBundleLimits {
    fn default() -> Self {
        Self {
            max_entries: 128,
            max_bytes: 4 * 1024 * 1024,
        }
    }
}

/// One redacted support-bundle entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupportBundleEntry {
    /// Safe relative label.
    pub path: String,
    /// Redacted, bounded content.
    pub content: String,
}

/// Deterministic support-bundle manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupportBundleManifest {
    /// Manifest revision.
    pub revision: u32,
    /// Generation timestamp supplied by the caller.
    pub generated_at_epoch: u64,
    /// Sorted entries.
    pub entries: Vec<SupportBundleEntry>,
    /// Whether an input cap removed data.
    pub truncated: bool,
    /// User-visible disclosure.
    pub disclosure: String,
    /// SHA-256 over canonical entry metadata/content.
    pub digest: String,
}

impl SupportBundleManifest {
    /// Build a bounded, redacted manifest without reading or writing files.
    pub fn from_records(
        mut records: Vec<SupportRecord>,
        redaction_tokens: &[String],
        limits: SupportBundleLimits,
        generated_at_epoch: u64,
    ) -> Result<Self, ReleaseError> {
        if limits.max_entries == 0
            || limits.max_bytes == 0
            || limits.max_entries > MAX_SUPPORT_ENTRIES
            || limits.max_bytes > MAX_SUPPORT_BYTES
            || redaction_tokens.len() > MAX_REDACTION_TOKENS
        {
            return Err(ReleaseError::SupportLimit);
        }
        records.sort_by(|left, right| left.path.cmp(&right.path));
        let mut seen_paths = std::collections::BTreeSet::new();
        for record in &records {
            validate_support_path(&record.path)?;
            // PHASE-20.01 drill: a secret planted in the path label itself
            // must fail closed — paths are never redacted, so accepting one
            // would leak the token into every digest/serialized bundle.
            if redaction_tokens
                .iter()
                .any(|token| !token.is_empty() && record.path.contains(token.as_str()))
            {
                return Err(ReleaseError::UnsafeSupportPath);
            }
            if !seen_paths.insert(record.path.clone()) {
                return Err(ReleaseError::UnsafeSupportPath);
            }
        }
        let total_records = records.len();
        let mut entries = Vec::new();
        let mut used_bytes = 0usize;
        let mut truncated = false;
        for record in records {
            validate_support_path(&record.path)?;
            if entries.len() >= limits.max_entries {
                truncated = true;
                break;
            }
            let redacted = if record.sensitive {
                "[REDACTED]".to_owned()
            } else {
                redact_support(&record.content, redaction_tokens)
            };
            let remaining = limits.max_bytes.saturating_sub(used_bytes);
            if remaining == 0 {
                truncated = true;
                break;
            }
            let content = bounded_utf8(&redacted, remaining);
            if content.len() < redacted.len() {
                truncated = true;
            }
            used_bytes = used_bytes.saturating_add(content.len());
            entries.push(SupportBundleEntry {
                path: record.path,
                content,
            });
            if used_bytes >= limits.max_bytes {
                truncated = total_records > entries.len();
                break;
            }
        }
        let disclosure = if truncated {
            "Support bundle is bounded and truncated; it is not a complete diagnostic capture.".into()
        } else {
            "Support bundle includes only explicitly supplied, redacted diagnostic records.".into()
        };
        let digest = support_digest(&entries);
        Ok(Self {
            revision: 1,
            generated_at_epoch,
            entries,
            truncated,
            disclosure,
            digest,
        })
    }

    /// Verify the digest and path invariants before export or upload.
    pub fn verify(&self) -> Result<(), ReleaseError> {
        for entry in &self.entries {
            validate_support_path(&entry.path)?;
        }
        if support_digest(&self.entries) != self.digest {
            return Err(ReleaseError::SupportIntegrity);
        }
        Ok(())
    }
}

fn validate_support_path(path: &str) -> Result<(), ReleaseError> {
    let candidate = Path::new(path);
    if path.trim().is_empty()
        || candidate.is_absolute()
        || candidate.components().any(|component| {
            matches!(component, Component::ParentDir | Component::RootDir | Component::Prefix(_))
        })
    {
        return Err(ReleaseError::UnsafeSupportPath);
    }
    Ok(())
}

fn redact_support(value: &str, tokens: &[String]) -> String {
    tokens.iter().fold(value.to_owned(), |current, token| {
        if token.is_empty() {
            current
        } else {
            current.replace(token, "[REDACTED]")
        }
    })
}

fn bounded_utf8(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let mut end = max_bytes;
    while !value.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    value[..end].to_owned()
}

fn support_digest(entries: &[SupportBundleEntry]) -> String {
    let mut hasher = Sha256::new();
    for entry in entries {
        hasher.update(entry.path.as_bytes());
        hasher.update([0]);
        hasher.update(entry.content.as_bytes());
        hasher.update([0xff]);
    }
    format!("{:x}", hasher.finalize())
}

/// Injection seam for a platform/signing implementation.
pub trait ArtifactVerifier {
    /// Return independently observed signature state.
    fn verify(&self, artifact: &ArtifactRecord) -> Result<SignatureState, ReleaseError>;
}

/// Injection seam for an artifact repository.
pub trait ArtifactStore {
    /// Load bounded candidate records for one channel/platform.
    fn list(
        &self,
        channel: ReleaseChannel,
        platform: TargetPlatform,
    ) -> Result<Vec<ArtifactRecord>, ReleaseError>;
}

/// Injection seam for wall-clock access.
pub trait ReleaseClock {
    /// Return Unix epoch seconds.
    fn now_epoch(&self) -> u64;
}

/// Release policy errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReleaseError {
    /// Version syntax is not exactly three numeric components.
    InvalidVersion(String),
    /// Artifact metadata failed validation.
    InvalidArtifact(String),
    /// Artifact provenance contains unsafe path/control data.
    UnsafeProvenance(String),
    /// No candidate satisfies channel/platform/signature policy.
    NoCompatibleUpdate,
    /// Updates were disabled by policy.
    UpdatesDisabled,
    /// Rollback record is not auditable.
    InvalidRollback,
    /// Support bundle limits are zero or otherwise unusable.
    SupportLimit,
    /// Support record path is absolute or traversal-shaped.
    UnsafeSupportPath,
    /// Support-bundle digest does not match its entries.
    SupportIntegrity,
    /// Target triple is outside the supported desktop matrix.
    UnknownTargetTriple(String),
}

impl fmt::Display for ReleaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVersion(value) => write!(formatter, "invalid release version {value:?}"),
            Self::InvalidArtifact(value) => write!(formatter, "invalid artifact metadata {value:?}"),
            Self::UnsafeProvenance(value) => write!(formatter, "unsafe artifact provenance {value:?}"),
            Self::NoCompatibleUpdate => formatter.write_str("no compatible update"),
            Self::UpdatesDisabled => formatter.write_str("updates disabled by policy"),
            Self::InvalidRollback => formatter.write_str("invalid rollback provenance"),
            Self::SupportLimit => formatter.write_str("support bundle limits must be greater than zero"),
            Self::UnsafeSupportPath => formatter.write_str("unsafe support bundle path"),
            Self::SupportIntegrity => formatter.write_str("support bundle integrity verification failed"),
            Self::UnknownTargetTriple(value) => {
                write!(formatter, "unsupported desktop target triple {value:?}")
            }
        }
    }
}

impl std::error::Error for ReleaseError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(version: &str, channel: ReleaseChannel, signature: SignatureState) -> ArtifactRecord {
        ArtifactRecord {
            id: format!("ravel-{version}-linux"),
            version: Version::parse(version).expect("version"),
            channel,
            platform: TargetPlatform::LinuxX64,
            sha256: "a".repeat(64),
            signature,
            provenance: "ci://release/fixture".into(),
            size_bytes: 1024,
        }
    }

    fn gate(id: &str, status: GateStatus, waiver: Option<Waiver>) -> GateResult {
        GateResult {
            id: id.into(),
            mandatory: true,
            status,
            evidence: vec!["fixture evidence".into()],
            waiver,
        }
    }

    #[test]
    fn stable_promotion_fails_closed_on_unavailable_mandatory_gate() {
        let candidate = ReleaseCandidate {
            version: Version::parse("1.0.0").expect("version"),
            channel: ReleaseChannel::Stable,
            artifacts: vec![artifact("1.0.0", ReleaseChannel::Stable, SignatureState::Verified)],
            gates: vec![gate("platform.matrix", GateStatus::Unavailable, None)],
        };
        let decision = candidate.evaluate(1_000);
        assert!(!decision.approved);
        assert!(decision.reasons.iter().any(|reason| reason.contains("unavailable")));
    }

    #[test]
    fn a_valid_expiring_waiver_is_visible_and_can_allow_promotion() {
        let candidate = ReleaseCandidate {
            version: Version::parse("1.0.0").expect("version"),
            channel: ReleaseChannel::Beta,
            artifacts: vec![artifact("1.0.0", ReleaseChannel::Beta, SignatureState::Verified)],
            gates: vec![gate(
                "macos.notarisation",
                GateStatus::Waived,
                Some(Waiver {
                    actor: "release-manager".into(),
                    reason: "runner maintenance window".into(),
                    expires_at_epoch: 2_000,
                }),
            )],
        };
        let decision = candidate.evaluate(1_000);
        assert!(decision.approved);
        assert!(decision.reasons.iter().any(|reason| reason.contains("waived")));
    }

    #[test]
    fn expired_waiver_and_unsigned_stable_artifact_are_rejected() {
        let candidate = ReleaseCandidate {
            version: Version::parse("1.0.0").expect("version"),
            channel: ReleaseChannel::Stable,
            artifacts: vec![artifact("1.0.0", ReleaseChannel::Stable, SignatureState::Missing)],
            gates: vec![gate(
                "security.audit",
                GateStatus::Waived,
                Some(Waiver {
                    actor: "release-manager".into(),
                    reason: "temporary exception".into(),
                    expires_at_epoch: 999,
                }),
            )],
        };
        let decision = candidate.evaluate(1_000);
        assert!(!decision.approved);
        assert!(decision.reasons.iter().any(|reason| reason.contains("expired")));
        assert!(decision.reasons.iter().any(|reason| reason.contains("signature")));
    }

    #[test]
    fn desktop_platform_matrix_covers_windows_linux_and_macos_architectures() {
        let expected = [
            (TargetPlatform::WindowsI686, "i686-pc-windows-msvc"),
            (TargetPlatform::WindowsX64, "x86_64-pc-windows-msvc"),
            (TargetPlatform::WindowsArm64, "aarch64-pc-windows-msvc"),
            (TargetPlatform::LinuxI686, "i686-unknown-linux-gnu"),
            (TargetPlatform::LinuxX64, "x86_64-unknown-linux-gnu"),
            (TargetPlatform::LinuxArm64, "aarch64-unknown-linux-gnu"),
            (TargetPlatform::MacosX64, "x86_64-apple-darwin"),
            (TargetPlatform::MacosArm64, "aarch64-apple-darwin"),
        ];
        assert_eq!(TargetPlatform::ALL_DESKTOP.len(), expected.len());
        for (platform, triple) in expected {
            assert_eq!(platform.triple(), triple);
            assert_eq!(TargetPlatform::from_triple(triple), Ok(platform));
            assert!(TargetPlatform::ALL_DESKTOP.contains(&platform));
        }
        assert!(TargetPlatform::WindowsI686.is_32_bit());
        assert!(TargetPlatform::LinuxI686.is_32_bit());
        assert!(!TargetPlatform::WindowsX64.is_32_bit());
        assert!(!TargetPlatform::MacosArm64.is_32_bit());
        assert!(matches!(
            TargetPlatform::from_triple("riscv64gc-unknown-linux-gnu"),
            Err(ReleaseError::UnknownTargetTriple(_))
        ));
    }

    #[test]
    fn update_selection_is_monotonic_and_channel_compatible() {
        let policy = UpdatePolicy::default();
        let candidates = vec![
            artifact("1.1.0", ReleaseChannel::Stable, SignatureState::Verified),
            artifact("1.3.0", ReleaseChannel::Beta, SignatureState::Verified),
            artifact("1.2.0", ReleaseChannel::Stable, SignatureState::Verified),
            artifact("0.9.0", ReleaseChannel::Stable, SignatureState::Verified),
        ];
        let selected = policy
            .select(
                &Version::parse("1.0.0").expect("version"),
                ReleaseChannel::Stable,
                TargetPlatform::LinuxX64,
                &candidates,
            )
            .expect("selection");
        assert_eq!(selected.version, Version::parse("1.2.0").expect("version"));
    }

    #[test]
    fn candidate_without_gates_or_evidence_is_not_approved() {
        let no_gates = ReleaseCandidate {
            version: Version::parse("1.0.0").expect("version"),
            channel: ReleaseChannel::Stable,
            artifacts: vec![artifact("1.0.0", ReleaseChannel::Stable, SignatureState::Verified)],
            gates: vec![],
        };
        let decision = no_gates.evaluate(1_000);
        assert!(!decision.approved);
        assert!(decision.reasons.iter().any(|reason| reason.contains("no release gates")));

        let mut hollow = gate("platform.matrix", GateStatus::Passed, None);
        hollow.evidence = vec![];
        let no_evidence = ReleaseCandidate {
            version: Version::parse("1.0.0").expect("version"),
            channel: ReleaseChannel::Stable,
            artifacts: vec![artifact("1.0.0", ReleaseChannel::Stable, SignatureState::Verified)],
            gates: vec![hollow],
        };
        assert!(!no_evidence.evaluate(1_000).approved);

        let duplicate = ReleaseCandidate {
            version: Version::parse("1.0.0").expect("version"),
            channel: ReleaseChannel::Stable,
            artifacts: vec![artifact("1.0.0", ReleaseChannel::Stable, SignatureState::Verified)],
            gates: vec![
                gate("platform.matrix", GateStatus::Passed, None),
                gate("platform.matrix", GateStatus::Passed, None),
            ],
        };
        assert!(!duplicate.evaluate(1_000).approved);
    }

    #[test]
    fn update_selection_skips_invalid_artifact_records() {
        let policy = UpdatePolicy::default();
        let mut invalid_newer = artifact("1.3.0", ReleaseChannel::Stable, SignatureState::Verified);
        invalid_newer.sha256 = "bad".into();
        let candidates = vec![
            invalid_newer,
            artifact("1.2.0", ReleaseChannel::Stable, SignatureState::Verified),
        ];
        let selected = policy
            .select(
                &Version::parse("1.0.0").expect("version"),
                ReleaseChannel::Stable,
                TargetPlatform::LinuxX64,
                &candidates,
            )
            .expect("selection");
        assert_eq!(selected.version, Version::parse("1.2.0").expect("version"));
    }

    #[test]
    fn support_bundle_rejects_duplicate_paths_and_oversized_limits() {
        let record = |content: &str| SupportRecord {
            path: "logs/app.log".into(),
            content: content.into(),
            sensitive: false,
        };
        let duplicate = SupportBundleManifest::from_records(
            vec![record("one"), record("two")],
            &[],
            SupportBundleLimits::default(),
            10,
        );
        assert!(duplicate.is_err());

        let oversized = SupportBundleManifest::from_records(
            vec![record("one")],
            &[],
            SupportBundleLimits {
                max_entries: MAX_SUPPORT_ENTRIES + 1,
                max_bytes: 1024,
            },
            10,
        );
        assert!(matches!(oversized, Err(ReleaseError::SupportLimit)));
    }
}
