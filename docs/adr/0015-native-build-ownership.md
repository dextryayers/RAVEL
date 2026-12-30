# ADR-0015 — Native build ownership: `cc` from real source files

- Status: Accepted (PLAN-C-CPP NCC-00.01 spike outcome)
- Date: 2026-12-30
- Supersedes: nothing. Amends the build-mechanics part of ADR-0013;
  ADR-0013's language-boundary rules remain in force.

## Context

After SPIKE-6…9 the native probe consisted of one C++ translation unit
plus one pure-C TU, historically embedded as Rust raw strings in
`build.rs`. PLAN-C-CPP NCC-00 requires a deliberate, reproducible build
owner for real `.c`/`.cpp` files across Linux/Windows/macOS CI hosts.

## Evidence (dev machine, Linux)

Both TUs compile standalone outside cargo with warnings-as-errors:

```text
cc    -std=c11   -Wall -Wextra -Werror  native/ravel_crc32.c   # ok
clang -std=c11   -Wall -Wextra -Werror  native/ravel_crc32.c   # ok
c++   -std=c++17 -Wall -Wextra -Werror -fno-exceptions -fno-rtti
      native/ravel_probe.cpp                                    # ok
```

With the mandatory profile applied through `cc`, the produced archive
carries the exported kernels as `GLOBAL HIDDEN` symbols
(`readelf -sW`), i.e. linkable by the Rust binary but not exported
dynamically beyond the header-declared surface.

## Decision

1. **Build owner is the `cc` crate**, invoked per TU from each native
   crate's `build.rs`, compiling real files under `native/`.
2. **CMake is rejected for now.** Revisit triggers: shader/GPU builds
   (NCC-15), cross-compilation matrices that `cc` cannot express, or
   TU counts where per-file `cc` invocations become unwieldy.
3. **Mandatory profiles** (NCC-00.02):
   - C: C11, warnings as errors.
   - C++: C++17, warnings as errors, exceptions and RTTI disabled,
     default visibility hidden.
   - MSVC equivalents (`/WX /W4 /EHs-c- /GR-`) on Windows targets.
4. **Change detection** is explicit: `cargo:rerun-if-changed` for every
   native source and header.
5. Sanitizer CI (NCC-00.04) is tracked separately in the workflow;
   local standalone sanitizer compiles are evidence for the spike, not
   a substitute for CI gates.

## Consequences

- No CMake/toolchain dependency added to CI or developer machines.
- Native sources remain auditable/fuzzable standalone files.
- If a future crate needs CMake-only features (e.g. nvcc GPU builds),
  it must file its own ADR citing this revisit trigger.
