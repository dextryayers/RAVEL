#!/usr/bin/env python3
"""Cookbook: convert a recovered function with the Python MCP client.

Talks to a running ``ravel-mcp`` server (stdio) whose host has already
opened a project and imported the target binary. Headless ``ravel-mcp``
starts with non-destructive Analysis tier only and no open project, so
importing from here is intentionally out of scope: run this against an
embedding host (such as the desktop shell session) that raised its tier
ceiling and opened the project, or adapt the transport to your host.

Conversion is an experimental structural rendering of recovered
pseudocode for reading (PLAN-2 MCV rules), not recompilation output.

Examples:
  RAVEL_MCP_BIN=/path/to/ravel-mcp python3 python/examples/convert_binary.py \\
      --image-id <uuid> --entry-rva 0x2760 --language rust
  RAVEL_MCP_BIN=/path/to/ravel-mcp python3 python/examples/convert_binary.py \\
      --image-id <uuid> --language python --all
"""

import argparse
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))

from ravel_client import RavelMcpClient, SubprocessTransport  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image-id", required=True, help="Imported image UUID")
    parser.add_argument("--language", default="c", help="c, cpp, rust, python, go, or ruby")
    parser.add_argument(
        "--entry-rva",
        default="",
        help="Function candidate RVA like 0x2760 (single-function mode)",
    )
    parser.add_argument(
        "--all",
        action="store_true",
        help="Convert all known candidates up to --max-functions",
    )
    parser.add_argument("--max-functions", type=int, default=64)
    args = parser.parse_args()

    server_bin = os.environ.get("RAVEL_MCP_BIN", "")
    if not server_bin:
        print("Set RAVEL_MCP_BIN to a built ravel-mcp binary.", file=sys.stderr)
        return 2

    client = RavelMcpClient(SubprocessTransport(server_bin))
    try:
        client.initialize()
        images = client.list_images()
        known = {
            item.get("id")
            for item in images
            if isinstance(item, dict) and item.get("id")
        } if isinstance(images, list) else set()
        if known and args.image_id not in known:
            print(f"image {args.image_id} is not imported in the open project", file=sys.stderr)
            return 1

        if args.all:
            result = client.convert_all(args.image_id, args.language, args.max_functions)
        else:
            if not args.entry_rva:
                print("Pass --entry-rva or --all.", file=sys.stderr)
                return 2
            result = client.convert_code(args.image_id, args.entry_rva, args.language)
        print(result.get("code", json.dumps(result, indent=2)))
        return 0
    finally:
        client.close()


if __name__ == "__main__":
    raise SystemExit(main())
