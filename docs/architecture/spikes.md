# Spike Results (PHASE-00 · TASK-00.02.001–006)

Environment: Linux x86-64, rustc 1.85.1, node v20.19.2, python 3.13.5, 2026-12-29.
Spike code lived in `/tmp/opencode/spikes/object-elf` (throwaway, not merged — per PLAN
PHASE-00, spikes do not become product code).

## ✅ SPIKE-1 — `object` crate ELF parsing (TASK-00.02.003 partial)

Setup: `object = { version = "0.36", features = ["std"] }`, binary parses argv file with
`object::File::parse`, prints format/arch/sections/symbols/imports/exports.

Run on `/bin/ls`:

```text
format=Elf arch=X86_64 endian=Little is64=true entry=0x6760
sections=29
  ".note.gnu.property" addr=0x350 size=32
  ".gnu.hash" addr=0x3b0 size=176
  ".dynsym" addr=0x460 size=3312
symbols=0
imports=122
exports=15
```

Run on 100 bytes of `/dev/urandom` (hostile input): `Error("Unknown file magic")` — typed
error, no crash, no panic in library code (panic only from spike's own `.expect`).
**Verdict:** adopt `object` 0.36 as PHASE-02 primary parser. Note `/bin/ls` shows
`symbols=0` via `symbols()` (stripped dynsym path is `dynamic_symbols()`) — PHASE-02 must
use both APIs; recorded as implementation note.

## ✅ SPIKE-2 — `rusqlite` vs `sqlx` (TASK-00.02.005) → ADR-0004

The spike is the PHASE-01 `project-store` crate itself: bundled SQLite compile (cc present),
ordered migrations up/down, WAL mode, integrity check, backup API — all exercised by its
test suite in this phase. `sqlx` was not prototyped: decision rests on documented trade-off
(async pool + compile-time checked macros vs. short synchronous transactions handed to the
task scheduler). Revisit trigger recorded in ADR-0004.

## ⚠️ SPIKE-3 — `rmcp` vs current MCP spec (TASK-00.02.004) — PARTIAL, docs-level

Verified via docs.rs (`rmcp 3.17.1`, official Rust SDK): server feature with tool system,
`transport-io` (STDIO), `transport-streamable-http-server`, `#[tool]`/`#[prompt]` macros,
`select_protocol_version` negotiation helper all exist. **Not yet code-spiked:** minimal
echo-server build/run is PHASE-08 entry work (TASK-08.01.001 prerequisite spike), because
the MSRV of rmcp 3.x against our pinned 1.85.1 toolchain must be tested with real code.
PHASE-00 exit criterion "spikes reproducible" is met for the *decision* (adopt rmcp behind
`mcp-protocol` seam, ADR-0005); the code spike has an owner phase and entry criteria.

## ⚠️ SPIKE-4 — Dockview vanilla + Lit (TASK-00.02.006) — PARTIAL, docs-level

Verified via dockview.dev: zero-dependency core, framework-agnostic (vanilla TS API is
first-class), serialisable layout. **Not yet code-spiked:** hosting a Lit element (Shadow
DOM lifecycle, focus, popout windows, layout restore) is PHASE-06 entry work with explicit
pass/fail criteria (PLAN ADR-0006). If the spike fails, ADR-0006 amendment path is:
fallback = hand-rolled split/panel manager behind the same `ravel-workspace` interface.

## ✅ SPIKE-5 — Tauri 2 + Lit shell buildability (TASK-01.04, executed PHASE-01)

Local: `pkg-config webkit2gtk-4.1` **not found** → `desktop/tauri-app` cannot compile on
this machine (expected; documented). Mitigation shipped in PHASE-01: the crate is excluded
from Cargo `default-members`, its Rust code depends only on Tauri 2 + `app-services`
(no platform APIs), and CI installs `libwebkit2gtk-4.1-dev` + friends and builds it.
Frontend (Vite/Lit/TS) builds and typechecks locally without WebKitGTK — re-verified at
PHASE-01 completion: `npm run typecheck` clean (strict), `npm run build` green
(65 KB JS / 17 KB gzip shell chunk, Vite 6.4.6, Lit 3.3.3, TS 5.9.3).
Shell Rust (`src/lib.rs`/`src/main.rs`: ping/create/open/current/close/layout/pick-dir
commands delegating to `app-services`) compiles in CI's `shell` job on all three OSes;
capabilities (`core:default` + `dialog:allow-open`) and the App. J.4 CSP ship in-tree.

## ✅ SPIKE-6 — Native C ABI seam, Rust↔C++ (PLAN-1 PHASE-01 · TASK-01.02.002/003, executed)

Environment: Linux x86-64, rustc 1.85.1 (core), g++ 14.2.0, clang++ 19.1.7, cmake 3.31.6,
`cc` crate 1.16.0 (already in lockfile). Spike crate: `native-probe` (workspace member;
isolated, no production consumers). One C++ TU behind an `extern "C"` surface:
ABI-version query, overflow-checked i64 slice sum, FNV-1a32 over byte slices.
Safe Rust wrapper confines all `unsafe` to the spike crate; error codes map to a typed enum.

Results (2026-12-29):

- `cargo test -p native-probe` — 4/4 pass (ABI version, empty/typical sums, overflow
  rejection at i64 bounds, FNV-1a reference vectors incl. empty input).
- Same TU extracted to a standalone harness, built with
  `clang++ -fsanitize=address,undefined -fno-sanitize-recover=all` and executed:
  **sanitizer harness OK** (null/empty,
  overflow, checksum cases; no ASan/UBSan findings).
- Seam overhead: not benchmarked as a release claim in this spike (slice call cost is
  a single FFI hop); PHASE-04 must attach corpus numbers before adopting any kernel.

**Verdict:** the C ABI seam contract from PLAN-1 §14 works end-to-end (opaque error
codes, length-delimited buffers, no exceptions/STL across the boundary). `cxx` remains
the preferred mechanism for first-party C++ in PHASE-04 — adoption is gated on pinning
the crate with the same differential/sanitizer evidence, not assumed here.

## ✅ SPIKE-7 — PLAN-1 upstream re-verification (PHASE-00 re-entry, docs-level)

Fetched primary sources 2026-12-29 (see PLAN-1 §54): Tauri distribute overview +
Windows installer + macOS signing guides (NSIS/WiX generation, WebView2 install
modes incl. embedBootstrapper ~1.8 MB / offlineInstaller ~127 MB / fixedVersion
~180 MB, 32-bit/ARM `--target` builds, Developer ID + App Store Connect API
notarisation); MCP specification **2025-06-18** (modelcontextprotocol.io);
LLVM releases page (Apache-2.0 with LLVM exception); Capstone site (BSD, stable
5.0.9 / 6.0.0-alpha line); `cxx.rs` bridge model; CMake buildsystem manual.
One fetch failed (Microsoft Learn WebView2 distribution URL returned 404 in this
environment) — WebView2 facts above therefore rest on the Tauri installer guide,
and the Microsoft Learn page is re-verified at the PHASE-19 packaging spike.

## ✅ SPIKE-8 — Handle façade + seam benchmark (PLAN-1 PHASE-04.02/04.03, executed)

Extension of SPIKE-6: `native-probe` gained an opaque-handle context API
(create/destroy RAII in Rust, per-context call counter in C++, null-context
mapped to a typed `NullContext` error instead of a crash). Tests: 6/6 pass
(incl. counter advances only on success, overflow rejected at i64 bounds).

Seam benchmark (`cargo bench -p native-probe`, dev machine, release profile):

```text
native sum (1024 i64) x2000: 0.99 ms
rust   sum (1024 i64) x2000: 0.16 ms
native fnv1a32 (4096 B) x2000: 7.63 ms
rust   fnv1a32 (4096 B) x2000: 7.57 ms
```

**Verdict:** FFI hop overhead (~0.4 µs/call) dominates tiny kernels — native
engines must win on heavier work per byte, not on call count. Byte-kernel
parity shows the seam itself adds no measurable tax at 4 KiB payloads.
PHASE-04 adoption of any real kernel (or `cxx`) still requires the same
benchmark on its named corpus. PHASE-05 fuzz-smoke was extended in the same
batch from ELF-only to PE + Mach-O fixtures (300 seeded mutations each).

## ✅ SPIKE-9 — RE kernels behind the C ABI (entropy + BMH search, executed)

The C++ probe TU gained two reverse-engineering kernels behind the same
plain C ABI: Shannon entropy in milli-bits/byte (`ravel_probe_entropy_milli`)
for section-entropy signals, and Boyer-Moore-Horspool substring search
(`ravel_probe_find_substring`, return 1 = absent) for signature scanning.
Safe Rust wrappers map every native code to typed errors; parity tests cover
empty/single-symbol/uniform entropy, first-match, absent, empty-needle, and
needle-longer-than-haystack cases (9/9 tests pass).

Benchmark (`cargo bench -p native-probe`, dev machine, 1 MiB buffer):

```text
native entropy (1 MiB) x200: ~312 ms      rust entropy: ~1169 ms
native find (1 MiB, BMH) x200: ~62 ms     rust find (naive windows): ~5163 ms
```

**Verdict:** on RE-shaped byte kernels the native seam earns its keep —
entropy ≈3.7× and BMH search ≈83× vs the naive Rust references in this
bench. This supports ADR-0013's direction (C++ first-party kernels behind a
C ABI) for heavy byte work, while tiny scalar kernels (SPIKE-8) still belong
in Rust. Production adoption still requires per-kernel corpus benchmarks on
the three reference profiles; numbers above are dev-machine evidence only.

Release-profile correction (PLAN-C-CPP NCC-13.01): when the full bench ran
under `cargo bench` (release), several earlier debug-profile "wins"
evaporated — entropy, histogram, entropy-windows, fingerprint, crc32 and
adler32 are at parity or slower natively in release, while pattern search
(BMH single ~20×, find-all ~18×, Aho-Corasick ~3.2×) and dominators (~19.5×)
remain clear native wins. The ratifiable record is
`benchmarks/results/native-kernel-baseline-2026-12-30.json`; simple byte
loops stay in Rust unless a reference-profile corpus proves otherwise.
Native AI inference engines were researched (ADR-0018: ONNX Runtime and
llama.cpp are both MIT upstream) and adoption deferred — no named task,
model provenance, or eval evidence yet.

Native kernel expansion (PLAN-C-CPP NCC-06/07, executed): C++ constant
folding mirroring `decompiler_native::simplify_value` width masking, plus a
graph engine TU (`ravel_graph.cpp`): sorted/deduped CSR build, iterative
bitset dominators (unreachable = empty), BFS levels. Release bench:
dominators ≈19× Rust reference (chain 2000); folding *loses* at per-call
granularity (≈38.6 ms vs ≈4.9 ms per 10k ops ×200) because the wrapper
transposes tuple inputs into parallel arrays per call — adoption gate not
met for folding as-is; a zero-copy columnar input from the IR layer is the
prerequisite. A dominator fixpoint oscillation bug (self-bit excluded from
candidate comparison) was found by test timeout and fixed.

Native kernel expansion (PLAN-C-CPP NCC-04/05, executed): C++ windowed
entropy (sliding histogram, full windows only) with band classification
matching the intelligence engine thresholds (5.5 / 7.2 bits per byte), and a
structural fingerprint kernel (domain-tagged FNV-1a64 over token sequence +
canonicalized edge/string sets; entry addresses deliberately excluded so
relocation preserves the hash). Dev bench: entropy-windows ≈3× and
fingerprint ≈1.5× (including wrapper-side concat/sort) vs Rust references.
23/23 probe tests pass under ASan+UBSan locally.

Native kernel expansion (PLAN-C-CPP NCC-02/03, executed): pure-C
`ravel_checksums.c` (Adler-32, FNV-1a64, 256-bucket histogram) and
`ravel_strings.c` (ASCII/UTF-16LE printable-run scan with caller caps +
truncation flag) plus C++ `find_substring_all` (BMH with overlaps) and a
full Aho-Corasick automaton (≤256 patterns, ≤8192 pattern bytes). Dev
bench additions (1 MiB): find-all ≈106× and Aho-Corasick ≈12.5× vs naive
Rust windows references; Adler-32/histogram C kernels land at parity-to-
win vs Rust references in the same harness. All 20 probe tests pass under
ASan+UBSan locally (direct binary run with leak check).

Follow-up (same spike, files on disk): the TU now lives in real files —
`native/ravel_probe.cpp` + `native/ravel_probe.h` (C++) and
`native/ravel_crc32.c` (pure C, table-driven IEEE CRC-32, no runtime table
initialisation) — compiled by `cc` from disk, no longer embedded as Rust
strings. CRC-32 dev bench (1 MiB ×200): native C ≈796 ms vs Rust table
reference ≈1223 ms (≈1.5×). Native pseudocode rendering was also wired
end-to-end (disassemble → lift → `decompile_native`) behind the same
service/IPC pattern, labelled experimental with provenance + source map.

## Risks carried forward

- gimli latest MSRV > 1.85 (docs.rs) → **closed**: lockfile gimli 0.31.1 has metadata MSRV 1.60 ≤ 1.85.
- rmcp 3.x MSRV unknown → PHASE-08 entry spike decides toolchain bump (spec revision 2025-06-18 now pinned as target).
- WebKitGTK version variance across distros → compatibility matrix + CI.
- LLVM build cost/API churn → ADR-0014 spike gate before any adoption.
