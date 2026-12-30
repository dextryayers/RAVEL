# ADR-0016 — Disassembler ownership and instrumentation engine evaluation

- Status: Accepted (PLAN-C-CPP NCC-08/NCC-09 research outcome)
- Date: 2026-12-30
- Builds on: ADR-0013 (native boundaries), ADR-0014 (LLVM spike gate).

## Context

PLAN-C-CPP NCC-08 asks which decoder role native C/C++ should play;
NCC-09 asks the same for instrumentation engines of the Frida class.
Both need verified upstream facts before any adoption.

## Verified upstream facts (fetched this session)

- **Capstone** (`capstone-engine/capstone` `LICENSE.TXT`, fetched
  2026-12-30): BSD-style 3-clause redistribution licence (retain notice,
  no endorsement by implication). The Rust bindings crate is already a
  dev-dependency of `architecture-x86` (version per `Cargo.toml`).
- **iced-x86** remains the production decoder in `architecture-x86`
  (see crate description: 16/32/64 modes, normalised flow/operands).
- **Frida** (`frida/frida` and `frida/frida-core` `COPYING`, fetched
  2026-12-30): wxWindows Library Licence 3.1 — LGPLv2-or-later terms
  with the wx exception permitting use/copy/link/modify/distribute of
  binary object code under own terms. Full legal review of any vendored
  component remains an NCC-14 SBOM gate; this ADR records only the
  licence identity as published upstream.

## Evidence gathered in-repo

- Differential decode test (now covering the real `.text` of
  `fixtures/bin/hello-elf`, not only a 26-byte sample): iced-x86 and
  Capstone sweeps agree on (size, mnemonic) for ≥90% of the compared
  prefix with ≥50 instructions compared (`differential_vs_capstone_on_fixture_text`).

## Decision

1. **Rust decoders stay primary.** iced-x86 (production) and Capstone
   (dev-dependency differential oracle) keep their current roles. No
   C++ decoder is adopted now: there is no proven coverage or quality
   gap that justifies a second decoder implementation.
2. **C++ decoder work is limited to differential fuzzing support.** If
   a coverage gap is proven on a named corpus (architecture/format
   where iced-x86 and Capstone both fail or disagree materially), a
   native decoder candidate may be proposed with its own bench +
   licence pin (typically BSD-3 as verified above).
3. **Frida-class engines are not adopted in this phase.** The helper
   surface needed by the debugger (attach, registers, bounded memory,
   stack) is provided by first-party per-OS helpers behind the existing
   consent/sandbox seams (NCC-09). Revisit only with a named corpus +
   threat model; the licence identity above removes the licence as the
   blocker, but size, attack surface, and maintenance remain open.

## Consequences

- No new native decoder dependency; differential oracle remains a
  dev-dependency only.
- Instrumentation stays first-party and consent-gated; capability
  matrix claims remain per-cell tested (PLAN-1 PHASE-15).
- Revisit triggers: proven decoder gap on corpus, or a debug/
  instrumentation requirement that first-party helpers cannot meet.
