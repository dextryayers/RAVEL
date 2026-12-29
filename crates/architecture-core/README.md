# architecture-core

The decoder seam (PHASE-03, TASK-03.01): normalised `Instruction` /
`Operand` / `FlowKind`, the `ArchitectureProvider` trait, `AbiInfo`
tables, endianness/mode model, and the provider registry. Vendor decoder
types never appear here (or past this seam anywhere).

**Depends on:** shared-types, app-domain, serde.
**Forbidden:** iced-x86, capstone, object, gimli, tokio, Tauri (CI-checked).

Providers: `architecture-x86` (iced-x86), `architecture-arm` /
`architecture-riscv` / `architecture-misc` (Capstone behind the trait).
