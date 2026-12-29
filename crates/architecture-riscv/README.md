# architecture-riscv

Capstone-backed RISC-V RV32/RV64 (+ compressed) provider (PHASE-03,
TASK-03.05.001). Flow from mnemonic class (jal/call, j/jump, conditional
branches, jalr indirect, ret/ecall) with detail-immediate branch targets.

**Depends on:** architecture-core, shared-types, capstone (full).
Gate: golden RV64 decode tests in-crate; per-arch capability table in
`docs/architecture/architecture-support.md`.
