"""RAVEL MCP client for Python automation (PLAN-C-CPP NCC-10/11).

Stdlib-only synchronous JSON-RPC client speaking line-delimited MCP to a
ravel-mcp subprocess (the ADR-0017 sidecar decision). Every call goes
through the same Rust service facade as the UI and MCP clients: this
library enforces no policy of its own beyond request shaping, because
tier/consent/audit decisions belong to the server.

Usage:
    client = RavelMcpClient.connect("/path/to/ravel-mcp")
    images = client.list_images()
    detail = client.image_detail(images[0]["id"])
    client.close()
"""

import json
import subprocess

PROTOCOL_VERSION = "2025-06-18"
CLIENT_NAME = "ravel-python"
CLIENT_VERSION = "0.1.0"

EXPECTED_TOOLS = frozenset(
    {
        "project.current",
        "project.list_images",
        "image.detail",
        "image.bytes_window",
        "image.disassemble",
        "project.import_binary",
        "binary.diff",
        "binary.indicators",
        "image.convert_code",
        "image.convert_all",
    }
)

MAX_BYTES_WINDOW = 4096
CONVERSION_LANGUAGES = ("c", "cpp", "rust", "python", "go", "ruby")
MAX_CONVERT_FUNCTIONS = 64
# Mirrors the Rust intelligence engine threshold (binary-intelligence):
# a measured section entropy at or above this is a high-entropy signal.
HIGH_ENTROPY_THRESHOLD = 7.2


class McpError(Exception):
    """A JSON-RPC error returned by the RAVEL MCP server."""

    def __init__(self, code, message, data=None):
        super().__init__(message)
        self.code = code
        self.message = message
        self.data = data


class SubprocessTransport:
    """Line transport over a ravel-mcp subprocess (stdout is protocol-only)."""

    def __init__(self, binary_path):
        self._proc = subprocess.Popen(
            [binary_path],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            bufsize=1,
        )

    def send_line(self, line):
        self._proc.stdin.write(line + "\n")
        self._proc.stdin.flush()

    def recv_line(self):
        line = self._proc.stdout.readline()
        if line == "":
            return None
        return line.rstrip("\n")

    def close(self):
        try:
            if self._proc.stdin:
                self._proc.stdin.close()
            self._proc.wait(timeout=5)
            if self._proc.stdout:
                self._proc.stdout.close()
        except Exception:
            self._proc.kill()


class RavelMcpClient:
    """Synchronous MCP client over a line transport."""

    def __init__(self, transport):
        self._transport = transport
        self._next_id = 1
        self._initialized = False
        self.events = []

    @classmethod
    def connect(cls, binary_path):
        client = cls(SubprocessTransport(binary_path))
        client.initialize()
        return client

    @property
    def initialized(self):
        return self._initialized

    def initialize(self, protocol_version=PROTOCOL_VERSION):
        if self._initialized:
            raise RuntimeError("client is already initialized")
        self.request(
            "initialize",
            {
                "protocolVersion": protocol_version,
                "capabilities": {},
                "clientInfo": {"name": CLIENT_NAME, "version": CLIENT_VERSION},
            },
            _skip_init_guard=True,
        )
        self.notify("notifications/initialized", {})
        self._initialized = True

    def _send(self, payload):
        self._transport.send_line(json.dumps(payload))

    def request(self, method, params=None, _skip_init_guard=False):
        if not _skip_init_guard and not self._initialized:
            raise RuntimeError("call initialize() before sending requests")
        request_id = self._next_id
        self._next_id += 1
        frame = {"jsonrpc": "2.0", "id": request_id, "method": method}
        if params is not None:
            frame["params"] = params
        self._send(frame)
        while True:
            line = self._transport.recv_line()
            if line is None:
                raise McpError(-32000, "RAVEL MCP transport closed")
            if not line.strip():
                continue
            message = json.loads(line)
            if message.get("id") != request_id:
                # Notifications / out-of-order frames are retained, not
                # mistaken for this request's result.
                self.events.append(message)
                continue
            if "error" in message and message["error"] is not None:
                error = message["error"]
                raise McpError(
                    error.get("code", -32000),
                    error.get("message", "unknown MCP error"),
                    error.get("data"),
                )
            return message.get("result")

    def notify(self, method, params=None):
        frame = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            frame["params"] = params
        self._send(frame)

    def close(self):
        self._transport.close()

    # -- generic MCP surfaces -------------------------------------------------

    def list_tools(self):
        return self.request("tools/list", {})

    def list_resources(self):
        return self.request("resources/list", {})

    def read_resource(self, uri):
        return self.request("resources/read", {"uri": uri})

    def list_prompts(self):
        return self.request("prompts/list", {})

    def get_prompt(self, name, arguments=None):
        return self.request(
            "prompts/get", {"name": name, "arguments": arguments or {}}
        )

    def call_tool(self, name, arguments=None):
        return self.request(
            "tools/call", {"name": name, "arguments": arguments or {}}
        )

    def call_tool_json(self, name, arguments=None):
        """Call a tool and unwrap its first JSON content item."""
        result = self.call_tool(name, arguments)
        content = (result or {}).get("content") or []
        for item in content:
            if item.get("type") == "json":
                return item.get("data")
        raise McpError(-32002, f"tool {name} returned no JSON content", result)

    # -- domain helpers (one per registered tool, see EXPECTED_TOOLS) ---------

    def current_project(self):
        return self.call_tool_json("project.current")

    def list_images(self):
        return self.call_tool_json("project.list_images")

    def image_detail(self, image_id):
        return self.call_tool_json("image.detail", {"image_id": image_id})

    def image_bytes_window(self, image_id, rva, length):
        if not image_id or not rva:
            raise ValueError("image_id and rva are required")
        if not isinstance(length, int) or length < 1 or length > MAX_BYTES_WINDOW:
            raise ValueError(f"length must be 1..={MAX_BYTES_WINDOW}")
        return self.call_tool_json(
            "image.bytes_window",
            {"image_id": image_id, "rva": rva, "length": length},
        )

    def disassemble(self, image_id, mode="recursive", thumb=False):
        return self.call_tool_json(
            "image.disassemble",
            {"image_id": image_id, "mode": mode, "thumb": thumb},
        )

    def convert_code(self, image_id, entry_rva, language="c"):
        if not image_id or not entry_rva:
            raise ValueError("image_id and entry_rva are required")
        if language not in CONVERSION_LANGUAGES:
            raise ValueError(f"language must be one of {CONVERSION_LANGUAGES}")
        return self.call_tool_json(
            "image.convert_code",
            {"image_id": image_id, "entry_rva": entry_rva, "language": language},
        )

    def convert_all(self, image_id, language="c", max_functions=64):
        if not image_id:
            raise ValueError("image_id is required")
        if language not in CONVERSION_LANGUAGES:
            raise ValueError(f"language must be one of {CONVERSION_LANGUAGES}")
        if not isinstance(max_functions, int) or not (
            1 <= max_functions <= MAX_CONVERT_FUNCTIONS
        ):
            raise ValueError(f"max_functions must be 1..={MAX_CONVERT_FUNCTIONS}")
        return self.call_tool_json(
            "image.convert_all",
            {
                "image_id": image_id,
                "language": language,
                "max_functions": max_functions,
            },
        )

    def import_binary(self, path, raw_base=None, raw_arch=None):
        arguments = {"path": path}
        if raw_base is not None:
            arguments["raw_base"] = raw_base
        if raw_arch is not None:
            arguments["raw_arch"] = raw_arch
        return self.call_tool_json("project.import_binary", arguments)

    def diff(self, left, right):
        return self.call_tool_json("binary.diff", {"left": left, "right": right})

    def indicators(self, intelligence_input):
        return self.call_tool_json("binary.indicators", {"input": intelligence_input})

    def image_indicators(self, image_id):
        """Compose an intelligence input from live image facts and scan it.

        Fetches image detail (symbols, strings, sections) and a recursive
        disassembly (mnemonics) through the same MCP tools, then calls
        binary.indicators. Section entropy values, when the detail DTO
        carries them, are passed through unchanged; the server-side scan
        measures its own sampled entropy when they are absent. If
        disassembly is unavailable the scan still runs on names, strings,
        and sections, and the engine reports that limitation.
        """
        if not image_id:
            raise ValueError("image_id is required")
        detail = self.image_detail(image_id) or {}
        try:
            disassembly = self.disassemble(image_id) or {}
        except McpError:
            disassembly = {}
        names = []
        for symbol in detail.get("symbols") or []:
            if isinstance(symbol, dict):
                if symbol.get("name"):
                    names.append(symbol["name"])
                if symbol.get("demangled"):
                    names.append(symbol["demangled"])
        strings = [
            item["text"]
            for item in detail.get("strings") or []
            if isinstance(item, dict) and item.get("text")
        ]
        mnemonics = [
            item["mnemonic"]
            for item in disassembly.get("instructions") or []
            if isinstance(item, dict) and item.get("mnemonic")
        ]
        sections = [
            {
                "name": section.get("name"),
                "entropy": section.get("entropy"),
                "executable": bool(section.get("executable", False)),
            }
            for section in detail.get("sections") or []
            if isinstance(section, dict)
        ]
        return self.indicators(
            {
                "image_id": image_id,
                "names": names,
                "mnemonics": mnemonics,
                "strings": strings,
                "sections": sections,
            }
        )

    @staticmethod
    def high_entropy_sections(sections, threshold=HIGH_ENTROPY_THRESHOLD):
        """Filter section dicts to those with measured entropy >= threshold.

        Sections without a numeric entropy measurement never pass: an
        absent measurement is not evidence of packing or encryption.
        """
        if not isinstance(threshold, (int, float)) or not (0.0 <= threshold <= 8.0):
            raise ValueError("threshold must be a number in 0..8")
        return [
            section
            for section in sections
            if isinstance(section, dict)
            and isinstance(section.get("entropy"), (int, float))
            and section["entropy"] >= threshold
        ]
