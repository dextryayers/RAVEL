# binary-formats

The format-parser seam (PLAN §7/App. C): `BinaryFormat` trait (`sniff` +
`parse`), best-score `FormatRegistry`, and the normalised `ParsedBinary`
output. No parser dependencies live here — implementations sit in
`binary-elf` / `binary-pe` / `binary-mach-o` / `binary-firmware`.

**Depends on:** shared-types, app-domain, serde.
**Forbidden:** `object`, vendor types, I/O (the loader owns bytes + limits).

Invariants: unknown magic is a typed `Unsupported` (never silent success);
count caps surface as `LIMIT_EXCEEDED` via `check_count`, never truncation.
