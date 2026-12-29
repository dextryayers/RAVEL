# Compatibility Matrix (PHASE-00 · TASK-00.05.001) — provisional, ratify at PHASE-13/14

RAVEL is a native Tauri desktop application, not a hosted web deployment. The
frontend is embedded in the OS WebView and all project/binary work stays in the
local Rust core.

## Desktop target matrix

| OS | Architecture | Rust target | Packaging path | Runtime/WebView | Evidence state |
|---|---|---|---|---|---|
| Windows | 32-bit x86 | `i686-pc-windows-msvc` | NSIS installer + signing | WebView2 Evergreen | Modelled + CI core-check target; install evidence pending |
| Windows | x86-64 | `x86_64-pc-windows-msvc` | NSIS/MSI + signing | WebView2 Evergreen | Modelled + CI core-check target; install evidence pending |
| Windows | AArch64 | `aarch64-pc-windows-msvc` | NSIS/MSI + signing | WebView2 Evergreen | Modelled + CI core-check target; install evidence pending |
| Linux | 32-bit x86 | `i686-unknown-linux-gnu` | AppImage (portable); `.deb` where supported | WebKitGTK 4.1 | Modelled + CI core-check target; distro evidence pending |
| Linux | x86-64 | `x86_64-unknown-linux-gnu` | `.deb`, RPM/AppImage as applicable | WebKitGTK 4.1 | Modelled + CI core-check target; distro evidence pending |
| Linux | AArch64 | `aarch64-unknown-linux-gnu` | AppImage / distro package as applicable | WebKitGTK 4.1 | Modelled + CI core-check target; distro evidence pending |
| macOS | Intel x86-64 | `x86_64-apple-darwin` | DMG + signing/notarisation | WKWebView | Modelled + CI core-check target; notary evidence pending |
| macOS | Apple Silicon | `aarch64-apple-darwin` | DMG + signing/notarisation | WKWebView | Modelled + CI core-check target; notary evidence pending |

“Linux support” means the portable AppImage path plus distro packages where
their glibc/WebKitGTK floors are met; it is not a promise that every unrelated
distribution or obsolete 32-bit userland is tested. A target becomes
*supported* only after its shell compile, package install/upgrade/uninstall,
and smoke evidence are recorded by a runner.

| Dimension | Linux | Windows | macOS |
|---|---|---|---|
| WebView | WebKitGTK 4.1 | WebView2 Evergreen | WKWebView |
| Min OS (provisional) | Ubuntu 22.04 / Fedora 38-class glibc | Windows 10 21H2+ | macOS 12 Monterey+ target; verify Tauri floor at packaging |
| Rust build deps | `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev` (CI installs) | MSVC Build Tools, WebView2 SDK (bundled by Tauri) | Xcode CLT |
| Debugger backends (PHASE-10) | GDB/LLDB/Frida remain probe-gated per host | Windows adapters remain probe-gated | LLDB/Frida remain probe-gated per host |
| MCP STDIO | Contract tests pass locally; per-target execution evidence pending | Contract tests pass locally; per-target execution evidence pending | Contract tests pass locally; per-target execution evidence pending |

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

Desktop host targets are the eight triples in the matrix above. Binary
*analysis* targets remain the architecture providers in
`docs/architecture/architecture-support.md`; host OS/architecture and analysed
binary architecture are separate dimensions. Anything not listed =
"unsupported with reason" UI state, never a silent failure.
