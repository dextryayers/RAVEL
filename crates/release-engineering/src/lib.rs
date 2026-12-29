//! Evidence-first release and support policy contracts.
//!
//! This crate is deliberately IO-free. Signers, artifact stores, platform
//! runners, clocks, and update transports are injected by the shell/CI layer.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Maximum accepted artifact size in a release record.
pub const MAX_ARTIFACT_BYTES: u64 = 4 * 1024 * 1024 * 1024;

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

/// Supported release target platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TargetPlatform {
    /// Linux x86-64.
    LinuxX64,
    /// Windows x86-64.
    WindowsX64,
    /// macOS Apple Silicon.
    MacosArm64,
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
        for gate in &gates {
            match gate.status {
                GateStatus::Passed => reasons.push(format!("{} passed", gate.id)),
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
}
