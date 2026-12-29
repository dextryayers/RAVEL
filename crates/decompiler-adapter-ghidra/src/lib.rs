//! Ghidra headless export adapter (PHASE-05.02).
//!
//! RAVEL consumes only the documented JSON export contract emitted by the
//! shipped script. It does not access Ghidra's internal database APIs.

use decompiler_core::{
    backend_meta, parse_rva, run_bounded, BackendCapabilities, BackendConfig, DecompileRequest,
    DecompilerBackend, Pseudocode, PseudocodeToken, ResourcePolicy, SourceMapEntry,
};
use serde::Deserialize;
use shared_types::{AddrRef, RavelError};
use std::ffi::OsString;
use std::path::PathBuf;

/// Configured Ghidra headless adapter.
#[derive(Clone, Debug)]
pub struct GhidraBackend {
    /// Executable and resource policy.
    pub config: BackendConfig,
    /// Export script path.
    pub script: PathBuf,
    /// Reported Ghidra version.
    pub version: String,
}

impl GhidraBackend {
    /// Create an adapter from user-provided paths.
    pub fn new(executable: PathBuf, script: PathBuf, version: impl Into<String>) -> Self {
        Self {
            config: BackendConfig {
                executable,
                policy: ResourcePolicy::default(),
            },
            script,
            version: version.into(),
        }
    }

    /// Normalise one JSON export fixture.
    pub fn normalize_export(
        &self,
        request: &DecompileRequest,
        json: &[u8],
    ) -> Result<Pseudocode, RavelError> {
        let export: GhidraExport = serde_json::from_slice(json).map_err(|e| RavelError::Parse {
            kind: "ghidra export".into(),
            offset: None,
            msg: e.to_string(),
        })?;
        let rva = parse_rva(&export.function)?;
        let mut result = Pseudocode {
            function: AddrRef::new(request.function.image, request.function.space, rva),
            text: export.text,
            tokens: export.tokens.unwrap_or_default(),
            source_map: export
                .source_map
                .unwrap_or_default()
                .into_iter()
                .map(|entry| {
                    Ok(SourceMapEntry {
                        line: entry.line,
                        end_line: entry.end_line,
                        address: AddrRef::new(
                            request.function.image,
                            request.function.space,
                            parse_rva(&entry.rva)?,
                        ),
                    })
                })
                .collect::<Result<Vec<_>, RavelError>>()?,
            variables: export.variables.unwrap_or_default(),
            types: export.types.unwrap_or_default(),
            provenance: backend_meta("ghidra", &self.version, None),
            experimental: false,
        };
        result.validate(request)?;
        Ok(result)
    }
}

impl DecompilerBackend for GhidraBackend {
    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            id: "ghidra".into(),
            version: self.version.clone(),
            function_decompile: true,
            source_map: true,
            types_and_variables: true,
        }
    }

    fn decompile(&self, request: &DecompileRequest) -> Result<Pseudocode, RavelError> {
        self.config.validate("ghidra")?;
        if !self.config.is_available() {
            return Err(RavelError::Unsupported {
                feature: "ghidra".into(),
                reason: "configured executable is not available".into(),
            });
        }
        if !request.binary.is_file() {
            return Err(RavelError::NotFound {
                what: "binary",
                id: request.binary.display().to_string(),
            });
        }
        let args = vec![
            OsString::from("--headless"),
            OsString::from("--scriptPath"),
            self.script.clone().into_os_string(),
            request.binary.clone().into_os_string(),
            OsString::from("--"),
            OsString::from(format!("{:#x}", request.function.rva.as_u64())),
        ];
        let bytes = run_bounded(&self.config.executable, &args, &request.policy)?;
        self.normalize_export(request, &bytes)
    }
}

#[derive(Debug, Deserialize)]
struct GhidraExport {
    function: String,
    text: String,
    #[serde(default)]
    tokens: Option<Vec<PseudocodeToken>>,
    #[serde(default)]
    source_map: Option<Vec<RawSourceMap>>,
    #[serde(default)]
    variables: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    types: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Deserialize)]
struct RawSourceMap {
    line: u32,
    #[serde(default)]
    end_line: Option<u32>,
    rva: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_types::{AddressSpaceId, ImageId, Rva};

    #[test]
    fn fixture_normalizer_produces_backend_provenance() {
        let backend = GhidraBackend::new("missing-ghidra".into(), "export.py".into(), "11.0");
        let request = DecompileRequest {
            binary: "fixture.bin".into(),
            function: AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(0x1000)),
            policy: ResourcePolicy::default(),
        };
        let output = backend
            .normalize_export(
                &request,
                br#"{"function":"0x1000","text":"int f() { return 1; }","source_map":[{"line":1,"rva":"0x1000"}]}"#,
            )
            .expect("fixture");
        assert_eq!(output.text, "int f() { return 1; }");
        assert!(matches!(
            output.provenance.provenance,
            shared_types::Provenance::Backend { .. }
        ));
    }
}
