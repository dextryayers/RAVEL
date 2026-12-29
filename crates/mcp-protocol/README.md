# mcp-protocol

Transport-free MCP contracts: `PermissionTier` T0–T5, `ToolDef` (+ name/schema validation),
and the `ToolRegistry` seam shared by the MCP server (PHASE-08), AI agents (PHASE-09), and
scripting (PHASE-12). ADR-0005: the `rmcp` SDK stays behind this seam; tiers are enforced
server-side in `app-services`.

**Depends on:** shared-types, serde(_json).
