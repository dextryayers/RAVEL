//! Backend-independent decompiler contract and pseudocode model (PHASE-05.01).

use serde::{Deserialize, Serialize};
use shared_types::{AddrRef, Confidence, FactMeta, RavelError, Rva};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Backend capability declaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendCapabilities {
    /// Stable backend id.
    pub id: String,
    /// Installed version, when detectable.
    pub version: String,
    /// Supports function-level decompilation.
    pub function_decompile: bool,
    /// Supports structured source maps.
    pub source_map: bool,
    /// Supports variable/type records.
    pub types_and_variables: bool,
}

/// Bounded subprocess policy shared by adapters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourcePolicy {
    /// Wall-clock deadline in milliseconds.
    pub timeout_ms: u64,
    /// Maximum stdout/stderr bytes accepted.
    pub max_output_bytes: usize,
    /// Maximum source text bytes accepted after normalisation.
    pub max_pseudocode_bytes: usize,
}

impl Default for ResourcePolicy {
    fn default() -> Self {
        Self {
            timeout_ms: 120_000,
            max_output_bytes: 64 * 1024 * 1024,
            max_pseudocode_bytes: 8 * 1024 * 1024,
        }
    }
}

impl ResourcePolicy {
    /// Validate non-zero, bounded limits.
    pub fn validate(&self) -> Result<(), RavelError> {
        if self.timeout_ms == 0 || self.max_output_bytes == 0 || self.max_pseudocode_bytes == 0 {
            return Err(RavelError::Internal {
                bug: "decompiler resource policy values must be > 0".into(),
            });
        }
        Ok(())
    }
}

/// Function decompilation request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecompileRequest {
    /// Binary path supplied by the caller.
    pub binary: PathBuf,
    /// Function entry address.
    pub function: AddrRef,
    /// Resource policy.
    pub policy: ResourcePolicy,
}

/// One pseudocode lexical token.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PseudocodeToken {
    /// Token text.
    pub text: String,
    /// Token class (`keyword`, `identifier`, `literal`, `operator`, …).
    pub kind: String,
    /// Source line, one-based.
    pub line: u32,
    /// Source column, zero-based.
    pub column: u32,
}

/// Mapping from pseudocode range to binary address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceMapEntry {
    /// Line, one-based.
    pub line: u32,
    /// Optional end line.
    pub end_line: Option<u32>,
    /// Address represented by the source.
    pub address: AddrRef,
}

/// Normalised pseudocode result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pseudocode {
    /// Function address.
    pub function: AddrRef,
    /// Normalised text.
    pub text: String,
    /// Optional lexical tokens.
    pub tokens: Vec<PseudocodeToken>,
    /// Source map entries.
    pub source_map: Vec<SourceMapEntry>,
    /// Variable/type facts as backend-neutral JSON.
    pub variables: Vec<serde_json::Value>,
    /// Signature/type facts as backend-neutral JSON.
    pub types: Vec<serde_json::Value>,
    /// Backend provenance.
    pub provenance: FactMeta,
    /// Whether this result is an experimental native path.
    pub experimental: bool,
}

impl Pseudocode {
    /// Validate and normalise line endings/text bounds.
    pub fn validate(&mut self, request: &DecompileRequest) -> Result<(), RavelError> {
        request.policy.validate()?;
        if self.text.len() > request.policy.max_pseudocode_bytes {
            return Err(RavelError::Limit {
                resource: "pseudocode_bytes",
                limit: request.policy.max_pseudocode_bytes as u64,
                observed: self.text.len() as u64,
            });
        }
        self.text = self.text.replace("\r\n", "\n").replace('\r', "\n");
        if self.function != request.function {
            return Err(RavelError::Parse {
                kind: "pseudocode".into(),
                offset: None,
                msg: "backend returned a different function address".into(),
            });
        }
        Ok(())
    }
}

/// A backend implementation. Adapters own all process/network interaction.
pub trait DecompilerBackend: Send + Sync {
    /// Capability/version declaration.
    fn capabilities(&self) -> BackendCapabilities;
    /// Decompile one function under bounded resource policy.
    fn decompile(&self, request: &DecompileRequest) -> Result<Pseudocode, RavelError>;
}

/// User-configured backend executable discovery.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendConfig {
    /// Executable path, never interpolated into a shell.
    pub executable: PathBuf,
    /// Resource policy.
    pub policy: ResourcePolicy,
}

impl BackendConfig {
    /// Validate executable path shape before spawning.
    pub fn validate(&self, backend: &'static str) -> Result<(), RavelError> {
        self.policy.validate()?;
        if self.executable.as_os_str().is_empty() {
            return Err(RavelError::Unsupported {
                feature: backend.into(),
                reason: "backend executable path is empty".into(),
            });
        }
        Ok(())
    }

    /// Whether the configured executable exists and is a regular file.
    pub fn is_available(&self) -> bool {
        self.executable.is_file()
    }
}

/// Resolve a configured backend path without PATH searching or shell parsing.
pub fn discover_executable(path: impl AsRef<Path>) -> Option<PathBuf> {
    let path = path.as_ref();
    path.is_file().then(|| path.to_path_buf())
}

/// Run a backend command without shell interpolation and with bounded output.
pub fn run_bounded(
    program: &Path,
    args: &[OsString],
    policy: &ResourcePolicy,
) -> Result<Vec<u8>, RavelError> {
    policy.validate()?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| RavelError::Backend {
            name: program.display().to_string(),
            msg: e.to_string(),
        })?;
    let stdout = child.stdout.take().ok_or_else(|| RavelError::Internal {
        bug: "backend stdout pipe unavailable".into(),
    })?;
    let stderr = child.stderr.take().ok_or_else(|| RavelError::Internal {
        bug: "backend stderr pipe unavailable".into(),
    })?;
    let max_output = policy.max_output_bytes;
    let stdout_reader = thread::spawn(move || {
        use std::io::Read;
        let mut bytes = Vec::new();
        stdout.take((max_output.saturating_add(1)) as u64).read_to_end(&mut bytes).ok();
        bytes
    });
    let stderr_reader = thread::spawn(move || {
        use std::io::Read;
        let mut bytes = Vec::new();
        stderr.take((max_output.saturating_add(1)) as u64).read_to_end(&mut bytes).ok();
        bytes
    });
    let deadline = Instant::now() + Duration::from_millis(policy.timeout_ms);
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_reader.join();
            let _ = stderr_reader.join();
            return Err(RavelError::Timeout {
                after_ms: policy.timeout_ms,
            });
        }
        thread::sleep(Duration::from_millis(10));
    }
    let status = child.wait()?;
    let stdout = stdout_reader.join().map_err(|_| RavelError::Internal {
        bug: "backend stdout reader panicked".into(),
    })?;
    let stderr = stderr_reader.join().map_err(|_| RavelError::Internal {
        bug: "backend stderr reader panicked".into(),
    })?;
    if stdout.len() > max_output || stderr.len() > max_output {
        return Err(RavelError::Limit {
            resource: "backend_output_bytes",
            limit: max_output as u64,
            observed: stdout.len().max(stderr.len()) as u64,
        });
    }
    if !status.success() {
        return Err(RavelError::Backend {
            name: program.display().to_string(),
            msg: String::from_utf8_lossy(&stderr).trim().to_string(),
        });
    }
    Ok(stdout)
}

/// Resolve conflicts while preserving analyst facts over backend facts.
pub fn choose_preferred(existing: Option<&Pseudocode>, incoming: Pseudocode) -> Result<Pseudocode, RavelError> {
    let Some(existing) = existing else {
        return Ok(incoming);
    };
    if matches!(existing.provenance.provenance, shared_types::Provenance::Analyst { .. }) {
        return Err(RavelError::Conflict {
            fact: "pseudocode".into(),
            existing: existing.provenance.clone(),
            incoming: incoming.provenance,
        });
    }
    Ok(incoming)
}

/// Build backend provenance metadata.
pub fn backend_meta(name: &str, version: &str, run_id: Option<shared_types::RunId>) -> FactMeta {
    FactMeta {
        provenance: shared_types::Provenance::Backend {
            name: name.into(),
            version: version.into(),
        },
        confidence: Confidence::High,
        rationale: "normalised external decompiler output".into(),
        run_id,
        created_at_ms: shared_types::now_ms(),
    }
}

/// Parse an RVA string accepted by adapter exports.
pub fn parse_rva(value: &str) -> Result<Rva, RavelError> {
    let value = value.trim();
    let digits = value.strip_prefix("0x").unwrap_or(value);
    u64::from_str_radix(digits, 16)
        .map(Rva)
        .map_err(|e| RavelError::Parse {
            kind: "backend rva".into(),
            offset: None,
            msg: e.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_types::{AddressSpaceId, ImageId};

    fn request() -> DecompileRequest {
        DecompileRequest {
            binary: PathBuf::from("/tmp/sample"),
            function: AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(0x1000)),
            policy: ResourcePolicy::default(),
        }
    }

    #[test]
    fn pseudocode_validation_normalises_and_bounds_output() {
        let request = request();
        let mut code = Pseudocode {
            function: request.function,
            text: "int f() {\r\n return 1;\r\n}".into(),
            tokens: vec![],
            source_map: vec![],
            variables: vec![],
            types: vec![],
            provenance: backend_meta("fixture", "1", None),
            experimental: false,
        };
        code.validate(&request).expect("valid");
        assert!(!code.text.contains('\r'));
    }
}
