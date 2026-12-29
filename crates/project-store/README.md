# project-store

SQLite persistence for RAVEL projects: ordered migrations (`migrations/0001_init.sql`,
PLAN App. F.2), WAL mode, integrity check, checkpoint-copy backup, binary-image repository,
append-only audit log, and workspace-layout storage. ADR-0004: rusqlite (bundled),
single-writer per project; raw binaries referenced by hash, never stored wholesale.

**Depends on:** shared-types, app-domain, telemetry, rusqlite.
