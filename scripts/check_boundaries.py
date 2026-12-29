#!/usr/bin/env python3
"""Enforce RAVEL crate-boundary rules (PLAN §14.3, TASK-01.01.003).

Fails (exit 1) when a crate depends on a forbidden crate. Rules encode the
architecture: domain crates never see Tauri/vendors/LLM; only the desktop
shell may depend on Tauri; infrastructure choices stay behind their seams.

Usage: python3 scripts/check_boundaries.py [--root DIR]
"""
import argparse
import pathlib
import sys
import tomllib

# crate -> forbidden dependency names (workspace crate names + external markers)
FORBIDDEN: dict[str, set[str]] = {
    "shared-types": {"tauri", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp"},
    "app-domain": {"tauri", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp", "app-services", "app-core"},
    "telemetry": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp"},
    "event-system": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp"},
    "task-scheduler": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp"},
    "project-store": {"tauri", "sqlx", "wasmtime", "rmcp", "app-services", "app-core"},
    "mcp-protocol": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp"},
    "plugin-api": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp"},
    "app-core": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp", "app-services"},
    "app-services": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp"},
    # PHASE-01 spike (ADR-0013): native seam evidence only — must never grow
    # upward dependencies into services, storage, MCP, or the shell.
    "native-probe": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp", "app-services", "app-core", "mcp-server", "project-store"},
    # PLAN-1 pure policy engines: deterministic, IO-free cores. They may gain
    # serde-class deps only; execution/storage/transport stays in adapters.
    "performance-core": {"tauri", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp", "app-services", "app-core"},
    "security-audit": {"tauri", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp", "app-services", "app-core"},
    "release-engineering": {"tauri", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp", "app-services", "app-core"},
    "case-bundle": {"tauri", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp", "app-services", "app-core"},
    "scripting": {"tauri", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp", "app-services", "app-core"},
    # Plugin host policy may own wasmtime in PHASE-17, but never storage/shell/MCP.
    "plugin-runtime": {"tauri", "rusqlite", "sqlx", "tokio", "rmcp", "app-services", "app-core", "mcp-server"},
    # Format seam: trait crate has no parser deps; impls own object/gimli only.
    "binary-formats": {"tauri", "object", "gimli", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp", "capstone", "iced-x86"},
    "binary-elf": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio"},
    "binary-pe": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio", "gimli"},
    "binary-mach-o": {"tauri", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio", "gimli"},
    "binary-firmware": {"tauri", "object", "gimli", "rusqlite", "sqlx", "tokio", "wasmtime", "rmcp", "capstone", "iced-x86"},
    "binary-loader": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "tokio"},
    # Architecture seam (PHASE-03): core is vendor-free; providers own their decoder.
    "architecture-core": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86"},
    "architecture-x86": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone"},
    "architecture-arm": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "iced-x86"},
    "architecture-riscv": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "iced-x86"},
    "architecture-misc": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "iced-x86"},
    "disassembler": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86"},
    # IR + analysis (PHASE-04): vendor-free; petgraph only in controlflow.
    "intermediate-representation": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio"},
    "analysis-controlflow": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio"},
    "analysis-dataflow": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio", "petgraph"},
    "analysis-static": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio", "petgraph"},
    "analysis-types": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio", "petgraph"},
    "program-graph": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio"},
    "search-index": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio", "petgraph"},
    # Decompiler seam (PHASE-05): core/native vendor-free; adapters own subprocesses.
    "decompiler-core": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio"},
    "decompiler-native": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio", "petgraph"},
    "decompiler-adapter-ghidra": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio"},
    "decompiler-adapter-rizin": {"tauri", "object", "gimli", "rusqlite", "sqlx", "wasmtime", "rmcp", "capstone", "iced-x86", "tokio"},
}
# Crates allowed to depend on Tauri (the shell only).
TAURI_ALLOWED = {"ravel-tauri-app"}
# Any tauri* dependency outside TAURI_ALLOWED is a violation.
TAURI_PREFIXES = ("tauri", "tauri-build", "tauri-plugin-")


# Dev-only differential-test exceptions: never shipped in the binary,
# so the seam rule (one decoder per arch in production deps) still holds.
DEV_DEPENDENCY_EXCEPTIONS: set[tuple[str, str]] = {
    ("architecture-x86", "capstone"),  # differential vs Capstone in tests
}


def deps_of(manifest: pathlib.Path) -> set[str]:
    data = tomllib.loads(manifest.read_text(encoding="utf-8"))
    crate = data.get("package", {}).get("name", manifest.parent.name)
    names: set[str] = set()
    for section in ("dependencies", "build-dependencies"):
        table = data.get(section, {})
        if isinstance(table, dict):
            names.update(table.keys())
    for dep in data.get("dev-dependencies", {}).keys():
        if (crate, dep) not in DEV_DEPENDENCY_EXCEPTIONS:
            names.add(dep)
    return names


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=str(pathlib.Path(__file__).resolve().parent.parent))
    args = ap.parse_args()
    root = pathlib.Path(args.root)

    violations: list[str] = []
    checked = 0
    for manifest in sorted(root.glob("crates/*/Cargo.toml")) + sorted(root.glob("desktop/*/Cargo.toml")):
        data = tomllib.loads(manifest.read_text(encoding="utf-8"))
        crate = data.get("package", {}).get("name", manifest.parent.name)
        deps = deps_of(manifest)
        checked += 1
        forbidden = FORBIDDEN.get(crate, set())
        for dep in sorted(deps):
            if dep in forbidden:
                violations.append(f"{crate}: forbidden dependency {dep!r}")
            if dep.startswith(TAURI_PREFIXES) and crate not in TAURI_ALLOWED:
                violations.append(f"{crate}: Tauri dependency {dep!r} allowed only in {sorted(TAURI_ALLOWED)}")

    if violations:
        print("CRATE BOUNDARY VIOLATIONS:", file=sys.stderr)
        for v in violations:
            print(f"  - {v}", file=sys.stderr)
        return 1
    print(f"crate boundaries OK ({checked} manifests checked)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
