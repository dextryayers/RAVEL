//! Declarative security posture checks for release engineering.
//!
//! A missing probe is `not_assessed`, never `pass`. Evidence is redacted at
//! report construction so audit/UI consumers do not need secret knowledge.

use serde::{Deserialize, Serialize};

/// Maximum evidence notes copied into one audit report.
pub const MAX_EVIDENCE_NOTES: usize = 128;
/// Maximum bytes retained from one evidence note.
pub const MAX_EVIDENCE_NOTE_BYTES: usize = 4096;
/// Maximum redaction tokens applied during report construction.
pub const MAX_REDACTION_TOKENS: usize = 1024;

/// Probe inputs collected by platform/build audit jobs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditInput {
    /// Native-trusted plugins require explicit approval.
    pub plugin_native_approval_enforced: Option<bool>,
    /// Plugin filesystem access defaults to deny.
    pub plugin_filesystem_default_deny: Option<bool>,
    /// MCP protocol revision is pinned.
    pub mcp_protocol_pinned: Option<bool>,
    /// Sandbox path guard is enabled.
    pub sandbox_path_guard: Option<bool>,
    /// IPC boundary validates external input.
    pub ipc_validation: Option<bool>,
    /// Parsers enforce byte/count bounds.
    pub parser_bounds: Option<bool>,
    /// Dependency lockfile is present and checked.
    pub dependency_lock_present: Option<bool>,
    /// Additional evidence notes from the audit job.
    pub evidence_notes: Vec<String>,
    /// Values that must never appear in the report.
    pub redaction_tokens: Vec<String>,
}

/// Security check severity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Immediate release blocker.
    Critical,
    /// High-priority hardening item.
    High,
    /// Moderate finding.
    Medium,
    /// Low-priority hygiene item.
    Low,
    /// Informational.
    Info,
}

/// Check result state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    /// Probe passed.
    Pass,
    /// Probe failed.
    Fail,
    /// No verified probe was supplied.
    NotAssessed,
}

/// One auditable security check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityCheck {
    /// Stable check id.
    pub id: String,
    /// Domain.
    pub domain: String,
    /// Severity.
    pub severity: Severity,
    /// Status.
    pub status: CheckStatus,
    /// Redacted evidence.
    pub evidence: Vec<String>,
    /// Remediation guidance.
    pub remediation: String,
}

/// Security posture report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityReport {
    /// Report revision.
    pub revision: u32,
    /// Ordered checks.
    pub checks: Vec<SecurityCheck>,
    /// Scope disclosure.
    pub disclosure: String,
}

impl SecurityReport {
    /// Evaluate only the supplied probes; missing probes remain not assessed.
    pub fn evaluate(input: &AuditInput) -> Self {
        let tokens: Vec<String> = input
            .redaction_tokens
            .iter()
            .take(MAX_REDACTION_TOKENS)
            .cloned()
            .collect();
        let bounded_notes: Vec<String> = input
            .evidence_notes
            .iter()
            .take(MAX_EVIDENCE_NOTES)
            .map(|note| bounded_text(&redact(note, &tokens), MAX_EVIDENCE_NOTE_BYTES))
            .collect();
        let mut checks = vec![
            check(
                "plugin.native_approval",
                "plugin",
                Severity::Critical,
                input.plugin_native_approval_enforced,
                "Require explicit analyst approval before native-trusted execution.",
                &bounded_notes,
            ),
            check(
                "plugin.filesystem_default_deny",
                "plugin",
                Severity::High,
                input.plugin_filesystem_default_deny,
                "Keep plugin filesystem capability denied unless explicitly approved.",
                &bounded_notes,
            ),
            check(
                "mcp.protocol_pinned",
                "mcp",
                Severity::High,
                input.mcp_protocol_pinned,
                "Reject unsupported MCP protocol revisions before dispatch.",
                &bounded_notes,
            ),
            check(
                "sandbox.path_guard",
                "sandbox",
                Severity::Critical,
                input.sandbox_path_guard,
                "Reject path traversal and require a manager-owned session root.",
                &bounded_notes,
            ),
            check(
                "ipc.input_validation",
                "ipc",
                Severity::High,
                input.ipc_validation,
                "Validate every external IPC payload at the boundary.",
                &bounded_notes,
            ),
            check(
                "parser.bounds",
                "parser",
                Severity::Critical,
                input.parser_bounds,
                "Enforce byte, count, recursion, and output caps before parsing.",
                &bounded_notes,
            ),
            check(
                "dependencies.locked",
                "dependencies",
                Severity::Medium,
                input.dependency_lock_present,
                "Review and retain the dependency lockfile in CI.",
                &bounded_notes,
            ),
        ];
        checks.sort_by(|left, right| {
            status_rank(left.status)
                .cmp(&status_rank(right.status))
                .then(left.severity.cmp(&right.severity))
                .then(left.id.cmp(&right.id))
        });
        Self {
            revision: 1,
            checks,
            disclosure: "This is a declarative engineering posture report, not a penetration test or proof of platform-wide safety.".into(),
        }
    }

    /// Checks that block release promotion: Critical/High severity without
    /// a passing verified probe (failed or not assessed).
    pub fn blocking_checks(&self) -> Vec<&SecurityCheck> {
        self.checks
            .iter()
            .filter(|check| {
                matches!(check.severity, Severity::Critical | Severity::High)
                    && check.status != CheckStatus::Pass
            })
            .collect()
    }

    /// True only when no Critical/High check is failed or unassessed.
    pub fn is_release_ready(&self) -> bool {
        self.blocking_checks().is_empty()
    }
}

fn bounded_text(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let mut end = max_bytes;
    while !value.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    value[..end].to_owned()
}

fn check(
    id: &str,
    domain: &str,
    severity: Severity,
    probe: Option<bool>,
    remediation: &str,
    notes: &[String],
) -> SecurityCheck {
    let (status, mut evidence) = match probe {
        Some(true) => (CheckStatus::Pass, vec!["verified probe returned true".into()]),
        Some(false) => (CheckStatus::Fail, vec!["verified probe returned false".into()]),
        None => (CheckStatus::NotAssessed, vec!["no verified probe supplied".into()]),
    };
    evidence.extend(notes.iter().cloned());
    SecurityCheck {
        id: id.into(),
        domain: domain.into(),
        severity,
        status,
        evidence,
        remediation: remediation.into(),
    }
}

fn status_rank(status: CheckStatus) -> u8 {
    match status {
        CheckStatus::Fail => 0,
        CheckStatus::NotAssessed => 1,
        CheckStatus::Pass => 2,
    }
}

fn redact(value: &str, tokens: &[String]) -> String {
    tokens.iter().fold(value.to_owned(), |current, token| {
        if token.is_empty() {
            current
        } else {
            current.replace(token, "[REDACTED]")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deny_defaults_and_enforced_gates_are_passes() {
        let report = SecurityReport::evaluate(&AuditInput {
            plugin_native_approval_enforced: Some(true),
            plugin_filesystem_default_deny: Some(true),
            mcp_protocol_pinned: Some(true),
            sandbox_path_guard: Some(true),
            ipc_validation: Some(true),
            parser_bounds: Some(true),
            dependency_lock_present: Some(true),
            evidence_notes: vec!["checked with SECRET".into()],
            redaction_tokens: vec!["SECRET".into()],
        });
        assert!(report.checks.iter().all(|check| check.status == CheckStatus::Pass));
        assert!(report.disclosure.contains("not a penetration test"));
        assert!(report.checks.iter().all(|check| !check.evidence.join(" ").contains("SECRET")));
    }

    #[test]
    fn missing_probe_is_not_assessed() {
        let report = SecurityReport::evaluate(&AuditInput::default());
        assert!(report
            .checks
            .iter()
            .any(|check| check.status == CheckStatus::NotAssessed));
    }

    #[test]
    fn evidence_notes_are_bounded_in_every_check() {
        let report = SecurityReport::evaluate(&AuditInput {
            evidence_notes: vec!["note SECRET".repeat(2000); 1000],
            redaction_tokens: vec!["SECRET".into()],
            ..AuditInput::default()
        });
        assert!(report
            .checks
            .iter()
            .all(|check| check.evidence.len() <= 1 + MAX_EVIDENCE_NOTES));
        assert!(report
            .checks
            .iter()
            .all(|check| !check.evidence.join(" ").contains("SECRET")));
    }

    #[test]
    fn critical_and_high_gaps_block_release_readiness() {
        let unassessed = SecurityReport::evaluate(&AuditInput::default());
        assert!(!unassessed.is_release_ready());
        assert!(unassessed
            .blocking_checks()
            .iter()
            .any(|check| check.severity == Severity::Critical));

        let mut all_true = AuditInput::default();
        all_true.plugin_native_approval_enforced = Some(true);
        all_true.plugin_filesystem_default_deny = Some(true);
        all_true.mcp_protocol_pinned = Some(true);
        all_true.sandbox_path_guard = Some(true);
        all_true.ipc_validation = Some(true);
        all_true.parser_bounds = Some(true);
        all_true.dependency_lock_present = Some(true);
        let ready = SecurityReport::evaluate(&all_true);
        assert!(ready.is_release_ready());
        assert!(ready.blocking_checks().is_empty());

        let mut one_high_fails = all_true;
        one_high_fails.mcp_protocol_pinned = Some(false);
        let blocked = SecurityReport::evaluate(&one_high_fails);
        assert!(!blocked.is_release_ready());
        assert!(blocked
            .blocking_checks()
            .iter()
            .any(|check| check.id == "mcp.protocol_pinned"));
    }

    #[test]
    fn failures_sort_before_lower_severity_checks() {
        let report = SecurityReport::evaluate(&AuditInput {
            sandbox_path_guard: Some(false),
            parser_bounds: Some(false),
            ..AuditInput::default()
        });
        assert_eq!(report.checks[0].severity, Severity::Critical);
        assert_eq!(report.checks[0].status, CheckStatus::Fail);
    }
}
