# Compatibility Matrix (PHASE-00 · TASK-00.05.001) — provisional, ratify at PHASE-13/14

| Dimension | Linux | Windows | macOS |
|---|---|---|---|
| WebView | WebKitGTK 4.1 (Ubuntu 22.04+ class; distro variance is RISK-03) | WebView2 Evergreen (Windows 10 1809+ assumed) | WKWebView (macOS 12+ target; verify Tauri 2 floor at packaging) |
| Min OS (provisional) | Ubuntu 22.04 / Fedora 38-class glibc | Windows 10 21H2+ | macOS 12 Monterey+ |
| Rust build deps | `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev` (CI installs) | MSVC Build Tools, WebView2 SDK (bundled by Tauri) | Xcode CLT |
| Packaging (PHASE-14) | `.deb` + AppImage | NSIS/MSI + code signing | DMG + notarisation |
| Debugger backends (PHASE-10) | GDB ✅, LLDB ✅, Frida ✅ | Windows adapters ⚠️ (spike decides) | LLDB ✅, Frida ✅ |
| MCP STDIO | ✅ | ✅ | ✅ |
| MCP Streamable HTTP (opt-in loopback) | ✅ | ✅ | ✅ |

## Reference hardware profiles (benchmark baselines, TASK-00.05.001)

| Profile | CPU | RAM | Storage | Used for |
|---|---|---|---|---|
| ref-laptop | 6-core x86-64 (2022+) | 16 GiB | NVMe | Perf budgets (PLAN App. J.1) |
| min-laptop | 4-core x86-64 (2019+) | 8 GiB | SATA/NVMe | Smoke + "usable" claims |
| arm64-laptop | Apple Silicon / ARM64 Linux | 16 GiB | NVMe | AArch64 host validation (PHASE-13) |

Dev machine used for PHASE-00/01 spikes: Linux x86-64, rustc 1.85.1, Node 20.19.2 —
recorded per benchmark run in `benchmarks/` results (PLAN §38). No performance number may
be quoted without its profile + fixture version attached.

## Architecture support matrix (host × target preview — full matrix in PLAN §8/§22)

MVP targets: x86-64, AArch64. Hosts: x86-64 Linux/Windows/macOS + ARM64 macOS/Linux.
Anything not listed = "unsupported with reason" UI state, never a silent failure.
