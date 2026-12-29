# app-services

Service facade shared by every adapter (Tauri shell now; MCP/AI/scripting later):
DTOs (`PingResponse`, `ProjectDto`, requests), `RavelError → ApiError` wire mapping,
request validation, and audit logging for mutating actions. Contains **no Tauri types**.

**Depends on:** shared-types, app-domain, app-core, event-system, telemetry, serde(_json).
