# disassembler

Decoder-agnostic traversal engines (PHASE-03, TASK-03.04): linear sweep
(total coverage, resync placeholders), recursive traversal from seeds
(indirect sites recorded unresolved), basic-block building, linear↔
recursive reconciliation (linear-only downgraded Low), pointer-table
scan, and App. E.1-scored function candidates (symbol short-circuit →
Confirmed; ≥60 High; 40–59 Medium; overlap-rejected greedily).

**Depends on:** architecture-core, app-domain, shared-types.
**Forbidden:** vendor decoders (iced-x86/capstone are dev-dependencies
for tests only).

Caps: traversal queue ≤ 2·10⁶ instructions (App. J.2) with an explicit
`truncated` flag — never silent unbounded growth.
