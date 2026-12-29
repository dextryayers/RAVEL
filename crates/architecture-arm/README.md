# architecture-arm

Capstone-backed AArch64 (`aarch64`) and ARM32/Thumb (`arm`) providers
(PHASE-03, TASK-03.03). Flow comes from Capstone groups; branch targets
from detail immediates at the RVA ip; Thumb is an explicit decode mode
(RISK-07). Capstone engines are `!Send`, so engines are built per decode
(no unsafe sharing; bulk caching is a PHASE-04 optimisation candidate).

**Depends on:** architecture-core, shared-types, capstone (full).
Golden bytes: `SAMPLE_AARCH64_TEXT` from `fixtures/src/asm-aarch64.s`.
