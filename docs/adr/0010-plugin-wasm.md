# ADR-0010 — Plugins: WASM/WASI sandboxed by default

- **Status:** Accepted (2026-12-29)
- **Context:** Plugins (formats, analyses, UI panels) must not become arbitrary code execution
  inside a tool that opens hostile files. Options: native-only plugins, JS-only, or
  WebAssembly components under Wasmtime/WASI.
- **Decision:** Default runtime is Wasmtime/WASI with capability-based host functions only
  (PLAN App. G.5): no ambient FS/network, fuel+memory+time limits from the manifest, panic ⇒
  faulted plugin. Native plugins are trusted code requiring explicit per-capability approval.
  `plugin-api` is versioned (`ravel_api = "1.x"`) and isolated from Wasmtime churn.
- **Consequences:** (+) untrusted third-party plugins are containable and testable with an
  escape suite (PHASE-12). (−) WASI/component-model evolution must be absorbed in
  `plugin-runtime` only; some analyses may need the trusted-native path.
- **Revisit trigger:** a plugin class demonstrably impossible under WASI limits → scoped
  trusted-native capability with its own approval text.
