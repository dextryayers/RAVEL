# ADR-0012 — Typed, paginated, validated IPC/MCP contracts

- **Status:** Accepted (2026-12-29)
- **Context:** Whole-analysis JSON dumps over Tauri IPC blow memory and freeze the UI;
  unvalidated payloads from plugins/MCP/output are an injection surface (PLAN §35).
- **Decision:** Every command/tool is versioned (`apiVersion`), returns structured DTOs from
  `shared-types`, paginates lists (`cursor`, `truncated`, `run_id` — PLAN App. G.1), and is
  runtime-validated on the frontend (`unknown` → narrowing guards, no `any`). Errors use the
  App. B.4 wire codes with `retryable` + `hint`. Long work is task-based (progress events +
  cancel), never blocking invokes.
- **Consequences:** (+) UI thread stays responsive at 10⁵-function scale; contract snapshot
  tests catch drift between Rust DTOs, TS guards, and MCP schemas. (−) Pagination/cursor
  plumbing is permanent API discipline every feature must respect.
- **Revisit trigger:** measured need for binary IPC (e.g. trace streaming) → add a *typed
  binary frame* alongside JSON, still size-capped and validated.
