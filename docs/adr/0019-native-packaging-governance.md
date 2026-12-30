# ADR-0019 — Native packaging, SBOM, ABI versioning, GPU deferral

- Status: Accepted (PLAN-C-CPP NCC-14.01/14.02/14.04, NCC-15.03 spike)
- Date: 2026-12-31
- Builds on: ADR-0013, ADR-0015 (build ownership), ADR-0018.

## Context

First-party native TUs now ship in `crates/native-probe/native/`
(C and C++ files compiled by `cc` into static archives). Packaging
decisions must be recorded before any release claim, and the GPU path
needs an evidence-based spike outcome rather than enthusiasm.

## Evidence gathered this session

- `ldd` on the native-probe test binary (Linux dev host) shows only
  system runtimes: `libstdc++`, `libgcc_s`, `libm`, `libc`. No
  dev-library leakage; native archives link statically into the Rust
  binary.
- `wgpu` (docs.rs, fetched 2026-12-31): latest wgpu MSRV is **1.87**,
  above the workspace MSRV 1.85 (desktop shell already pins 1.94
  separately). Adopting wgpu now would force a workspace MSRV decision
  unrelated to GPU value.
- The workspace has **no root LICENSE file** yet — first-party licence
  is therefore recorded as *undeclared* in the SBOM until added.

## Decisions

1. **Linking (NCC-14.01).** Native TUs build as static archives linked
   into the Rust binary on all OSes (`cc` default). Linux/macOS rely on
   the OS C/C++ runtime present on target systems. Windows currently
   uses the dynamic MSVC runtime (`/MD` default of the `cc` crate);
   switching to static CRT (`/MT`) is deferred to the installer spike
   (PLAN-1 PHASE-19), where clean-room install evidence decides.
2. **SBOM (NCC-14.02).** `docs/architecture/native-sbom.md` is the
   living inventory. No component enters a release artifact without an
   entry carrying a *verified* licence (fetched upstream or from the
   vendored crate metadata). Unverified entries block promotion.
3. **Signing (NCC-14.03).** No certificates exist in this environment;
   signing remains a CI/release-pipeline gate. Unsigned artifacts must
   keep failing stable promotion in `release-engineering` — that
   fail-closed behaviour is already implemented and tested there.
4. **ABI semver (NCC-14.04).** Probe ABI is v1 (frozen additive-only):
   new functions may be appended; existing signatures and error codes
   never change meaning. A breaking change bumps `*_abi_version()`,
   the wrapper rejects mismatches via `verify_abi()`, and old symbols
   remain exported for one release before removal.
5. **GPU (NCC-15.03/15.05).** WGSL via wgpu is **deferred** on the MSRV
   evidence above; CUDA/Vulkan/Metal/DirectCompute remain unadopted
   spikes (no toolchain or device probed). The spike shader
   `native/shaders/entropy_histogram.wgsl` is checked in as a design
   artifact only — it is not compiled or executed by any build target
   today, and no GPU claim may be made from it. CPU SIMD (AVX2 runtime
   dispatch in `find_substring`) is the adopted acceleration path;
   GPU revisit triggers: workspace MSRV ≥1.87 decision, or a measured
   workload where transfer+dispatch still wins after wgpu adoption.

## Consequences

- Release artifacts must carry the SBOM file; the missing root LICENSE
  is an open release blocker owned by packaging, recorded honestly in
  the SBOM instead of assumed.
- GPU capability strings in any UI must keep reporting the probe
  result (`probe_acceleration_backends`), never a generic "GPU
  accelerated" claim.
