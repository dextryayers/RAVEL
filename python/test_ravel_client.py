"""Unit tests for the RAVEL Python MCP client (PLAN-C-CPP NCC-10/11).

Run: python3 -m unittest discover -s python -v
The live smoke test runs only when RAVEL_MCP_BIN points at a built
ravel-mcp binary; everything else uses a scripted fake transport.
"""

import json
import os
import unittest

from ravel_client import EXPECTED_TOOLS, McpError, RavelMcpClient


class FakeTransport:
    def __init__(self, incoming):
        self.incoming = list(incoming)
        self.sent = []

    def send_line(self, line):
        self.sent.append(json.loads(line))

    def recv_line(self):
        if not self.incoming:
            return None
        return self.incoming.pop(0)

    def close(self):
        pass


def init_response(request_id=1):
    return json.dumps(
        {
            "jsonrpc": "2.0",
            "id": request_id,
            "result": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "serverInfo": {"name": "ravel", "version": "test"},
            },
        }
    )


def initialized_client(extra_incoming=()):
    transport = FakeTransport([init_response(1), *extra_incoming])
    client = RavelMcpClient(transport)
    client.initialize()
    return client, transport


class InitializeTests(unittest.TestCase):
    def test_handshake_sends_initialize_then_notification(self):
        client, transport = initialized_client()
        self.assertEqual(transport.sent[0]["method"], "initialize")
        self.assertEqual(
            transport.sent[0]["params"]["protocolVersion"], "2025-06-18"
        )
        self.assertEqual(
            transport.sent[0]["params"]["clientInfo"]["name"], "ravel-python"
        )
        self.assertEqual(transport.sent[1]["method"], "notifications/initialized")
        self.assertNotIn("id", transport.sent[1])
        self.assertTrue(client.initialized)

    def test_request_before_initialize_is_rejected_locally(self):
        client = RavelMcpClient(FakeTransport([]))
        with self.assertRaises(RuntimeError):
            client.list_tools()


class ToolCallTests(unittest.TestCase):
    def test_call_tool_extracts_json_content(self):
        result = {
            "content": [{"type": "json", "data": {"ok": True}}],
            "isError": False,
        }
        client, _transport = initialized_client(
            [json.dumps({"jsonrpc": "2.0", "id": 2, "result": result})]
        )
        self.assertEqual(client.call_tool_json("project.current"), {"ok": True})

    def test_json_rpc_error_raises_typed_error(self):
        error = {
            "jsonrpc": "2.0",
            "id": 2,
            "error": {"code": -32602, "message": "bad params", "data": {}},
        }
        client, _transport = initialized_client([json.dumps(error)])
        with self.assertRaises(McpError) as caught:
            client.list_tools()
        self.assertEqual(caught.exception.code, -32602)
        self.assertEqual(caught.exception.message, "bad params")

    def test_mismatched_response_id_is_not_accepted_as_result(self):
        wrong = json.dumps({"jsonrpc": "2.0", "id": 99, "result": {"tools": []}})
        right = json.dumps({"jsonrpc": "2.0", "id": 2, "result": {"tools": []}})
        client, _transport = initialized_client([wrong, right])
        self.assertEqual(client.list_tools(), {"tools": []})


class DomainHelperTests(unittest.TestCase):
    def test_helpers_use_registered_tool_names(self):
        names = [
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
        ]
        incoming = []
        for index, _name in enumerate(names, start=2):
            incoming.append(
                json.dumps(
                    {
                        "jsonrpc": "2.0",
                        "id": index,
                        "result": {
                            "content": [{"type": "json", "data": {"id": index}}],
                            "isError": False,
                        },
                    }
                )
            )
        client, transport = initialized_client(incoming)
        client.current_project()
        client.list_images()
        client.image_detail("im-1")
        client.image_bytes_window("im-1", "0x1000", 16)
        client.disassemble("im-1")
        client.import_binary("/tmp/sample")
        client.diff({"image_id": "a"}, {"image_id": "b"})
        client.indicators({"image_id": "im-1"})
        client.convert_code("im-1", "0x1000", "rust")
        client.convert_all("im-1", "python")
        called = [
            frame["params"]["name"]
            for frame in transport.sent
            if frame.get("method") == "tools/call"
        ]
        self.assertEqual(called, names)

    def test_expected_tools_snapshot(self):
        self.assertEqual(
            EXPECTED_TOOLS,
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
            },
        )

    def test_bytes_window_arguments_are_bounded_client_side(self):
        client, _transport = initialized_client()
        with self.assertRaises(ValueError):
            client.image_bytes_window("im-1", "0x0", 4097)
        with self.assertRaises(ValueError):
            client.image_bytes_window("im-1", "0x0", 0)

    def test_image_indicators_composes_detail_and_disassembly(self):
        def tool_result(request_id, data):
            return json.dumps(
                {
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "result": {
                        "content": [{"type": "json", "data": data}],
                        "isError": False,
                    },
                }
            )

        detail = {
            "image": {"id": "im-1"},
            "symbols": [{"name": "_start", "demangled": "_start()"}],
            "strings": [{"text": "hello"}, {"text": ""}, {"no_text": 1}],
            "sections": [
                {"name": ".text", "entropy": 6.1, "executable": True},
                {"name": ".packed", "entropy": 7.9, "executable": False},
                {"name": ".unknown", "entropy": None, "executable": False},
            ],
        }
        disassembly = {
            "instructions": [{"mnemonic": "push"}, {"mnemonic": "call"}, {"bad": 1}]
        }
        report = {"signals": [], "limitations": []}
        client, transport = initialized_client(
            [
                tool_result(2, detail),
                tool_result(3, disassembly),
                tool_result(4, report),
            ]
        )
        self.assertEqual(client.image_indicators("im-1"), report)
        called = [
            frame["params"]["name"]
            for frame in transport.sent
            if frame.get("method") == "tools/call"
        ]
        self.assertEqual(
            called, ["image.detail", "image.disassemble", "binary.indicators"]
        )
        indicator_call = [
            frame
            for frame in transport.sent
            if frame.get("method") == "tools/call"
            and frame["params"]["name"] == "binary.indicators"
        ][0]
        engine_input = indicator_call["params"]["arguments"]["input"]
        self.assertEqual(engine_input["image_id"], "im-1")
        self.assertEqual(engine_input["names"], ["_start", "_start()"])
        self.assertEqual(engine_input["strings"], ["hello"])
        self.assertEqual(engine_input["mnemonics"], ["push", "call"])
        self.assertEqual(engine_input["sections"][1]["name"], ".packed")
        with self.assertRaises(ValueError):
            client.image_indicators("")

    def test_high_entropy_sections_filters_unmeasured(self):
        sections = [
            {"name": ".text", "entropy": 6.0},
            {"name": ".packed", "entropy": 7.9},
            {"name": ".edge", "entropy": 7.2},
            {"name": ".unknown", "entropy": None},
            {"name": ".missing"},
            "not-a-dict",
        ]
        filtered = RavelMcpClient.high_entropy_sections(sections)
        self.assertEqual(
            [section["name"] for section in filtered], [".packed", ".edge"]
        )
        self.assertEqual(
            RavelMcpClient.high_entropy_sections(sections, threshold=7.95), []
        )
        with self.assertRaises(ValueError):
            RavelMcpClient.high_entropy_sections(sections, threshold=9.0)

    def test_conversion_helpers_validate_language_and_cap(self):
        client, _transport = initialized_client()
        with self.assertRaises(ValueError):
            client.convert_code("im-1", "0x1000", "java")
        with self.assertRaises(ValueError):
            client.convert_all("im-1", "rust", 65)
        with self.assertRaises(ValueError):
            client.convert_all("im-1", "rust", 0)


@unittest.skipUnless(
    os.environ.get("RAVEL_MCP_BIN"), "set RAVEL_MCP_BIN to a built ravel-mcp binary"
)
class LiveSmokeTests(unittest.TestCase):
    def test_live_initialize_and_tool_list(self):
        client = RavelMcpClient.connect(os.environ["RAVEL_MCP_BIN"])
        try:
            tools = client.list_tools()["tools"]
            names = {tool["name"] for tool in tools}
            self.assertEqual(names, EXPECTED_TOOLS)
            window = next(t for t in tools if t["name"] == "image.bytes_window")
            self.assertIn("inputSchema", window)
            self.assertEqual(
                window["inputSchema"]["properties"]["length"]["maximum"], 4096
            )
        finally:
            client.close()


if __name__ == "__main__":
    unittest.main()
