# ADR-0013 — Native language boundaries (Rust owns, C++/C behind seams)

- **Status:** Accepted (2026-12-29, PLAN-1 PHASE-01)
- **Context:** PLAN-1 mandates Rust + C++ + C + Tauri 2 + Lit. Without frozen
  boundaries, three languages decay into three cores: duplicate domain models,
  unsafe pointer sharing, and unreviewable FFI. The workspace currently forbids
  `unsafe` globally, and no first-party C/C++ exists yet — the first seam must
  prove the contract before any engine is adopted.
- **Decision:**
  1. Rust is the sole owner of canonical state: project lifecycle, database,
     normalised instruction/IR/graph model, MCP/AI orchestration, plugin
     authorization, release/case policy. C++/C never persist project state or
     return domain types.
  2. First-party C++ is reached through `cxx` bridges (preferred seam);
     C libraries and LLVM C surfaces use audited C ABI with `bindgen`-generated
     bindings confined to the provider crate. `cbindgen` only for owned exports.
  3. Every seam follows PLAN-1 §14: opaque handles, length-delimited buffers,
     error codes (no exceptions/panics across), explicit ownership/invariant
     comments on each `unsafe` block, cancellation/deadline parameters, and an
     exported ABI version. Incompatible seam changes bump the seam major.
  4. The workspace `unsafe_code = "forbid"` lint stays the default. A provider
     crate that truly needs FFI must request a per-crate, per-module exception
     in its adoption ADR with sanitizer evidence — never a workspace-wide relax.
  5. Spike evidence (this ADR's basis): `crates/native-probe` — one C++ TU
     behind `extern "C"` (ABI-version query, overflow-checked i64 slice sum,
     FNV-1a32), safe Rust wrapper, 4/4 tests pass, and the same TU clean under
     clang ASan+UBSan harness (null/empty/overflow/checksum cases). `cxx`
     crate adoption itself remains a PHASE-04 pin decision with the same gates.
- **Consequences:** (+) a new backend can be added/rejected without touching
  domain crates (boundary CI proves it); (−) seam code is slower to write than
  direct calls and needs sanitizer CI per provider. The spike crate is evidence,
  not a production engine, and must not accumulate features.
- **Revisit trigger:** PHASE-04 kernel adoption (benchmark vs Rust incumbent),
  any sanitizer finding on a seam, or a `cxx` pin whose generated surface cannot
  express a needed contract — amend the seam, never bypass it.
