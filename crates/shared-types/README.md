# shared-types

**Responsibility:** IDs (`ProjectId`…`TaskId`), canonical address model (`AddrRef`/`Rva`/`ByteRef`),
`FactMeta`/`Provenance`/`Confidence`, the `RavelError` taxonomy + wire codes, `Limits`, and
pagination `PageCursor`/`Page` — per PLAN.md Appendix B/G. No I/O, no business logic.

**Depends on:** serde, serde_json, thiserror, uuid. Nothing else, ever (CI boundary check).

**Invariants:** addresses are never bare `u64` across seams; cursors are validated on decode;
error→wire mapping is total (every `RavelError` has a code, retryable flag, and hint).
