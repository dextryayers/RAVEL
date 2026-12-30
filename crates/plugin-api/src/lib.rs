//! RAVEL `plugin-api` — the stable plugin surface (PLAN §30/App. G.5).
//!
//! PHASE-01 ships contracts only (manifest, capabilities, limits, validation).
//! The Wasmtime host that *enforces* them lands in PHASE-12 (`plugin-runtime`);
//! nothing here may grow host-function surface without an ADR + API bump.

use serde::{Deserialize, Serialize};
use shared_types::RavelError;

/// Current `plugin-api` major version (`ravel_api = "1.x"`).
pub const CURRENT_API_MAJOR: &str = "1";
/// Maximum fuel budget a manifest may declare.
pub const MAX_FUEL: u64 = 10_000_000_000;
/// Maximum memory budget (MiB) a manifest may declare.
pub const MAX_MEMORY_MB: u32 = 8192;
/// Maximum wall-clock budget (seconds) a manifest may declare.
pub const MAX_TIMEOUT_S: u32 = 600;
/// Maximum bytes in a manifest entry path.
pub const MAX_ENTRY_BYTES: usize = 512;

/// Plugin kind (one manifest per plugin; kinds compose via multiple plugins).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginKind {
    /// Binary-format parser.
    Format,
    /// CPU architecture provider.
    Architecture,
    /// Custom disassembler.
    Disassembler,
    /// Static/dynamic analysis module.
    Analysis,
    /// Signature database pack.
    SignatureDb,
    /// Decompiler backend.
    Decompiler,
    /// Debugger backend.
    Debugger,
    /// Instrumentation provider.
    Instrumentation,
    /// AI tool/prompt extension.
    AiTool,
    /// MCP extension.
    McpExtension,
    /// UI panel.
    UiPanel,
    /// Import/export format.
    ImportExport,
    /// Automation script pack.
    Automation,
}

/// Execution runtime declared by the manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginRuntime {
    /// Sandboxed WebAssembly component (default, untrusted).
    WasmComponent,
    /// Native code — trusted, requires explicit user approval (ADR-0010).
    NativeTrusted,
}

/// Filesystem access class requested by a plugin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FsAccess {
    /// No filesystem access (default deny).
    #[default]
    None,
    /// Read-only access inside the open project directory.
    ProjectRead,
}

/// Capabilities a plugin requests. Everything defaults to deny; the host
/// intersects these with user approval at install time (PHASE-12).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    /// Read the program knowledge graph.
    #[serde(default)]
    pub read_graph: bool,
    /// Write annotations (rename/comment-class mutations).
    #[serde(default)]
    pub write_annotations: bool,
    /// Outbound network access.
    #[serde(default)]
    pub network: bool,
    /// Filesystem access class.
    #[serde(default)]
    pub filesystem: FsAccess,
}

/// Resource limits enforced by the host (fuel/memory/time).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginLimits {
    /// Instruction fuel budget.
    pub fuel: u64,
    /// Memory cap in MiB.
    pub memory_mb: u32,
    /// Wall-clock timeout in seconds.
    pub timeout_s: u32,
}

impl Default for PluginLimits {
    fn default() -> Self {
        Self {
            fuel: 50_000_000,
            memory_mb: 256,
            timeout_s: 30,
        }
    }
}

/// `[plugin]` table of the manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginMeta {
    /// Reverse-domain id, e.g. `org.example.strings-plus`.
    pub id: String,
    /// Plugin version (opaque, non-empty; semver recommended).
    pub version: String,
    /// Plugin kind.
    pub kind: PluginKind,
    /// Declared runtime.
    pub runtime: PluginRuntime,
    /// Entry file name/path inside the plugin package.
    pub entry: String,
    /// Compatible `plugin-api` range, e.g. `1.x`.
    pub ravel_api: String,
    /// Licence identifier/name (required for audit; see docs/legal).
    pub licence: String,
    /// Optional author/publisher display string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// For `native-trusted` only: publisher asserts the user-approval flow was
    /// presented. Host still requires approval; this flag is never sufficient.
    #[serde(default)]
    pub native_trusted_acknowledged: bool,
}

/// Full plugin manifest (`plugin.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    /// Plugin metadata.
    pub plugin: PluginMeta,
    /// Requested capabilities (deny by default).
    #[serde(default)]
    pub capabilities: Capabilities,
    /// Resource limits.
    #[serde(default)]
    pub limits: PluginLimits,
}

impl PluginManifest {
    /// Parse + validate a manifest from TOML text.
    pub fn parse_toml_str(text: &str) -> Result<Self, RavelError> {
        let manifest: Self = toml::from_str(text).map_err(|e| RavelError::Parse {
            kind: "plugin manifest".into(),
            offset: None,
            msg: e.to_string(),
        })?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validate identity, API compatibility, entry shape, and limits.
    pub fn validate(&self) -> Result<(), RavelError> {
        let bad = |msg: String| RavelError::Parse {
            kind: "plugin manifest".into(),
            offset: None,
            msg,
        };
        let id = &self.plugin.id;
        if !id.contains('.') || id.split('.').any(|seg| seg.is_empty()) {
            return Err(bad(format!("plugin id {id:?} must be reverse-domain like org.example.name")));
        }
        if !id.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-' || c == '_'
        }) {
            return Err(bad(format!("plugin id {id:?} contains invalid characters")));
        }
        if self.plugin.version.trim().is_empty() {
            return Err(bad("plugin version must be non-empty".into()));
        }
        if self.plugin.licence.trim().is_empty() {
            return Err(bad("plugin licence is required for audit".into()));
        }
        let entry = &self.plugin.entry;
        if entry.trim().is_empty()
            || entry.len() > MAX_ENTRY_BYTES
            || entry.contains('\\')
            || entry.split('/').any(|segment| segment.is_empty() || segment == "..")
        {
            return Err(bad(
                "plugin entry must be a bounded relative package path".into(),
            ));
        }
        let api_ok = self.plugin.ravel_api == CURRENT_API_MAJOR
            || self.plugin.ravel_api == format!("{CURRENT_API_MAJOR}.x");
        if !api_ok {
            return Err(bad(format!(
                "ravel_api {:?} incompatible with host API major {CURRENT_API_MAJOR}",
                self.plugin.ravel_api
            )));
        }
        match self.plugin.runtime {
            PluginRuntime::WasmComponent => {
                if !self.plugin.entry.ends_with(".wasm") {
                    return Err(bad("wasm-component entry must end in .wasm".into()));
                }
            }
            PluginRuntime::NativeTrusted => {
                if !self.plugin.native_trusted_acknowledged {
                    return Err(bad(
                        "native-trusted plugin must set native_trusted_acknowledged = true (host approval still required)"
                            .into(),
                    ));
                }
            }
        }
        if self.limits.fuel == 0 || self.limits.memory_mb == 0 || self.limits.timeout_s == 0 {
            return Err(bad("plugin limits must all be > 0".into()));
        }
        if self.limits.fuel > MAX_FUEL
            || self.limits.memory_mb > MAX_MEMORY_MB
            || self.limits.timeout_s > MAX_TIMEOUT_S
        {
            return Err(bad(format!(
                "plugin limits exceed ceilings fuel<={MAX_FUEL} memory_mb<={MAX_MEMORY_MB} timeout_s<={MAX_TIMEOUT_S}"
            )));
        }
        Ok(())
    }

    /// Whether this plugin needs trusted-native handling.
    pub fn is_native_trusted(&self) -> bool {
        self.plugin.runtime == PluginRuntime::NativeTrusted
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
[plugin]
id = "org.example.strings-plus"
version = "1.2.0"
kind = "analysis"
runtime = "wasm-component"
entry = "plugin.wasm"
ravel_api = "1.x"
licence = "MIT"
[capabilities]
read_graph = true
write_annotations = false
network = false
filesystem = "none"
[limits]
fuel = 50000000
memory_mb = 256
timeout_s = 30
"#;

    #[test]
    fn parses_plan_example() {
        let m = PluginManifest::parse_toml_str(EXAMPLE).expect("parse example");
        assert_eq!(m.plugin.id, "org.example.strings-plus");
        assert_eq!(m.plugin.kind, PluginKind::Analysis);
        assert!(m.capabilities.read_graph);
        assert!(!m.capabilities.write_annotations);
        assert_eq!(m.capabilities.filesystem, FsAccess::None);
        assert_eq!(m.limits.memory_mb, 256);
        assert!(!m.is_native_trusted());
    }

    #[test]
    fn defaults_are_deny_and_limited() {
        let minimal = r#"
[plugin]
id = "dev.ravel.demo"
version = "0.1.0"
kind = "format"
runtime = "wasm-component"
entry = "demo.wasm"
ravel_api = "1"
licence = "MIT"
"#;
        let m = PluginManifest::parse_toml_str(minimal).expect("minimal");
        assert!(!m.capabilities.read_graph);
        assert!(!m.capabilities.network);
        assert_eq!(m.limits, PluginLimits::default());
    }

    #[test]
    fn manifest_mutations_never_panic() {
        // Deterministic 600-case mutation smoke (PHASE-12/13 fuzz gate):
        // every mutated/truncated manifest must return Ok or a typed Err.
        let base = EXAMPLE.as_bytes();
        let mut state: u32 = 0x1234_5678;
        let mut next = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state
        };
        for _case in 0..600 {
            let mut mutated = base.to_vec();
            let keep = (next() as usize) % (mutated.len() + 1);
            mutated.truncate(keep);
            for _ in 0..(next() % 8 + 1) {
                if mutated.is_empty() {
                    break;
                }
                let idx = (next() as usize) % mutated.len();
                mutated[idx] ^= (next() as u8).max(1);
            }
            let text = String::from_utf8_lossy(&mutated);
            let _ = PluginManifest::parse_toml_str(&text);
        }
    }

    #[test]
    fn rejects_empty_licence_and_entry_traversal() {
        let no_licence = EXAMPLE.replace("licence = \"MIT\"", "licence = \"\"");
        assert!(PluginManifest::parse_toml_str(&no_licence).is_err());

        let traversal = EXAMPLE.replace("plugin.wasm", "../evil.wasm");
        assert!(PluginManifest::parse_toml_str(&traversal).is_err());

        let absolute = EXAMPLE.replace("plugin.wasm", "/abs/evil.wasm");
        assert!(PluginManifest::parse_toml_str(&absolute).is_err());

        let backslash = EXAMPLE.replace("plugin.wasm", "..\\\\evil.wasm");
        assert!(PluginManifest::parse_toml_str(&backslash).is_err());
    }

    #[test]
    fn rejects_oversized_limits_and_unknown_fields() {
        let huge_fuel = EXAMPLE.replace("fuel = 50000000", &format!("fuel = {}", MAX_FUEL + 1));
        assert!(PluginManifest::parse_toml_str(&huge_fuel).is_err());

        let huge_memory = EXAMPLE.replace("memory_mb = 256", &format!("memory_mb = {}", MAX_MEMORY_MB + 1));
        assert!(PluginManifest::parse_toml_str(&huge_memory).is_err());

        let huge_timeout = EXAMPLE.replace("timeout_s = 30", &format!("timeout_s = {}", MAX_TIMEOUT_S + 1));
        assert!(PluginManifest::parse_toml_str(&huge_timeout).is_err());

        let unknown = format!("{EXAMPLE}\nbogus_field = true\n");
        assert!(PluginManifest::parse_toml_str(&unknown).is_err());
    }

    #[test]
    fn rejects_bad_api_and_native_without_ack() {
        let bad_api = EXAMPLE.replace("1.x", "2.x");
        assert!(PluginManifest::parse_toml_str(&bad_api).is_err());
        let native = EXAMPLE
            .replace("wasm-component", "native-trusted")
            .replace("plugin.wasm", "plugin.so");
        let err = PluginManifest::parse_toml_str(&native).expect_err("native must ack");
        assert!(err.to_string().contains("native_trusted_acknowledged"), "{err}");
    }
}
