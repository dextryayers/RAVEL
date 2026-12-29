# binary-mach-o

Mach-O 32/64 + fat universal parser over `object` (PHASE-02, TASK-02.04).

- Thin magics sniffed at 90, fat at 85. Fat slice 0 is selected with a
  `notes` record (analyst slice picker is PHASE-06 UI work); out-of-bounds
  fat entries are refused before slicing.
- Preferred base = `__TEXT` vmaddr (else lowest segment); sections,
  symbols, dyld imports, and export-trie entries normalise to RVA.

**Depends on:** binary-formats, app-domain, shared-types, object.
Fixtures: `fixtures/bin/hello-mach-o.o` (clang cross, self-built).
