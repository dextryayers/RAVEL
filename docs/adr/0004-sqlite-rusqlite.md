# ADR-0004 — SQLite via rusqlite (bundled), single-writer project

- **Status:** Accepted (2026-12-29), spike = PHASE-01 `project-store` test suite
- **Context:** Projects need transactional, migratable, corruption-resistant persistence
  (PLAN §31/App. F). Candidates: `rusqlite` (synchronous, bundled SQLite) vs `sqlx` (async
  pool, compile-time-checked queries).
- **Decision:** `rusqlite` with `bundled` SQLite. One writer per project (app instance owns
  the DB; headless MCP opens read snapshots); WAL mode; ordered migration files with
  pre-migration backups; raw binaries referenced by hash, never copied wholesale into SQLite.
- **Consequences:** (+) tiny build surface, no macro compile-time queries to maintain against
  an evolving analysis schema, easy backup via SQLite backup API. (−) Blocking API — all store
  calls run on scheduler-owned threads, never on the Tauri async runtime.
- **Revisit trigger:** measured transaction contention (p95 store latency) breaching App. J.1
  budgets, or a multi-writer requirement (multi-user is PLAN §47 research, needs its own ADR).
