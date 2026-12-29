# architecture-x86

iced-x86 provider (PHASE-03, TASK-03.02): 16/32/64-bit decode into the
normalised model — structural registers/memory/immediates, `FlowKind`
from iced flow-control, RVA-normalised branch targets (decode ip = RVA).
Intel/AT&T formatters are presentation-only helpers.

Golden test: `SAMPLE_X86_64_TEXT` from `fixtures/src/asm-x86_64.s`.
Differential test: same bytes through Capstone x86 must produce identical
(mnemonic, size) sequences — the decoder-swap invariance proof (PLAN §8).

**Depends on:** architecture-core, shared-types, iced-x86.
**Forbidden:** capstone (dev-dependencies only, for the differential test).
