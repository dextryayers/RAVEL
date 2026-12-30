#!/usr/bin/env python3
"""Enforce native SBOM completeness (PLAN-C-CPP NCC-14.02, ADR-0019).

Fails (exit 1) when:
  * a first-party native source file under crates/native-probe/native/
    is not named in docs/architecture/native-sbom.md, or
  * a shipped third-party SBOM row has an empty or unverified licence, or
  * the SBOM itself is missing.

Warns (exit 0) when first-party licence is still undeclared at the repo
root — that remains a recorded release blocker (ADR-0019) rather than a
CI gate until the owner declares terms.

Usage: python3 scripts/check_native_sbom.py [--root DIR]
"""
import argparse
import pathlib
import sys

NATIVE_DIR = pathlib.Path("crates/native-probe/native")
SBOM_PATH = pathlib.Path("docs/architecture/native-sbom.md")
SOURCE_SUFFIXES = {".c", ".cpp", ".h", ".wgsl"}


def table_cells(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", default=str(pathlib.Path(__file__).resolve().parent.parent))
    args = parser.parse_args()
    root = pathlib.Path(args.root)

    errors: list[str] = []
    warnings: list[str] = []

    sbom_file = root / SBOM_PATH
    if not sbom_file.is_file():
        print(f"NATIVE SBOM VIOLATIONS:\n  - missing {SBOM_PATH}", file=sys.stderr)
        return 1
    sbom = sbom_file.read_text(encoding="utf-8")

    native_root = root / NATIVE_DIR
    sources = sorted(
        path for path in native_root.rglob("*") if path.is_file() and path.suffix in SOURCE_SUFFIXES
    )
    if not sources:
        errors.append(f"no native sources found under {NATIVE_DIR}")
    for source in sources:
        if source.name not in sbom:
            errors.append(f"native source {source.relative_to(root)} not listed in SBOM")

    # Shipped third-party rows: last cell contains "Yes" (e.g. "Yes,
    # statically linked"). Licence column for those must be verified.
    for line_number, line in enumerate(sbom.splitlines(), start=1):
        if not line.lstrip().startswith("|") or "---" in line or "Licence (verified)" in line:
            continue
        cells = table_cells(line)
        if len(cells) < 4:
            continue
        ships, licence = cells[-1], cells[-2]
        # Restrict the unverified-licence rule to the third-party table,
        # whose shipped rows carry "Yes" in the final column.
        if ships.startswith("Yes"):
            if not licence or licence == "—" or "Unverified" in licence:
                errors.append(
                    f"SBOM line {line_number}: shipped component {cells[0]!r} "
                    f"has unverified licence {licence!r}"
                )

    if "not yet declared at root" in sbom and not (root / "LICENSE").exists():
        warnings.append("first-party licence undeclared at repo root (release blocker, ADR-0019)")

    for warning in warnings:
        print(f"warning: {warning}")
    if errors:
        print("NATIVE SBOM VIOLATIONS:", file=sys.stderr)
        for error in errors:
            print(f"  - {error}", file=sys.stderr)
        return 1
    print(f"native SBOM OK ({len(sources)} first-party sources listed)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
