# app-core

Use-case core: `Config` (limits + scheduler caps, validated) and `AppCore`
(project create/open/info/audit over `project-store`, announcing on `event-system`).
No Tauri/UI/vendor/LLM types — adapters (`app-services`, MCP, AI) sit on top.

**Depends on:** shared-types, app-domain, project-store, event-system, telemetry, serde.
