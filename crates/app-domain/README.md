# app-domain

Pure domain models (`BinaryImage`, `AddressSpace`, `SectionRecord`, `SymbolRecord`,
`FunctionRecord`, `DataTypeRecord`, `AnnotationRecord`, `ProjectRecord`) per PLAN.md §14/App. B.

**Depends on:** `shared-types`, serde. **Forbidden:** Tauri, vendor parsers/decoders, LLM providers
(enforced in `scripts/check_boundaries.py` + CI).

**Invariants:** image hashes are 64-hex SHA-256; function `end_rva > entry_rva` when known.
Records are plain data + validation — persistence and orchestration live in `project-store`/`app-core`.
