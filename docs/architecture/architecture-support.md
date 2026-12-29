# Architecture Support Matrix (PHASE-03 · TASK-03.05.004)

Capability-gated per PLAN §8: a provider ships only with golden decode
tests in its crate. Anything not listed here renders the honest
"unsupported architecture" state in the UI — never a silent fallback.

| Arch id | Provider | Decoder | Endian | Mode notes | Golden gate |
|---|---|---|---|---|---|
| `x86_64` | architecture-x86 | iced-x86 | little | 64-bit, ip=RVA targets | ✅ sample_fn (fixtures/src/asm-x86_64.s) + Capstone differential |
| `x86` | architecture-x86 | iced-x86 | little | 32-bit | ✅ ABI/decode unit tests |
| `x86_16` | architecture-x86 | iced-x86 | little | 16-bit (real mode) | ⚠️ decoder configured; no golden fixture yet (research-adjacent) |
| `aarch64` | architecture-arm | Capstone | little | — | ✅ sample_fn (fixtures/src/asm-aarch64.s) |
| `arm` | architecture-arm | Capstone | little | Thumb is explicit per-decode (RISK-07); ARM state default | ✅ Thumb movs/bx lr |
| `riscv64` | architecture-riscv | Capstone | little | RiscVC compressed enabled; branch imm PC-relative→absolutised | ✅ addi/jal |
| `riscv32` | architecture-riscv | Capstone | little | as above | ⚠️ provider configured; RV64 goldens cover the shared path |
| `mips` | architecture-misc | Capstone | **big** | Delay slots: branch+slot consumed as unit by lifters (PHASE-04 contract) | ✅ addiu/jr $ra BE |
| `mips64` | architecture-misc | Capstone | **big** | as above | ⚠️ provider configured (Mips64 mode) |
| `powerpc` | architecture-misc | Capstone | **big** | — | ⚠️ provider configured (Mode32) |
| `powerpc64` | architecture-misc | Capstone | **big** | — | ✅ nop/b BE |

## Known gates / non-claims

- **Little-endian MIPS/PPC**: not yet a provider variant. ELF/PE parsers
  suffix such archs (`mips64le`, …) with an import note, and disassembly
  refuses them as unsupported — never a silent BE mis-decode. Adding LE
  provider variants is a PHASE-03.05 follow-up.
- **SPARC / 68k / SH / Xtensa**: research track (§47) — no provider, no claim.
- **Thumb region tracking** inside ARM sections (mixed ARM/Thumb code):
  decode mode is caller-supplied per run (UI checkbox); automatic
  per-function mode tracking lands with the lifter (PHASE-04).
- Decoder-swap invariance proven for x86 (iced vs Capstone differential
  test, identical mnemonic+size sequences on the golden sample).
