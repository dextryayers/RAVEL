//! Headless line-delimited JSON MCP entry point.
//!
//! STDIO is the default transport for external clients. One JSON-RPC request
//! is read per line and one response is written per line. Logs stay on stderr
//! through `tracing`; stdout is reserved for protocol frames.

use mcp_protocol::{JsonRpcRequest, PermissionTier};
use mcp_server::McpServer;
use std::io::{self, BufRead, Write};

fn main() {
    telemetry::init_tracing();
    let mut server = McpServer::new(app_services::AppServices::new());
    // Headless clients start with non-destructive analysis only. An embedding
    // host must explicitly raise the ceiling after its own trust decision.
    server.set_max_tier(PermissionTier::Analysis);

    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) if !line.trim().is_empty() => line,
            Ok(_) => continue,
            Err(error) => {
                eprintln!("ravel-mcp: stdin read failed: {error}");
                break;
            }
        };
        let response = match serde_json::from_str::<JsonRpcRequest>(&line) {
            Ok(request) => server.handle(request),
            Err(error) => Some(mcp_protocol::JsonRpcResponse::failure(
                None,
                mcp_protocol::JsonRpcError::invalid_request(error.to_string()),
            )),
        };
        if let Some(response) = response {
            match serde_json::to_writer(&mut stdout, &response) {
                Ok(()) => {
                    let _ = stdout.write_all(b"\n");
                    let _ = stdout.flush();
                }
                Err(error) => {
                    eprintln!("ravel-mcp: stdout write failed: {error}");
                    break;
                }
            }
        }
    }
}
