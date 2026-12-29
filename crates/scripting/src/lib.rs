//! Bounded automation scripting contracts.
//!
//! The host validates policy and redacts output before an injected Python or
//! automation runner can be called. This crate never spawns a shell or Python
//! process itself.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Maximum arguments passed through the automation seam.
pub const MAX_SCRIPT_ARGS: usize = 128;

/// Host policy for one automation run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptPolicy {
    /// Exact command identifiers allowed by the host.
    pub allowed_commands: BTreeSet<String>,
    /// Whether the injected runner may access project files.
    pub allow_filesystem: bool,
    /// Whether the injected runner may access a network.
    pub allow_network: bool,
    /// Combined stdout/stderr byte cap.
    pub max_output_bytes: usize,
    /// Wall-clock budget in milliseconds.
    pub timeout_ms: u64,
    /// Values to redact from runner output.
    pub redaction_tokens: Vec<String>,
}

impl ScriptPolicy {
    fn validate(&self) -> Result<(), ScriptError> {
        if self.max_output_bytes == 0 || self.timeout_ms == 0 {
            return Err(ScriptError::InvalidPolicy(
                "output and timeout limits must be greater than zero".into(),
            ));
        }
        Ok(())
    }
}

/// One structured automation request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptRequest {
    /// Stable run id.
    pub request_id: String,
    /// Allowlisted command identifier, never a shell string.
    pub command: String,
    /// Positional structured arguments.
    pub args: Vec<String>,
    /// Whether this request needs filesystem access.
    pub needs_filesystem: bool,
    /// Whether this request needs network access.
    pub needs_network: bool,
}

impl ScriptRequest {
    fn validate(&self) -> Result<(), ScriptError> {
        if self.request_id.trim().is_empty() || self.command.trim().is_empty() {
            return Err(ScriptError::InvalidRequest(
                "request_id and command are required".into(),
            ));
        }
        if self.args.len() > MAX_SCRIPT_ARGS
            || self
                .args
                .iter()
                .any(|argument| argument.len() > 16 * 1024)
        {
            return Err(ScriptError::Limit("script argument bounds".into()));
        }
        Ok(())
    }
}

/// Raw result returned by an injected script runner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptOutcome {
    /// Standard output.
    pub stdout: String,
    /// Standard error.
    pub stderr: String,
    /// Measured wall-clock duration.
    pub elapsed_ms: u64,
    /// Whether the runner completed normally.
    pub completed: bool,
}

/// Script terminal status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptStatus {
    /// Request completed within policy.
    Completed,
    /// Request was denied before runner access.
    Denied,
    /// Runner or output policy failed.
    Failed,
    /// Timeout budget was exceeded.
    TimedOut,
}

/// Automation audit event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptAuditEvent {
    /// Request id.
    pub request_id: String,
    /// Action.
    pub action: String,
    /// Decision.
    pub decision: String,
    /// Safe detail.
    pub detail: String,
}

/// Redacted script result exposed to UI/MCP callers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptRun {
    /// Request id.
    pub request_id: String,
    /// Terminal status.
    pub status: ScriptStatus,
    /// Redacted standard output.
    pub stdout: String,
    /// Redacted standard error.
    pub stderr: String,
    /// Whether one or more values were redacted.
    pub redacted: bool,
    /// Audit events.
    pub audit: Vec<ScriptAuditEvent>,
}

/// Injected runner boundary for Python/MCP automation implementations.
pub trait ScriptRunner {
    /// Run one already policy-admitted request.
    fn run(&mut self, request: &ScriptRequest) -> Result<ScriptOutcome, ScriptError>;
}

/// Bounded policy host.
#[derive(Clone, Debug)]
pub struct ScriptHost {
    policy: ScriptPolicy,
}

impl ScriptHost {
    /// Create a host with a caller-provided policy.
    pub fn new(policy: ScriptPolicy) -> Self {
        Self { policy }
    }

    /// Admit and run one request through the injected runner.
    pub fn run<R: ScriptRunner>(
        &mut self,
        request: ScriptRequest,
        runner: &mut R,
    ) -> Result<ScriptRun, ScriptError> {
        self.policy.validate()?;
        request.validate()?;
        if !self.policy.allowed_commands.contains(&request.command)
            || (request.needs_filesystem && !self.policy.allow_filesystem)
            || (request.needs_network && !self.policy.allow_network)
        {
            return Ok(denied(&request, "command or capability is not allowlisted"));
        }
        let outcome = runner.run(&request)?;
        let (stdout, stdout_redacted) = redact(&outcome.stdout, &self.policy.redaction_tokens);
        let (stderr, stderr_redacted) = redact(&outcome.stderr, &self.policy.redaction_tokens);
        let redacted = stdout_redacted || stderr_redacted;
        let output_bytes = stdout.len().saturating_add(stderr.len());
        let status = if outcome.elapsed_ms > self.policy.timeout_ms {
            ScriptStatus::TimedOut
        } else if output_bytes > self.policy.max_output_bytes || !outcome.completed {
            ScriptStatus::Failed
        } else {
            ScriptStatus::Completed
        };
        let detail = match status {
            ScriptStatus::Completed => "script completed within policy",
            ScriptStatus::TimedOut => "timeout budget exceeded",
            ScriptStatus::Failed => "runner completion or output budget failed",
            ScriptStatus::Denied => "request denied before runner access",
        };
        Ok(ScriptRun {
            request_id: request.request_id.clone(),
            status,
            stdout: bounded_text(&stdout, self.policy.max_output_bytes),
            stderr: bounded_text(&stderr, self.policy.max_output_bytes),
            redacted,
            audit: vec![ScriptAuditEvent {
                request_id: request.request_id,
                action: "run".into(),
                decision: if status == ScriptStatus::Completed {
                    "allow".into()
                } else {
                    "fail".into()
                },
                detail: detail.into(),
            }],
        })
    }
}

fn denied(request: &ScriptRequest, detail: &str) -> ScriptRun {
    ScriptRun {
        request_id: request.request_id.clone(),
        status: ScriptStatus::Denied,
        stdout: String::new(),
        stderr: String::new(),
        redacted: false,
        audit: vec![ScriptAuditEvent {
            request_id: request.request_id.clone(),
            action: "deny".into(),
            decision: "denied".into(),
            detail: detail.into(),
        }],
    }
}

fn redact(value: &str, tokens: &[String]) -> (String, bool) {
    let mut output = value.to_owned();
    let mut changed = false;
    for token in tokens {
        if !token.is_empty() && output.contains(token) {
            output = output.replace(token, "[REDACTED]");
            changed = true;
        }
    }
    (output, changed)
}

fn bounded_text(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.into();
    }
    let mut end = max_bytes;
    while !value.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    value[..end].into()
}

/// Automation policy errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError {
    /// Request is malformed.
    InvalidRequest(String),
    /// Policy itself is malformed.
    InvalidPolicy(String),
    /// Input cap exceeded.
    Limit(String),
    /// Injected runner failed.
    Runner(String),
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRequest(message)
            | Self::InvalidPolicy(message)
            | Self::Limit(message)
            | Self::Runner(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ScriptError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn policy() -> ScriptPolicy {
        ScriptPolicy {
            allowed_commands: BTreeSet::from(["ravel.mcp.call".into()]),
            allow_filesystem: false,
            allow_network: false,
            max_output_bytes: 32,
            timeout_ms: 100,
            redaction_tokens: vec!["SECRET_VALUE".into()],
        }
    }

    fn request() -> ScriptRequest {
        ScriptRequest {
            request_id: "script-1".into(),
            command: "ravel.mcp.call".into(),
            args: vec!["project.list_images".into()],
            needs_filesystem: false,
            needs_network: false,
        }
    }

    struct FixtureRunner {
        outcome: ScriptOutcome,
    }

    impl ScriptRunner for FixtureRunner {
        fn run(
            &mut self,
            _request: &ScriptRequest,
        ) -> Result<ScriptOutcome, ScriptError> {
            Ok(self.outcome.clone())
        }
    }

    #[test]
    fn allowlisted_request_runs_with_redacted_output() {
        let mut host = ScriptHost::new(policy());
        let run = host
            .run(
                request(),
                &mut FixtureRunner {
                    outcome: ScriptOutcome {
                        stdout: "SECRET_VALUE".into(),
                        stderr: String::new(),
                        elapsed_ms: 10,
                        completed: true,
                    },
                },
            )
            .expect("run");
        assert_eq!(run.status, ScriptStatus::Completed);
        assert_eq!(run.stdout, "[REDACTED]");
        assert!(run.redacted);
    }

    #[test]
    fn filesystem_and_network_requests_are_denied_before_runner() {
        let mut host = ScriptHost::new(policy());
        let mut request = request();
        request.needs_filesystem = true;
        let run = host
            .run(
                request,
                &mut FixtureRunner {
                    outcome: ScriptOutcome {
                        stdout: "must not execute".into(),
                        stderr: String::new(),
                        elapsed_ms: 1,
                        completed: true,
                    },
                },
            )
            .expect("denial is a report");
        assert_eq!(run.status, ScriptStatus::Denied);
        assert!(run.audit.iter().any(|event| event.action == "deny"));
    }

    #[test]
    fn output_cap_and_timeout_become_terminal_statuses() {
        let mut host = ScriptHost::new(policy());
        let output = host
            .run(
                request(),
                &mut FixtureRunner {
                    outcome: ScriptOutcome {
                        stdout: "x".repeat(40),
                        stderr: String::new(),
                        elapsed_ms: 10,
                        completed: true,
                    },
                },
            )
            .expect("output report");
        assert_eq!(output.status, ScriptStatus::Failed);

        let timeout = host
            .run(
                request(),
                &mut FixtureRunner {
                    outcome: ScriptOutcome {
                        stdout: String::new(),
                        stderr: String::new(),
                        elapsed_ms: 101,
                        completed: true,
                    },
                },
            )
            .expect("timeout report");
        assert_eq!(timeout.status, ScriptStatus::TimedOut);
    }
}
