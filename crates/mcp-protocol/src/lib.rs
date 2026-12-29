//! RAVEL `mcp-protocol` — transport-free MCP contracts shared by the MCP
//! server (PHASE-08), the internal AI tool registry (PHASE-09), and scripting
//! (PHASE-12). The `rmcp` SDK lives behind this seam (ADR-0005); permission
//! tiers are enforced in `app-services`, never delegated to clients.

use serde::{Deserialize, Serialize};
use shared_types::RavelError;

/// Permission tier for a tool call (PLAN §24D). Ordered: higher = more gated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum PermissionTier {
    /// T0 — read-only inspection.
    ReadOnly = 0,
    /// T1 — non-destructive analysis (may schedule work).
    Analysis = 1,
    /// T2 — project modification (renames, types, annotations).
    ProjectModify = 2,
    /// T3 — interaction with an already-running debug session.
    ProcessInteract = 3,
    /// T4 — dynamic execution (sandbox consent additionally required).
    DynamicExecute = 4,
    /// T5 — export / external data transfer.
    Export = 5,
}

impl PermissionTier {
    /// All tiers, ascending.
    pub const ALL: [Self; 6] = [
        Self::ReadOnly,
        Self::Analysis,
        Self::ProjectModify,
        Self::ProcessInteract,
        Self::DynamicExecute,
        Self::Export,
    ];
    /// Numeric value (wire/audit form).
    pub fn value(self) -> u8 {
        self as u8
    }
    /// Parse a numeric tier; `None` outside 0–5.
    pub fn from_value(v: u8) -> Option<Self> {
        Self::ALL.iter().copied().find(|t| t.value() == v)
    }
    /// Short label for UI/audit.
    pub fn label(self) -> &'static str {
        match self {
            Self::ReadOnly => "read-only",
            Self::Analysis => "analysis",
            Self::ProjectModify => "project-modify",
            Self::ProcessInteract => "process-interact",
            Self::DynamicExecute => "dynamic-execute",
            Self::Export => "export",
        }
    }
    /// Whether human approval is required before execution (T2+).
    pub fn requires_approval(self) -> bool {
        self.value() >= Self::ProjectModify.value()
    }
}

/// Validate a dotted tool name (`section.action`, snake_case segments).
/// Returns the offending reason in the error message.
pub fn validate_tool_name(name: &str) -> Result<(), RavelError> {
    let bad = |why: &str| RavelError::Parse {
        kind: "tool name".into(),
        offset: None,
        msg: format!("invalid tool name {name!r}: {why}"),
    };
    if name.is_empty() || name.len() > 80 {
        return Err(bad("length must be 1..=80"));
    }
    let segments: Vec<&str> = name.split('.').collect();
    if segments.len() < 2 {
        return Err(bad("must be namespaced like `function.get_xrefs`"));
    }
    for seg in segments {
        if seg.is_empty() {
            return Err(bad("empty segment"));
        }
        if !seg
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(bad("segments may contain only [a-z0-9_]"));
        }
        if seg.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(bad("segment must not start with a digit"));
        }
    }
    Ok(())
}

/// One tool definition in the registry (schema is JSON-Schema, as object).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolDef {
    /// Dotted tool name.
    pub name: String,
    /// Human description (shown to MCP clients/models).
    pub description: String,
    /// Permission tier enforced server-side.
    pub tier: PermissionTier,
    /// JSON-Schema for arguments (must be a JSON object schema).
    pub input_schema: serde_json::Value,
    /// True when the tool mutates project state (idempotency expectations apply).
    #[serde(default)]
    pub destructive: bool,
}

impl ToolDef {
    /// Validate name + schema shape.
    pub fn validate(&self) -> Result<(), RavelError> {
        validate_tool_name(&self.name)?;
        if !self.input_schema.is_object() {
            return Err(RavelError::Parse {
                kind: "tool schema".into(),
                offset: None,
                msg: format!("tool {} input_schema must be a JSON object", self.name),
            });
        }
        Ok(())
    }
}

/// Tool-registry seam shared by MCP server, AI agents, and scripting.
pub trait ToolRegistry: Send + Sync {
    /// All registered tools.
    fn list_tools(&self) -> Vec<ToolDef>;
    /// Look up one tool by name.
    fn tool(&self, name: &str) -> Option<ToolDef> {
        self.list_tools().into_iter().find(|t| t.name == name)
    }
}

/// Simple in-memory registry (PHASE-08 builds the real one on app-services;
/// this type gives tests and the AI seam a concrete, validated container).
#[derive(Clone, Debug, Default)]
pub struct InMemoryRegistry {
    tools: Vec<ToolDef>,
}

impl InMemoryRegistry {
    /// Empty registry.
    pub fn new() -> Self {
        Self::default()
    }
    /// Register a validated tool (duplicate names rejected).
    pub fn register(&mut self, tool: ToolDef) -> Result<(), RavelError> {
        tool.validate()?;
        if self.tools.iter().any(|t| t.name == tool.name) {
            return Err(RavelError::Conflict {
                fact: format!("tool {} already registered", tool.name),
                existing: conflict_meta(),
                incoming: conflict_meta(),
            });
        }
        self.tools.push(tool);
        Ok(())
    }
    /// Number of tools.
    pub fn len(&self) -> usize {
        self.tools.len()
    }
    /// Whether no tools are registered.
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

impl ToolRegistry for InMemoryRegistry {
    fn list_tools(&self) -> Vec<ToolDef> {
        self.tools.clone()
    }
}

fn conflict_meta() -> shared_types::FactMeta {
    shared_types::FactMeta::new(
        shared_types::Provenance::Parser {
            format: "mcp-protocol".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        shared_types::Confidence::Confirmed,
        "duplicate tool registration".into(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn tier_ordering_and_approval() {
        assert_eq!(PermissionTier::ALL.len(), 6);
        assert!(!PermissionTier::ReadOnly.requires_approval());
        assert!(!PermissionTier::Analysis.requires_approval());
        assert!(PermissionTier::ProjectModify.requires_approval());
        assert!(PermissionTier::DynamicExecute.requires_approval());
        assert_eq!(PermissionTier::from_value(5), Some(PermissionTier::Export));
        assert_eq!(PermissionTier::from_value(9), None);
        assert!(PermissionTier::ReadOnly < PermissionTier::Export);
    }

    #[test]
    fn tool_name_validation() {
        assert!(validate_tool_name("function.get_xrefs").is_ok());
        assert!(validate_tool_name("re.rename_function").is_ok());
        assert!(validate_tool_name("nodot").is_err());
        assert!(validate_tool_name("Function.Get").is_err());
        assert!(validate_tool_name("a..b").is_err());
        assert!(validate_tool_name("a.1b").is_err());
        assert!(validate_tool_name("").is_err());
    }

    #[test]
    fn registry_registers_validates_and_dedupes() {
        let mut reg = InMemoryRegistry::new();
        let tool = ToolDef {
            name: "function.get".into(),
            description: "Fetch one function".into(),
            tier: PermissionTier::ReadOnly,
            input_schema: serde_json::json!({"type": "object"}),
            destructive: false,
        };
        reg.register(tool.clone()).expect("register");
        assert_eq!(reg.len(), 1);
        assert_eq!(reg.tool("function.get").expect("find").tier, PermissionTier::ReadOnly);
        assert!(reg.register(tool).is_err(), "duplicate rejected");
        let bad = ToolDef {
            name: "BadName".into(),
            description: "x".into(),
            tier: PermissionTier::ReadOnly,
            input_schema: serde_json::json!({}),
            destructive: false,
        };
        assert!(reg.register(bad).is_err());
    }
}
