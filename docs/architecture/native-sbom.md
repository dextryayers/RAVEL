# Native SBOM (PLAN-C-CPP NCC-14.02)

Living inventory of native components that ship (or, for dev-only
entries, are explicitly excluded from shipped artifacts). Licence
column contains only values verified from upstream sources or local
crate metadata this session; anything else is marked unverified and
blocks release promotion per ADR-0019.

## First-party TUs (`crates/native-probe/native/`)

| Component | Files | Licence | Notes |
|---|---|---|---|
| Probe kernels (C++) | `ravel_probe.cpp`, `ravel_graph.cpp`, `ravel_debug_linux.cpp` (Linux-only) | Repository licence — **not yet declared at root; release blocker to resolve** | Static archives via `cc` (ADR-0015) |
| Checksums & strings (C) | `ravel_crc32.c`, `ravel_checksums.c`, `ravel_strings.c` | Repository licence — **not yet declared at root; release blocker to resolve** | Pure C11, no runtime deps beyond libc |
| Shared header | `ravel_probe.h` | Repository licence — see above | ABI v1 surface |
| WGSL spike shaders | `shaders/entropy_histogram.wgsl`, `shaders/pattern_scan.wgsl` | Repository licence — see above | **Not compiled/executed by any target today** (ADR-0019); sources exposed via `wgsl_capability()` with `gpu_execution: false`, CPU kernels remain the production path |

## Third-party / system components

| Component | Role | Licence (verified) | Ships? |
|---|---|---|---|
| iced-x86 (Rust crate, lockfile 1.22.0) | Production x86 decoder (`architecture-x86`) | MIT (crate `Cargo.toml` in local registry) | Yes, statically linked |
| Capstone (Rust bindings, dev-dependency 0.13) | Differential test oracle only | BSD-3-Clause style (upstream `LICENSE.TXT` fetched 2026-12-31) | **No** — dev-dependency only |
| Linux system runtimes (`libc`, `libm`, `libstdc++`, `libgcc_s`) | OS-provided, per `ldd` on test binary | System (OS terms) | Provided by target OS |
| wgpu | GPU (deferred) | — | **No** — MSRV 1.87 > workspace 1.85 (ADR-0019) |
| CUDA toolkit / Vulkan / Metal / DirectCompute toolchains | GPU (spikes) | Unverified | **No** — not adopted |

## Open SBOM actions

1. Add a root `LICENSE` decision (first-party terms) — blocks any
   release claim involving first-party native code.
2. Windows runtime decision (`/MD` vs `/MT`) at the installer spike
   with clean-room evidence (ADR-0019).
3. Re-verify Capstone/iced-x86 pins at each upgrade; licence text must
   be re-fetched if majors change.
4. Any future native dependency (ONNX/llama.cpp per ADR-0018, GPU
   toolchains per ADR-0019) enters this table only after its spike
   ADR records verified licence + provenance.
