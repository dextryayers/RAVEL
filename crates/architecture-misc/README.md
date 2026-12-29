# architecture-misc

Capstone-backed MIPS32/64 and PowerPC32/64 providers (PHASE-03,
TASK-03.05.002–004) — capability-gated with golden decode tests.

- Big-endian engines (historic default). Little-endian variants are a
  tracked gate item in `docs/architecture/architecture-support.md`.
- **MIPS delay slots**: branch/call flow is marked on the branch; the
  following instruction is its delay slot. Lifters (PHASE-04) must
  consume branch+slot as a unit (documented in the crate header).

**Depends on:** architecture-core, shared-types, capstone (full).
