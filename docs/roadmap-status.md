# Roadmap Status

| Phase | State | Evidence |
|---|---|---|
| PHASE-00 Discovery & architecture | ✅ Complete 2026-12-29 | `docs/requirements.md` (traceability), `docs/architecture/technology-evaluation.md`, `spikes.md`, `compatibility-matrix.md`, `competitive-analysis.md`, `risk-register.md`, `docs/security/threat-model.md`, `docs/legal/licence-report.md`, `docs/adr/0001–0012`, `GLOSSARY.md` |
| PHASE-01 Foundation & infrastructure | ✅ Complete 2026-12-29 | Workspace (23 manifests, boundary-checked), crates shared-types→app-services, project-store schema v1→v2 migrations, telemetry+audit+secret seam, bounded scheduler/event bus, Tauri shell + Lit frontend (typecheck/build green), CI workflow (fmt/clippy/test ×3 OS, cargo-deny, shell compile) |
| PHASE-02 Binary ingestion | ✅ Complete 2026-12-29 | binary-formats registry, ELF (symtab/dynsym/DWARF) / PE+COFF (incl. delay-load imports) / Mach-O fat+thin / raw / ar-archive parsers over `object`, SHA-256 loader with caps, string extraction+entropy, golden fixtures (ELF/PE/Mach-O/COFF/raw) + malformed corpus + 600-case mutation fuzz-smoke (`crates/binary-loader/tests`), import flow end-to-end (shell dialog → service → store → inspector UI) |
| PHASE-03 Architecture & disassembly | ✅ Complete 2026-12-29 | architecture-core normalised model + registry, iced-x86 provider (16/32/64, Capstone-differential golden), Capstone AArch64/ARM-Thumb/RISC-V/MIPS/PPC providers, linear+recursive traversal, basic blocks, App. E.1-scored candidates persisted per run, assembly UI section (`docs/architecture/architecture-support.md` capability matrix) |
| PHASE-04 Intermediate representation & static analysis | ✅ Core delivered 2026-12-29 | `intermediate-representation` (versioned non-SSA IR, x86/ARM lifters, RV32I/RV64I lifter subset, explicit SideEffect coverage); `analysis-controlflow` (CFG/dominators/natural loops/call graph); `analysis-dataflow` (reaching-defs + SSA view); `analysis-static` (typed xrefs + unresolved indirect honesty); `analysis-types` (demangling/variables/type/signature hypotheses); `program-graph` (deterministic provenance publication/invalidation); `search-index`; `app-services` IR/CFG DTOs |
| PHASE-05 Decompiler & backend integration | ✅ Core delivered 2026-12-29 | `decompiler-core` contract/source-map/provenance/conflict model + bounded subprocess policy; `decompiler-adapter-ghidra` headless JSON normalizer + `resources/RavelExport.java`; `decompiler-adapter-rizin` argv-safe CLI adapter; `decompiler-native` experimental M1–M5 regions/expressions/variables/type+signature hypotheses with quality counts; `app-services` pseudocode/status DTOs |
| PHASE-06…09 | Core delivered 2026-12-29 | MCP contracts/server, evidence-first AI core/providers/agents, embedded MCP/AI IPC, investigator and monitor panels; see phase commits and prior evidence |
| PHASE-10 | Foundation delivered 2026-12-29 | Consent/sandbox/instrumentation contracts, DAP codec/client/probes, runtime evidence controller, debugger UI; real multi-platform backend execution remains unverified |
| PHASE-11 | Foundation delivered 2026-12-29 | Structural diff, evidence-backed indicators/signatures, Intel HEX/S-record, Wasm and managed metadata parsers, MCP tools and UI; semantic/release corpus gates remain open |
| PHASE-12 | Policy foundation delivered 2026-12-29 | `plugin-runtime`, scripting policy seam, Plugin Manager UI, SDK policy docs; Wasmtime/native/Python execution remains unclaimed |
| PHASE-13 | Measurement foundation delivered 2026-12-29 | `performance-core`, `security-audit`, Engineering Health UI, acceptance evidence, 8-target desktop matrix model + CI core checks, shell toolchain aligned to Tauri deps (Rust 1.94), manifest mutation fuzz-smoke; cross-platform execution/recovery/release gates remain open |
| PHASE-14 | Release foundation delivered 2026-12-29 | `release-engineering` fail-closed gates/waivers/update/rollback contracts, bounded support-bundle manifest, release/onboarding IPC + Lit panels, release runbook/user guide/support policy; signed packages, notarisation, updater delivery, and cross-platform install evidence remain external CI work |
| PHASE-15 | Analyst operations foundation delivered 2026-12-29 | `case-bundle` provenance/redaction/integrity contracts, case preview + atomic save/load under project `exports/cases/` IPC, Evidence Cabinet UI and command routing; arbitrary-path export picker and compatibility corpus remain open |

## PLAN-1 alignment (2026-12-29)

`PLAN-1.md` supersedes the phase numbering above (old PHASE-00…15 → PLAN-1 PHASE-00…20).
Current PLAN-1 progress: **PHASE-00 re-verification** sources refreshed in
`docs/architecture/technology-evaluation.md` + `spikes.md` (SPIKE-6/7); **PHASE-01**
native-boundary spike delivered (`crates/native-probe`, sanitizer-verified C ABI seam,
ADR-0013/0014); **PHASE-02** config ceilings reject oversized limits/scheduler caps,
pure-policy crate boundaries tightened in the checker, dev baseline measurements
refreshed; **PHASE-03** analyst-owned graph facts survive re-publication (versioned),
disassembly publishes progress events and audits failures as well as successes;
**PHASE-04** native handle façade + seam benchmark delivered (native only wins on
heavier kernels — see SPIKE-8), CI runs the native smoke on all three OS hosts;
**PHASE-05** mutation fuzz-smoke extended from ELF to PE + Mach-O fixtures;
**PHASE-06** RISC-V compressed/pseudo jump flow classes and Thumb conditional
branches (`bhi`/`ble`/…) classified precisely; **PHASE-07** MIPS ALU/load/store
lifter subset landed (control transfers stay visible SideEffects pending the
delay-slot block model); **PHASE-08** dominators restricted to reachable blocks
(entry selected by entry RVA, no spurious unreachable loops) and pointer type
hypotheses from memory-address use; **PHASE-09** native pseudocode renders branch
conditions and call targets/args semantically, constant folding masks to operand
width (M2 correctness); **PHASE-10** executable store contract tests
(`npm run test:stores` in CI: layout-corruption fallback, width clamps, bounded
session log); **PHASE-11** hex viewer now renders real bounded byte windows
(`image_bytes_window` service → IPC → virtualized 4 KiB window UI with
truncation honesty) instead of the former pending stub; **PHASE-12** CFG graph
search/highlight + zoom controls; **PHASE-13** `image.bytes_window` MCP tool
(parity with the hex viewer), spec-correct `inputSchema` wire name, and bounded
STDIO request lines (1 MiB cap with frame resync, smoke-tested binary);
**PHASE-14** `parse_finding` quarantines claims with fabricated addresses
(case/prefix-normalized), evidence framing is injection-escaped, provider
probes require the configured model to actually be installed/listed, output
budgets are validated before transport, a secret-free `disclosure_summary`
exists, and the analyst's bounded question (≤2000 bytes) is wired UI → IPC →
investigator; **PHASE-15** consent budgets now have sandbox-aligned ceilings
with traversal/allowlist rejection, `stop` cleans up partially started
backends, controller register/memory/stack reads are bounded and
address-checked, DAP responses must correlate and retained events are capped,
and merely-installed debugger tools stay `NotAssessed` (never `Supported`);
**PHASE-16** diff now bounds every function collection, rejects duplicate
entry RVAs, and matches relocated functions on relocation-invariant CFG
structure (unique candidate only, ambiguity stays Added/Removed); intelligence
input is capped, invalid entropy is disclosed instead of signalled, duplicate
indicators are merged, packer section names and anti-analysis strings are
scanned, and signature-rule categories are honored; diff/intelligence UI
actions are gated on real differing image context; **PHASE-17** manifests
require a licence, reject traversal/absolute/backslash entries and unknown
fields, and enforce fuel/memory/timeout ceilings; stopped/failed plugins
recover only via fresh approval (empty approver identity rejected); scripting
counts output before redaction, caps combined stdout+stderr exposure, enforces
policy ceilings, and terminalizes runner errors as redacted `Failed` runs;
Plugin Manager dialog is focus-managed; **PHASE-18** budgets now require
≥3 samples before pass/fail (duplicate budgets rejected), audit evidence is
bounded per report, and Critical/High gaps expose explicit release blockers;
**PHASE-19** promotion fails closed on missing/duplicate/evidence-free gates,
update selection skips invalid artifact records, and support bundles reject
duplicate paths and oversized caller limits; **PHASE-20** case bundles enforce
hard entry/claim ceilings on both export and import-verify, and identifiers
(case id, entry id) are redacted at export with fail-closed behavior.
**Full-sweep session (PHASE-00…20 audit):** native C++ probe gained RE kernels
behind the C ABI — Shannon entropy (≈3.7× Rust reference) and Boyer-Moore-
Horspool substring search (≈83× naive Rust windows) on 1 MiB dev buffers
(SPIKE-9); intelligence scan and structural diff are now wired end-to-end
(`app-services` → Tauri commands → typed DTOs → panels render real reports
with truncation/sampled-entropy disclosure) instead of unavailable stubs.
**Desktop UI/UX upgrade:** flat native token system (steel-blue accent,
4–8px radii, native font stacks, `--shadow-dialog`/`--on-accent`/`--fs-title`
tokens), 40px topbar + 32px dock tabs, and every panel converted from centered
web-style `max-width` cards to full-bleed docked layouts with token typography
— no gradients, soft web shadows, pills, or hardcoded colors remain in panels.
**PLAN-C-CPP NCC-00/01:** build ownership pinned to `cc` over real files
(ADR-0015; CMake rejected for now), mandatory profiles (C11/C++17,
warnings-as-errors, exceptions/RTTI off, hidden visibility — verified
`GLOBAL HIDDEN` symbols), opt-in `RAVEL_SANITIZE=1` ASan+UBSan build
(12/12 probe tests pass under it locally with leak check on) plus a CI
`native-sanitizer` job; ABI v1 contract documented in the header with a
`verify_abi()` gate and concurrency proof for stateless kernels;
**NCC-02/03** pure-C kernels landed (`ravel_checksums.c`: Adler-32,
FNV-1a64, histogram; `ravel_strings.c`: ASCII/UTF-16LE string scan with
caps + truncation flag) and C++ kernels expanded (BMH all-occurrences
≈106× naive Rust, Aho-Corasick ≈12.5× on 1 MiB dev buffers; 20/20 probe
tests green including under ASan+UBSan); **NCC-04/05** C++ windowed entropy
+ band classification (mirrors intelligence thresholds) and a relocation-
invariant structural fingerprint kernel for diff matching (≈3× / ≈1.5× Rust
references on dev buffers; 23/23 probe tests green incl. sanitizers);
**NCC-06/07** C++ constant folding (mirrors Rust width-mask semantics;
*loses* to Rust at per-call granularity due to wrapper transpose — adoption
gated on zero-copy columnar IR input) and graph engine (CSR + bitset
dominators ≈19× Rust on chain-2000 + BFS levels; 27/27 probe tests green
incl. sanitizers, after fixing a fixpoint oscillation bug);
**NCC-08/09** decoder roles decided with verified upstream licences
(ADR-0016: Capstone BSD-3, Frida wxWindows/LGPL-family; Rust decoders stay
primary, differential test extended to fixture `.text` at ≥90% agreement)
**NCC-10/11** Python automation shipped as a stdlib-only MCP sidecar
client (`python/ravel_client.py`, ADR-0017: subprocess over PyO3 for
isolation/reuse/packaging), with domain helpers for all 8 tools, a
matching parity table (`docs/architecture/mcp-python-parity.md`), tests
in CI, and a live smoke proven against the real `ravel-mcp` binary
(initialize + exact tool registry + spec `inputSchema` 4096 cap);
**NCC-12/13** native AI inference researched and deferred (ADR-0018:
ONNX Runtime and llama.cpp licences verified MIT upstream, but no named
task/model provenance/eval evidence yet — provider adapters stay the AI
path); seeded fuzz-smoke over all native kernels added (200 cases,
invariants verified against the input bytes), release-profile kernel
baseline recorded with honest per-kernel verdicts (pattern search and
dominators are clear native wins; simple byte loops are parity-or-slower
in release and stay in Rust), and a native bench smoke step added to CI; **NCC-14/15** packaging
governance recorded (ADR-0019: static-archive linking with per-OS runtime
notes from `ldd` evidence, native SBOM inventory with verified licences —
and the honest blocker that the repo root LICENSE is not yet declared),
AVX2 runtime-dispatch substring search landed (≈4.6× over scalar BMH,
≈92× naive Rust on this AVX2 host; identical semantics via fallback), and
WGSL/GPU deferred on verified evidence (wgpu MSRV 1.87 > workspace 1.85)
with the spike shader checked in as an unexecuted design artifact;
**PHASE-16/17 native adoption:** signature packs now scan via the native
Aho-Corasick kernel with automatic legacy fallback (identical indicators,
truncation-safe), diff exact-matching uses a native fingerprint hash index
(full-equality verification retained, collision-safe), and contract-level
example plugin manifests (`examples/plugins/{format,analysis,ui-panel}-demo`)
validate and stage through the policy host with approval intersection proven
by test — guest execution remains honestly unclaimed;
**Cross-platform note (2026-12-31):** the shell needed three fixes to compile at all against the current lockfile — dialog calls now use the 2.9 builder API (`dialog().file().blocking_pick_*` from async commands), `beforeBuildCommand` paths corrected for the CLI's parent-dir cwd, and the app icon converted to RGBA; lockfile `cargo-platform 0.3.5` requires rustc 1.97, so the shell toolchain pin was raised 1.94→1.97 in `rust-toolchain.toml`, the shell manifest, and both CI workflows (workspace MSRV 1.85 unchanged). First local Linux installers built and launch-smoke-tested from the `.deb` payload (`.deb`/`.rpm` in the gitignored `installers/`), then rebuilt with the owner's logo: `desktop/tauri-app/icons/icon.png` converted RGBA-lossless and expanded via `tauri icon` into the full desktop set (`.ico`/`.icns`/32–256 PNG), with `bundle.icon` referencing it — the `.deb` payload now installs matching hicolor sizes and was launch-smoke-tested again. **UI overhaul (2026-12-31):** the shell was redesigned end to end on a new night-ops token system (ink surfaces, violet and cyan accents from the logo, larger radii, spring and fade motion tokens): logo brand bar with centred command bar, activity rail, animated dock tabs with SVG icons, rewritten dashboard and first-run surfaces with staggered entrances, shimmer skeletons, and a spinner retry state, plus systematic motion and focus polish across every panel. Em dashes were purged from all frontend copy. Verified by screenshot from the rebuilt `.deb` payload. **UI part 2:** status chips were removed from the topbar and project panel (backend state now lives in diagnostics and the session log, surfacing in chrome only while connecting or on error), the palette moved from violet and cyan to flat graphite with a single amber accent and muted steel blue editor roles, and every gradient, glow, lift, and scale effect was stripped in favour of functional fades. Verified again by screenshot from the rebuilt part 2 installers. **Flow restructure:** the explorer now separates a Project zone (create and open) from a distinct Binaries zone (import and image list), the overview became a live project home with three import methods (native browse, path form, window drag and drop) that switch straight to Assembly after import, the AI Investigator tab gained a selected-binary target, suggested investigation questions, and a live embedded MCP tool list, a central Settings tab now owns appearance, panel layout, AI state, integrations, and diagnostics, and every panel divider is draggable (pointer drag or focused arrow keys) with sizes persisted in the workspace layout. **UI part 3 deep pass:** import became three method tiles (browse, path, drop) on the live home, dividers gained hover and active states plus double-click reset and layout presets in Settings (code, focus center, compact), the AI panel gained a target image picker, and all 21 panels received consistent scrollbar, selection, focus, and card motion polish. The command palette now lists every workspace view including Overview and Settings. Verified by screenshots of the main window and the Settings page with its live MCP tool list from the rebuilt `.deb` payload. `PLAN-2.md` now defines the advanced follow-up program (P2-00 to P2-12): entry-first analysis with labeled regions, selection contract v2, a live code sidebar, six-language whole-program conversion, streaming cancellable jobs, MCP and Python conversion parity, and native kernel adoption round two, each phase with evidence artifacts and gates. **PLAN-2 implementation started:** P2-00 log hygiene shipped (layout saves no longer flood the session log, panel dimensions round to integers), P2-04 six-language conversion landed in decompiler-native with golden tests for C, C++, Rust, Python, Go, and Ruby, P2-05 live code sidebar shipped (selection-synced conversion, target picker in AI panel, entry-first assembly windows with backend window starting at the image entry point), and P2-08 conversion reachable from MCP (`image.convert_code`, `image.convert_all`, Analysis tier) and the Python client with parity tests. Whole-program conversion orders callees-first via the native BFS kernel and deduplicates via the native FNV kernel. Remaining PLAN-2 phases (P2-01 region model, P2-02 knowledge graph, P2-06 streaming jobs, P2-09 budgets, P2-11 campaigns, P2-12 matrices) stay scheduled in PLAN-2.md and are not claimed. PLAN-2.md was then deepened with file-level implementation maps per language, an eight-sprint sequence with verification commands, baseline and differential evidence templates, per-language deep dives with a kernel adoption matrix, and per-phase acceptance checklists (sections 14-18). **P2-00/P2-01 progress:** screenshot harness landed (`scripts/screenshot_harness.py`, manifest with commit and hashes, `--check` mode; main and settings captures verified locally, project-flow captures best-effort on this window manager), region classification landed end to end (backend `RegionDto` from section kind and executable flag with entry carve-out, TS guards, region labels in Assembly and Hex), Assembly gained an explicit Recursive/Linear mode select and a Go-to-RVA control, and recursive disassembly windows now start at the image entry point on both backend and frontend. Analyst-persisted region marks and the full traversal-quality pass remain in P2-01/P2-02 scope. **P2-02/P2-03 progress:** annotation and xref persistence landed in project-store (tables existed since migration 1; CRUD plus latest-run snapshot replacement added), disassembly now generates call/jump/indirect-site xrefs during candidate persistence, app-services exposes stored functions, bounded xref lists, annotation add/list, and a call graph DTO with native BFS levels, the shell registers the five new commands, and the inspector gained function identity, clickable xref sources, persistent annotations with an add form, and live type counts. Pseudocode DTOs now carry variables, types, and diagnostics; the pseudocode view displays them; the native decompiler emits structured region markers for loops and conditional branches; Graph view gained a Call graph mode laid out by BFS level from stored candidates. Analyst region marks paired with annotations, full structured control-flow rendering beyond markers, and the remaining PLAN-2 phases stay scheduled and are not claimed. **P2-04/P2-05 deepening:** the converter gained an input cap (1 MiB), an MCV-9 delimiter-balance sanity check, and adversarial tests (oversized, unbalanced, deeply nested); single-function conversion now appends source diagnostics as footer comments; the Python cookbook example was rewritten against the real headless constraints (no project open or import promise from the sidecar client); selection navigation gained a bounded history stack with back/forward truncation semantics plus topbar buttons, Alt+arrow shortcuts, and a Ctrl+G go-to-address dialog that opens Assembly at the target; Live Code loads are debounced 120 ms behind generation guards. No installer was rebuilt in this pass per instruction, so the artifacts in `installers/` predate these last frontend changes. **P2-06/P2-07 progress:** streaming disassembly jobs landed end to end (controlled traversal with cooperative cancellation and progress in the disassembler, `disassemble_with_control` in app-core, job registry with status/cancel/result in app-services, worker-thread shell commands, and an Assembly polling UI with progress bar, cancel button, and a direct-call fallback for browser preview), and native dominators were adopted in analysis-controlflow behind the previous Rust algorithm as fallback with the baseline JSON verdicts refreshed. Note the P2-07 commit also carried the Cargo.lock change for the new crate dependency, so that one commit touches four files. Per instruction no installer was rebuilt in this pass; `installers/` artifacts predate the P2-06/P2-07 changes. **P2-08/P2-09 progress:** investigator contexts now include converted code as a bounded evidence item for the entry or deep-dive function (with an honest limitation line when conversion is unavailable), huge code displays are capped at 200,000 characters with a truncation note in Live Code (Copy still copies the full text) and the Pseudocode tab, and the first PLAN-2 baseline JSON records a measured converter smoke result (8 ms median over 3 runs for 44,712 input bytes, debug profile, explicitly not a release budget). Release-profile budgets, virtualized listing work beyond the existing windows, and the remaining P2-09/P2-10/P2-11/P2-12 items stay scheduled and are not claimed; no installer was rebuilt in this pass either, so `installers/` artifacts also predate these changes. **Loader base bugfix (root cause of the garbage-window screenshot):** the ELF loader computed preferred base from the lowest non-zero segment address, which for PIE binaries shifted the base to the text segment (0x4000 for `/bin/ls`) and saturated every lower section RVA to zero in the database, corrupting section translation and seeding traversal from RVA 0. The ELF loader now takes the lowest segment address including zero (PIE base 0, EXEC base page-aligned), the Mach-O loader no longer skips zero addresses when detecting `__TEXT`, and a regression test pins the PIE fixture (`preferred_base == 0`, `.text` RVA and entry both `0x1050`). Relatedly, schema v3 makes `xref.to_rva` nullable so unresolved indirect sites persist honestly. Existing projects keep their previously stored section RVAs; re-import the binary into a fresh project (or a new image slot) to pick up corrected RVAs. **P2-10/P2-11/P2-12 progress:** the help dialog is now generated from a single SHORTCUT_ROWS table in ravel-app.ts and the previously advertised Ctrl+J, Ctrl+B, and Ctrl+Alt+B panel toggles are implemented; a dispatch-only screenshots workflow builds the release shell under Xvfb, runs the pattern gates (no gradients, no em dash in frontend copy), captures evidence, verifies the manifest, and uploads artifacts; the converter gained a seeded adversarial fuzz-smoke (2,000 random inputs across all six languages, never panics); the decoder differential corpus now also covers the stripped ELF fixture at the same 90 percent floor; and `scripts/install_matrix.sh` verifies deb/rpm payload structure and checksums without root (PASS against current `installers/` artifacts). Clean-runner install transcripts, signed artifacts, and the remaining P2-09 budget ratification stay scheduled and are not claimed; no installer was rebuilt in this pass.
**PHASE-18/19/20 hardening:** scheduled native fuzz campaign
(`.github/workflows/native-fuzz-nightly.yml`: clang libFuzzer+ASan/UBSan
harness over the real kernel sources plus a 20 000-case env-scaled seeded
run — local evidence: 283 121 runs/45 s clean after the campaign itself
caught and fixed an under-sized dominator buffer in the harness, regression
seed kept in `crates/native-probe/fuzz/corpus/`), a native SBOM completeness
gate in CI (`scripts/check_native_sbom.py`: every first-party TU listed,
no unverified licence on shipped rows; first-party licence still undeclared
at root and warned, not hidden), and a seeded-secret support-bundle drill
proving secrets planted in content are redacted and secrets planted in path
labels now fail closed. Signed packages, installer clean-room matrices, and
first CI nightly runs remain unclaimed;
and a first-party Linux ptrace helper (`ravel_debug_linux.cpp`: attach,
16-register read, detach) behind the consent-gated Rust wrapper — proven
against a real child process standalone and in the 28-test probe suite
(incl. ASan/UBSan); non-Linux hosts return a typed unsupported error.
**Deep-improve sweep:** native sources are real files now — C++ kernels in
`native/ravel_probe.cpp` and a pure-C CRC-32 kernel in `native/ravel_crc32.c`
(no Rust-embedded strings; ≈1.5× Rust table reference on 1 MiB dev buffers,
SPIKE-9) — and the Pseudocode view is wired to the experimental native
decompiler (candidate-only, provenance + source map, honest errors).
Part 2 removed the remaining web artefacts everywhere: eyebrow labels, pill
badges (999px), dashed empty-state boxes, `filter: brightness` hovers, centered
`max-width` notice cards in Hex/Graph, and hardcoded editor font sizes (now
`--fs-editor`); a final grep over panels/shell is clean of all of them.
Everything else from the earlier plan remains foundation-grade per the table above;
PLAN-1 exit gates (differential corpora, signed installers, cross-platform execution
evidence) are not yet claimed.

## PHASE-01 exit checklist

- [x] Cargo workspace + crate READMEs/contracts, toolchain 1.85.1 pin, deny.toml + boundary CI, build profiles (TASK-01.01)
- [x] Error taxonomy, tracing/audit, TOML config (+provider seam), event-system, task-scheduler (TASK-01.02)
- [x] rusqlite ADR-004, migration framework v1 (+v2 in PHASE-02), WAL/backup/integrity, pre-migration backups (TASK-01.03)
- [x] Tauri 2 shell + Vite/Lit hello with REAL typed IPC round-trip (ping/create/open/layout/pick), capabilities+CSP (TASK-01.04)
- [x] CI pipeline, CONTRIBUTING + crate template, bench harness skeleton + recorded baseline (TASK-01.05)

## PHASE-02 exit checklist

- [x] Detection sniffing (magic+structure), safe bounded load, hash/VA-RVA model, registry dispatch (02.01)
- [x] ELF32/64 sections/segments/symbols/imports/exports/relocations/entry/PIE + DWARF (gimli, DWARF5 line_strp) + golden/malformed fixtures (02.02)
- [x] PE headers/sections/imports/exports + COFF objects/archives; PDB recorded-as-note (02.03)
- [x] Mach-O 32/64 + fat slice selection + symbols/imports (02.04)
- [x] Raw loader (analyst base/arch), archive expansion, strings+entropy, fuzz-smoke harness (02.05)
- [x] UI: import flow, metadata inspector, sections view, unsupported-file typed state (02 UI)

## PHASE-03 exit checklist

- [x] Arch registry + provider trait, normalised Instruction/Operand/Flow, ABI tables, endian/mode model (03.01)
- [x] iced-x86 16/32/64 provider, Intel/GAS presentation formatters, info mapping, golden + Capstone-differential tests (03.02)
- [x] Capstone AArch64 + ARM/Thumb providers (explicit mode), golden tests (03.03)
- [x] Linear sweep, recursive traversal, block builder, reconciliation+confidence, pointer-table heuristics, E.1 candidates (03.04)
- [x] RISC-V (RV32/64+C), MIPS (delay-slot contract), PowerPC providers + capability matrix (03.05)

## PHASE-04 exit checklist

- [x] Versioned non-SSA `VarNode`/`IrOp` model with source-address-bearing side effects and coverage.
- [x] x86/x86-64 and ARM/Thumb/AArch64 lifters; unsupported RISC-V path preserves instructions as `SideEffect`.
- [x] CFG shells, dominators, natural-loop detection, direct/indirect call graph facts.
- [x] Def-use/reaching definitions, immutable SSA view with explicit `Phi`, xref scanner, and indirect-target honesty.
- [x] Symbol demangling, stack/global/register variable hypotheses, conservative type/signature inference.
- [x] Deterministic program graph publication/invalidation, bounded string/constant search index, and IPC DTOs.

**UI part 4 total rombak (2026-12-31):** the shell now has two clearly different modes. With no project open, the app shows a full-screen launch page (onboarding) that owns only Create project and Open project as two large distinct path cards; the workspace chrome is hidden. With a project open, the live workspace shows the left explorer as project-only navigation (current project, a visually separated binaries zone for import plus images, and analysis explorers), the center Project live home with browse/path/drop import methods, and a tabbed right panel (Inspector, Live Code, AI and MCP with the investigator embedded at panel width and container-responsive stacking). Appearance no longer lives in the right panel; the central Settings view owns theme, density, text size, panel layout, AI, integrations, and diagnostics, reachable from the topbar gear and rail gear in both modes (Settings also exits launch mode). Panel resizing widened (left 200-520px, right 260-560px, console 110-520px) with wider splitter hit areas, keyboard resize, double-click reset, persisted right-tab selection, and native vertical resize handles on Live Code and explorer lists. The token system moved from graphite/amber to midnight ink with a signal-lime accent and sky secondary, larger radii, and expressive 140/220/360ms motion (entrance staggers, hover lifts, spring tab indicators, dialog entrances) under the existing reduced-motion policy. Verified by frontend typecheck, store contract tests, and production build; screenshot evidence and installer rebuild remain scheduled in P2-10/P2-12 and are not claimed, so `installers/` artifacts predate this UI pass. **UI part 5 premium pass (2026-12-31):** the AI right panel tab became a dedicated AI surface: a selected-binary overview (name, format/arch/size, current selection RVA, honest MCP availability note) with quick actions to the full AI view, MCP monitor, and Intelligence sits above the embedded investigator. The command palette gained a spring entrance, sliding selected items, right-tab commands, and a panel-size reset command. The session console auto-scrolls to the newest line, highlights rows on hover, and keeps smooth scrolling disabled under reduced motion. Launch path cards gained perspective hover and focus-within rings, and the brand mark tilts on hover. New implemented shortcuts Ctrl/Cmd+Alt+I/L/A open the Inspector, Live Code, and AI right panel tabs, listed in the generated help table and the palette. Motion follows the verified restraint rule (one or two key animated elements per view, shared tokens, reduced-motion respected) rather than animating everything. Verified by the three-pass cross-check recorded with this commit (typecheck plus store tests, production build plus pattern gates, boundary/SBOM plus reference greps); screenshot evidence and the installer rebuild remain scheduled, so `installers/` artifacts predate this pass too. **Engine round 3 (2026-12-31):** new native C++ graph kernels in `ravel_graph.cpp` (iterative Kosaraju SCC and merged natural-loop extraction over an immediate-dominator array, two-pass counting) are wrapped safely in native-probe (`probe_scc`, `probe_natural_loops` with a 4M-pair materialization bound) and adopted in analysis-controlflow: `find_loops` now prefers the native kernel with the historical Rust algorithm as fallback, and `ControlFlowGraph::scc_groups` exposes SCCs with a Rust Kosaraju fallback. A cross-check caught and fixed an unreachable-self-loop false positive in the kernel dominance walk, now pinned by tests on both sides. The previously bench-only native kernels were adopted into production paths: binary loading extracts ASCII/UTF-16LE strings through the pure-C `ravel_strings.c` scan (remaining+1 cap probing preserves the typed LIMIT error; Rust scan remains fallback) with entropy from the native kernel, and app-services section entropy for indicators now uses `probe_entropy_milli` with the exact Rust histogram as fallback. Two stale schema-version assertions in app-services tests (expecting v2 after the v3 migration) were corrected to v3. WGSL support advanced as audited source only: a new `pattern_scan.wgsl` compute spike (per-offset exact match with atomic capped recording, mirroring the production AVX2 `find_substring_all` semantics) joins `entropy_histogram.wgsl`, both exposed via `wgsl_capability()` reporting `gpu_execution: false`; no GPU execution is claimed and wgpu adoption remains gated on the workspace MSRV decision (ADR-0019). The Python MCP client gained `image_indicators()` composition (detail plus disassembly into one indicators scan) and a `high_entropy_sections()` filter mirroring the Rust 7.2 threshold without treating unmeasured sections as evidence. Verified by cargo tests for native-probe, analysis-controlflow, binary-loader, app-core, and app-services, Python unittests, boundary and native SBOM checkers (the new shader is registered in `docs/architecture/native-sbom.md`); installer artifacts predate this pass.

## PHASE-05 exit checklist

- [x] Backend trait, capability discovery shape, pseudocode/source-map model, provenance and analyst-conflict handling.
- [x] Ghidra headless JSON export script/normalizer with versioned backend provenance.
- [x] Rizin argv-safe CLI adapter and normalized output contract.
- [x] Timeout, output-size, pseudocode-size limits; missing backend returns typed `UNSUPPORTED` while the project remains usable.
- [x] Native M1–M3 path is available behind an explicit `experimental` flag and emits a quality/coverage report.

## PHASE-04/05 verification evidence

- [x] `python3 scripts/check_boundaries.py` — `34 manifests checked`.
- [x] `cargo test --workspace --exclude ravel-tauri-app --all-targets` — all non-desktop workspace tests passed.
- [x] Focused PHASE-04/05 crate tests and `app-services` tests passed.
- [!] Full workspace + desktop shell remains CI-gated: local Rust 1.85.1 cannot build current Tauri/GTK dependency versions; local `rustfmt`/`clippy` components are unavailable.

## Known caveats carried forward

1. Local machine lacks WebKitGTK 4.1 and rustfmt/clippy components →
   Tauri shell compiles in CI (not locally); formatting is hand-kept
   rustfmt-style and `cargo fmt --check` in CI is the gate. First CI run
   may flag residual formatting nits — run `cargo fmt --all` once a
   component-equipped toolchain is available.
2. `cargo-deny` is CI-run; not installed locally. MSRV pins: uuid ~1.19
   (newer needs rustc 1.89); gimli 0.31 / object 0.36 fit 1.85.
3. rmcp + Dockview code spikes remain PHASE-08/PHASE-06 entry work
   (ADR-0005/0006, recorded in spikes.md).
4. Capstone engines are built per decode (`!Send`, workspace forbids
   unsafe): correct but slower on huge binaries — bulk-decode caching
   is the PHASE-04 optimisation candidate (baselines in
   `benchmarks/results/phase-02-03-baseline-2026-12-29.json`).
5. LE MIPS/PPC and mixed ARM/Thumb region tracking: honest unsupported /
   explicit-mode states (see architecture-support.md).
6. History note: commit `b59c97d` ("hhhhhhmmmm") is a manual snapshot by
   the user mid-PHASE-03; subsequent commits restore task-scoped messages.
