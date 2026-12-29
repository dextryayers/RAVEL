# binary-elf

ELF32/ELF64 parser over the `object` crate (PHASE-02, TASK-02.02).

- Normalisation: preferred base = lowest segment VA page-aligned (0 for
  PIE); sections/symbols/entry become RVAs (App. B.2).
- Symbols from `.symtab` **and** `.dynsym` (stripped binaries expose only
  the latter); undefined dynamic symbols become imports, defined dynamic
  globals become exports. Section/file symbols are dropped as noise.
- DWARF: subprogram names/`DW_AT_low_pc` via `gimli` become
  `Parser{dwarf}` symbols (High confidence); unreadable DWARF degrades to
  a note, never a parse failure.
- Relocations are counted (records land with the graph phase).

**Depends on:** binary-formats, app-domain, shared-types, object, gimli.
Fixtures: `fixtures/bin/hello-elf{,-stripped,.o}` (licence-clean, self-built).
