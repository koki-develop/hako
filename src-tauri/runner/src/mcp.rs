//! The tools of Hako, as the MCP server that Claude Code takes them from. There
//! is no process or port for it: what Claude Code asks of it comes as a line of
//! its own, and the answer goes back the same way (`claude.rs`).
//!
//! It has no tools yet.

use serde_json::{Value, json};

/// The name of the server. Claude Code puts it before the name of each tool.
pub const NAME: &str = "hako";

/// The errors that JSON-RPC and MCP have for what is not there.
const NO_METHOD: i64 = -32601;
const NO_TOOL: i64 = -32602;

/// The answer to a message of the protocol. Claude Code waits for one to a
/// notification too, though MCP has none, and does not look at it.
pub fn answer(message: &Value) -> Value {
    let id = message.get("id").unwrap_or(&json!(0)).clone();
    let method = message["method"].as_str().unwrap_or_default();
    let result = match method {
        // Whatever version it speaks: what is said here is the same in all.
        "initialize" => Ok(json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": NAME, "version": env!("CARGO_PKG_VERSION") },
        })),
        "tools/list" => Ok(json!({ "tools": [] })),
        "tools/call" => Err((NO_TOOL, "There is no such tool.")),
        "ping" => Ok(json!({})),
        _ if method.starts_with("notifications/") => Ok(json!({})),
        _ => Err((NO_METHOD, "There is no such method.")),
    };
    match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message },
        }),
    }
}
