//! Rizin structured CLI adapter (PHASE-05.03).
//!
//! The command is passed as an argument vector to `Command`; no shell is
//! involved. The adapter accepts the stable text output of `pdg` and an
//! optional JSON wrapper used by contract fixtures.

use decompiler_core::{
    backend_meta, run_bounded, BackendCapabilities, BackendConfig, DecompileRequest,
    DecompilerBackend, Pseudocode, ResourcePolicy,
};
use shared_types::RavelError;
use std::ffi::OsString;
use std::path::PathBuf;

/// Configured Rizin adapter.
#[derive(Clone, Debug)]
pub struct RizinBackend {
    /// Executable and resource policy.
    pub config: BackendConfig,
    /// Reported Rizin version.
    pub version: String,
}

impl RizinBackend {
    /// Create an adapter from an executable path.
    pub fn new(executable: PathBuf, version: impl Into<String>) -> Self {
        Self {
            config: BackendConfig {
                executable,
                policy: ResourcePolicy::default(),
            },
            version: version.into(),
        }
    }

    /// Normalise Rizin's pseudocode text, or the JSON fixture wrapper.
    pub fn normalize_output(
        &self,
        request: &DecompileRequest,
        output: &[u8],
    ) -> Result<Pseudocode, RavelError> {
        let text = String::from_utf8(output.to_vec()).map_err(|e| RavelError::Parse {
            kind: "rizin output".into(),
            offset: None,
            msg: e.to_string(),
        })?;
        let text = text.trim().to_string();
        let (text, variables, types) = if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
            (
                json.get("text")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                json.get("variables").and_then(|v| v.as_array()).cloned().unwrap_or_default(),
                json.get("types").and_then(|v| v.as_array()).cloned().unwrap_or_default(),
            )
        } else {
            (text, Vec::new(), Vec::new())
        };
        let mut result = Pseudocode {
            function: request.function,
            text,
            tokens: Vec::new(),
            source_map: Vec::new(),
            variables,
            types,
            provenance: backend_meta("rizin", &self.version, None),
            experimental: false,
        };
        result.validate(request)?;
        Ok(result)
    }
}

impl DecompilerBackend for RizinBackend {
    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            id: "rizin".into(),
            version: self.version.clone(),
            function_decompile: true,
            source_map: false,
            types_and_variables: true,
        }
    }

    fn decompile(&self, request: &DecompileRequest) -> Result<Pseudocode, RavelError> {
        self.config.validate("rizin")?;
        if !self.config.is_available() {
            return Err(RavelError::Unsupported {
                feature: "rizin".into(),
                reason: "configured executable is not available".into(),
            });
        }
        if !request.binary.is_file() {
            return Err(RavelError::NotFound {
                what: "binary",
                id: request.binary.display().to_string(),
            });
        }
        let command = format!("pdg @ {:#x}", request.function.rva.as_u64());
        let args = vec![
            OsString::from("-q"),
            OsString::from("-c"),
            OsString::from(command),
            request.binary.clone().into_os_string(),
        ];
        let bytes = run_bounded(&self.config.executable, &args, &request.policy)?;
        self.normalize_output(request, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_types::{AddrRef, AddressSpaceId, ImageId, Rva};

    #[test]
    fn plain_output_fixture_is_normalized() {
        let backend = RizinBackend::new("missing-rizin".into(), "0.7");
        let request = DecompileRequest {
            binary: "fixture.bin".into(),
            function: AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(0x4000)),
            policy: ResourcePolicy::default(),
        };
        let output = backend
            .normalize_output(&request, b"int main() {\n return 0;\n}")
            .expect("fixture");
        assert!(output.text.contains("main"));
        assert!(matches!(
            output.provenance.provenance,
            shared_types::Provenance::Backend { .. }
        ));
    }
}
