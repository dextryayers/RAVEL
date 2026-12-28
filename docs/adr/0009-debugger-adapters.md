# ADR-0009 — Debuggers are adapters; sandbox is ours

- **Status:** Accepted (2026-12-29)
- **Context:** A RAVEL-native debugger core (ptrace/WinDbg-class) across Linux/Windows/macOS ×
  architectures is a multi-year project and not the differentiator. GDB, LLDB (`lldb-dap`),
  Frida, and DAP servers already control processes well.
- **Decision:** `debugger-core` defines session/breakpoint/register/memory/trace traits;
  backends adapt external debuggers. RAVEL owns consent, isolation (`sandbox-manager`:
  FS confinement, network off by default, resource caps, process-group kill), session UX, and
  writing runtime evidence back into the graph. Unsupported backend×OS×arch combos render as
  honest disabled states with the reason.
- **Consequences:** (+) dynamic analysis in PHASE-10 without a debugger rewrite; backends
  replaceable. (−) Capability ceiling = weakest backend per platform; protocol state machines
  per adapter need contract tests with fixture targets.
- **Revisit trigger:** a capability no adapter exposes (e.g. a needed Windows scenario) that
  justifies a native component — scoped ADR at that time.
