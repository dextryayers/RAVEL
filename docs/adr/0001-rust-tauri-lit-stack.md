# ADR-0001 — Rust + Tauri 2 + Lit + TypeScript

- **Status:** Accepted (2026-12-29)
- **Context:** RAVEL needs a fast native core (parsing hostile binaries, analysis at 10⁶-instruction
  scale) and a professional desktop UI on Linux/Windows/macOS. Alternatives: Electron+React/Next,
  Go/Python core, native Qt/GTK frontends.
- **Decision:** Rust core; Tauri 2 shell; Lit Web Components + strict TypeScript on Vite.
  No React/Electron/Monaco. Other languages only as adapters (Java=Ghidra bridge, C FFI=Capstone).
- **Consequences:** (+) single core language deep in the domain crates; small binaries; typed
  IPC contracts; Web Components suit a dockable IDE shell. (−) Three WebViews to QA (WebKitGTK
  variance is RISK-03); Tauri capabilities/CSP become a maintained security surface.
- **Revisit trigger:** measured blocker only — e.g. WebView cannot hit App. J.1 budgets, or an
  accessibility requirement Lit/WebView cannot meet. Requires benchmark evidence + new ADR.
