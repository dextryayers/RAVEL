# RAVEL User Guide

## What RAVEL is for

RAVEL is a local-first reverse-engineering workbench for security research,
interoperability, education, and defensive analysis of software you are
authorised to inspect. Imported binaries are parsed and indexed; they are not
executed merely because they were opened.

## First run

Open **First run** from the workspace tabs or command palette (`Ctrl+K`).

1. Refresh status to see whether the Rust backend answered.
2. Create a project in an analyst-chosen directory, or open an existing RAVEL
   project directory.
3. Import a binary from the project surface. The project keeps a SHA-256
   identity for each imported image.

If the backend is unavailable, project actions stay disabled. RAVEL does not
invent a connected project in a plain browser preview.

AI provider setup and a bundled sample project are optional. When their probes
are not connected, First Run reports them as `not_assessed` or `unavailable`;
core local analysis does not depend on either one.

## Workspace views

- **Assembly** — decoded instructions and function candidates.
- **Pseudocode** — decompiler output only when a backend or native path
  provides it, with provenance and experimental labelling where applicable.
- **Hex** — bounded byte inspection.
- **Graph** — control-flow/call-graph exploration within renderer budgets.
- **AI investigator** — prepares bounded evidence context; it does not invent
  findings without supporting evidence.
- **MCP monitor** — embedded MCP protocol and tool activity.
- **Debugger** — consent-gated runtime surfaces; unsupported backends remain
  explicitly unavailable.
- **Diff** — structural binary comparison.
- **Intelligence** — evidence-backed indicators and signature results.
- **Plugins** — pre-trust capability review. Discovery/execution availability
  is shown honestly; requested capabilities are never effective capabilities.
- **Engineering health** — performance/security/reliability collection states.
- **Release center** — release snapshot and gates. Missing evidence remains
  unavailable and blocks promotion actions.
- **Evidence cabinet** — see below.

## Keyboard

- `Ctrl+K` — command palette.
- `Ctrl+1` … `Ctrl+4` — assembly, pseudocode, hex, graph.
- `Ctrl+J` — toggle analysis console.
- `Ctrl+B` — toggle explorer.
- `Ctrl+Alt+B` — toggle inspector.
- `←` / `→` on workspace tabs — move between open views.
- `Esc` — close the command palette.

All interactive controls use native buttons/inputs and a visible focus ring.

## Evidence Cabinet

The Evidence Cabinet is a session notebook, not a cloud case system.

1. Open a project.
2. Add an evidence claim only with a stable id, confidence, source, and
   locator (for example `rva:0x401000`).
3. Select entries to inspect their provenance.
4. Optionally list exact redaction tokens, one per line.
5. Choose **Validate export preview** to check the bundle without saving.
6. Choose **Save case bundle** to write the verified JSON under the project's
   `exports/cases/` directory, or **Reload saved bundle** to load it again.

The Rust backend sorts entries, rejects duplicates/oversized claims, redacts
listed values, and returns a deterministic integrity digest. Preview alone is
not persisted; Save is the explicit persistence action and Load re-verifies
integrity. Do not paste secrets into claims; redaction tokens are not a
substitute for removing sensitive data.

## Release Center states

- `unavailable` — no verified evidence is attached.
- `failed` — an executed probe failed.
- `waived` — an explicit, time-bound exception is attached.
- `passed` — verified evidence satisfies the gate.

An unavailable gate is not a pass. Promotion, signed-update download, and
rollback stay disabled until verified artifacts and gate evidence exist.

## Privacy and safety expectations

- Work local-first; RAVEL does not upload projects or cases by default.
- Treat binaries, strings, symbols, and plugin/MCP/AI outputs as untrusted
  data.
- Never share support diagnostics before reviewing redaction and truncation.
- Use debugger/dynamic features only in isolated, authorised environments.
- Keep credentials out of project names, evidence claims, screenshots, and
  support bundles.
