//! Headless line-delimited JSON MCP entry point.
//!
//! STDIO is the default transport for external clients. One JSON-RPC request
//! is read per line and one response is written per line. Logs stay on stderr
//! through `tracing`; stdout is reserved for protocol frames.

use mcp_protocol::{JsonRpcError, JsonRpcRequest, PermissionTier};
use mcp_server::McpServer;
use std::io::{self, BufRead, Write};

/// Maximum bytes accepted for one STDIO JSON-RPC line (PHASE-13 hardening:
/// an unbounded client line must never grow memory without limit).
const MAX_STDIO_LINE_BYTES: usize = 1024 * 1024;

/// One bounded STDIO line read result.
enum BoundedLine {
    /// Complete line within the cap (newline included when present).
    Line(String),
    /// Line exceeded the cap; the remainder of the line was drained so the
    /// next read starts at a fresh frame boundary.
    TooLong,
    /// Clean end of input with no buffered partial line.
    Eof,
}

fn read_bounded_line<R: BufRead>(reader: &mut R, max_bytes: usize) -> io::Result<BoundedLine> {
    let mut buf: Vec<u8> = Vec::new();
    let mut overflow = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if overflow {
                return Ok(BoundedLine::TooLong);
            }
            if buf.is_empty() {
                return Ok(BoundedLine::Eof);
            }
            break;
        }
        if let Some(pos) = available.iter().position(|byte| *byte == b'\n') {
            if !overflow {
                buf.extend_from_slice(&available[..=pos]);
                if buf.len() > max_bytes {
                    overflow = true;
                }
            }
            reader.consume(pos + 1);
            break;
        }
        if !overflow {
            buf.extend_from_slice(available);
            if buf.len() > max_bytes {
                overflow = true;
                buf.clear();
            }
        }
        let consumed = available.len();
        reader.consume(consumed);
    }
    if overflow {
        return Ok(BoundedLine::TooLong);
    }
    String::from_utf8(buf)
        .map(BoundedLine::Line)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn bounded_reader_returns_lines_and_resyncs_after_overflow() {
        let mut reader = Cursor::new(b"short\n0123456789abcdef\nnext\n");
        match read_bounded_line(&mut reader, 8).expect("read") {
            BoundedLine::Line(line) => assert_eq!(line, "short\n"),
            _ => panic!("expected first line"),
        }
        match read_bounded_line(&mut reader, 8).expect("read") {
            BoundedLine::TooLong => {}
            BoundedLine::Line(line) => panic!("expected TooLong, got line {line:?}"),
            BoundedLine::Eof => panic!("expected TooLong, got Eof"),
        }
        match read_bounded_line(&mut reader, 8).expect("read") {
            BoundedLine::Line(line) => assert_eq!(line, "next\n"),
            _ => panic!("expected resynced next line"),
        }
        match read_bounded_line(&mut reader, 8).expect("read") {
            BoundedLine::Eof => {}
            _ => panic!("expected Eof"),
        }
    }

    #[test]
    fn bounded_reader_returns_partial_final_line() {
        let mut reader = Cursor::new(b"tail-without-newline");
        match read_bounded_line(&mut reader, 1024).expect("read") {
            BoundedLine::Line(line) => assert_eq!(line, "tail-without-newline"),
            _ => panic!("expected partial final line"),
        }
    }
}

fn main() {
    telemetry::init_tracing();
    let mut server = McpServer::new(app_services::AppServices::new());
    // Headless clients start with non-destructive analysis only. An embedding
    // host must explicitly raise the ceiling after its own trust decision.
    server.set_max_tier(PermissionTier::Analysis);

    let stdin = io::stdin();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    loop {
        let response = match read_bounded_line(&mut reader, MAX_STDIO_LINE_BYTES) {
            Err(error) => {
                eprintln!("ravel-mcp: stdin read failed: {error}");
                break;
            }
            Ok(BoundedLine::Eof) => break,
            Ok(BoundedLine::TooLong) => Some(mcp_protocol::JsonRpcResponse::failure(
                None,
                JsonRpcError::invalid_request(format!(
                    "STDIO request line exceeds {MAX_STDIO_LINE_BYTES} bytes"
                )),
            )),
            Ok(BoundedLine::Line(line)) => {
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<JsonRpcRequest>(&line) {
                    Ok(request) => server.handle(request),
                    Err(error) => Some(mcp_protocol::JsonRpcResponse::failure(
                        None,
                        JsonRpcError::invalid_request(error.to_string()),
                    )),
                }
            }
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
