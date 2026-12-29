# Crate Template (PHASE-01 · TASK-01.05.002)

Copy this skeleton for every new crate. One responsibility per crate, and
only where a boundary earns its keep (PLAN §14.1 — no speculative crates).

## `crates/<name>/Cargo.toml`

```toml
[package]
name = "<name>"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
description = "RAVEL <one-line responsibility> (no <forbidden deps>)"

[lints]
workspace = true

[dependencies]
# Declare every dependency explicitly; workspace crates by path.
shared-types = { path = "../shared-types" }
serde.workspace = true
```

## `crates/<name>/src/lib.rs` header

```rust
//! RAVEL `<name>` — <responsibility> (PLAN §<section>).
//!
//! Depends on: <list>. Must never depend on: <forbidden list>.
//! Invariants: <the rules tests enforce>.
```

## `crates/<name>/README.md`

```markdown
# <name>

<2-3 sentences: responsibility, seam position, key invariants.>

**Depends on:** <list>. **Forbidden:** <list> (CI boundary check).
```

## Checklist before merging a new crate

- [ ] Added to workspace `members` in root `Cargo.toml` (and
      `default-members` only if it builds without platform WebView libs).
- [ ] `scripts/check_boundaries.py` rules updated for the new crate and
      passing locally + in CI.
- [ ] Public API documented (`missing_docs` is a workspace warn lint);
      errors are `RavelError` at seams, never `String`/`anyhow`.
- [ ] Unit tests for the crate's invariants; integration tests where a
      seam is crossed.
- [ ] Licence of every new dependency recorded in
      `docs/legal/licence-report.md`; `cargo deny check` passes.
- [ ] README + root `Cargo.toml` dependency restrictions still truthful.
