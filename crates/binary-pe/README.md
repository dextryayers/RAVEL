# binary-pe

PE32/PE32+ and COFF object parser over `object` (PHASE-02, TASK-02.03).

- MZ+`PE\0\0` sniffing (score 90); bare COFF objects sniffed by machine
  type + sane header shape (score 60).
- Sections normalised to RVA (object reports PE RVAs; defensive rebase if
  a VA ≥ image base surfaces); entry from AddressOfEntryPoint.
- Imports/exports/static symbols become `SymbolRecord`s with
  `binding=import/export/global/local`; imports currently map from the
  regular import directory (delay-load directory noted as future work in
  `notes` when a debug directory is present).
- PDB: debug directory presence is recorded as a note only — parsing is
  deferred to PHASE-11 (PLAN §7).

**Depends on:** binary-formats, app-domain, shared-types, object.
Fixtures: `fixtures/bin/hello-pe.exe`, `hello-coff.obj` (mingw, self-built).
