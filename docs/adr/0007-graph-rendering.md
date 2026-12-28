# ADR-0007 — Sigma.js for large graphs; Canvas for small; no DOM-per-node

- **Status:** Accepted (2026-12-29)
- **Context:** CFGs/call graphs reach 10⁵+ nodes. DOM-node renderers collapse; WebGPU support
  across WebKitGTK/WebView2/WKWebView is uneven in 2026.
- **Decision:** Sigma.js + Graphology (WebGL canvas) for large graphs with zoom-based
  decimation; hand-rolled Canvas 2D for small graphs; hard DOM-node budget asserted in tests
  (PHASE-07/13). WebGPU is not adopted until a benchmark on all three WebViews demands it.
- **Consequences:** (+) GPU rendering path proven in browsers today; throttle/decimation is
  testable. (−) Sigma owns its canvases/listeners — lifecycle discipline (destroy on panel
  close) is mandatory and tested.
- **Revisit trigger:** PHASE-13 benchmarks showing Sigma/Canvas cannot hold App. J.1 frame
  budgets on reference hardware.
