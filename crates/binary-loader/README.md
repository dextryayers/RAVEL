# binary-loader

Safe ingestion front door (PHASE-02): bounded size checks (pre- and
post-read), SHA-256 identity, registry dispatch to ELF/PE/Mach-O parsers,
explicit raw-firmware parameters, `.a` archive expansion (bounded member
count, manual SysV/BSD `ar` reader), and ASCII/UTF-16 string extraction
with entropy. Nothing loaded here is ever executed.

**Depends on:** binary-formats, binary-elf, binary-pe, binary-mach-o,
binary-firmware, app-domain, shared-types, sha2.

Tests load the licence-clean fixtures in `../../fixtures/bin/`
(golden fields per format) plus a deterministic mutation fuzz-smoke.
