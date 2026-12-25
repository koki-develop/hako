//! The tools of Hako, as the MCP server that Claude Code takes them from. There
//! is no process or port for it: what Claude Code asks of it comes as a line of
//! its own, and the answer goes back the same way (`claude.rs`).
//!
//! In here is how it is asked and answered. What the tools do is in
//! `workers.rs`, which knows nothing of MCP, so that a command could be another
//! way to it.

use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};

/// The name of the server. Claude Code puts it before the name of each tool.
pub const NAME: &str = "hako";

const START: &str = "start_worker";
const MESSAGE: &str = "message_worker";
const STOP: &str = "stop_worker";

/// The error that JSON-RPC has for what is not there.
const NO_METHOD: i64 = -32601;

/// What Claude Code asks for.
#[derive(Debug, PartialEq)]
pub enum Asks {
    /// Nothing to do, and this is the answer.
    Answer(Value),
    /// A tool, by the ID that the answer is to have.
    Tool(Value, Result<Tool, String>),
    /// It no longer waits for the answer with this ID, and drops it.
    TakesBack(Value),
}

/// What a Bot can have done.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "name", content = "arguments")]
pub enum Tool {
    #[serde(rename = "start_worker")]
    Start(Task),
    #[serde(rename = "message_worker")]
    Message { worker: String, message: String },
    #[serde(rename = "stop_worker")]
    Stop { worker: String },
}

#[derive(Debug, PartialEq, Deserialize)]
pub struct Task {
    pub title: String,
    pub folder: PathBuf,
    pub prompt: String,
    #[serde(default)]
    pub in_place: bool,
}

/// The names of all tools as Claude Code has them, for its arguments.
pub fn names() -> String {
    [START, MESSAGE, STOP]
        .map(|name| format!("mcp__{NAME}__{name}"))
        .join(",")
}

/// Whether this is one of them, as Claude Code has it.
pub fn is_tool(name: &str) -> bool {
    names().split(',').any(|tool| tool == name)
}

/// What a Bot has done with this, if it is one of them.
pub fn tool(name: &str, input: &str) -> Option<Tool> {
    let name = name.strip_prefix(&format!("mcp__{NAME}__"))?;
    let input: Value = serde_json::from_str(input).ok()?;
    Tool::deserialize(json!({ "name": name, "arguments": input })).ok()
}

/// The number in what a Bot calls a worker by.
pub fn number(worker: &str) -> Option<u64> {
    worker.trim().trim_start_matches('w').parse().ok()
}

/// Claude Code waits for an answer to a notification too, though MCP has none,
/// and does not look at it.
pub fn read(message: &Value) -> Asks {
    let id = message.get("id").unwrap_or(&json!(0)).clone();
    let method = message["method"].as_str().unwrap_or_default();
    let result = match method {
        // Whatever version it speaks: what is said here is the same in all.
        "initialize" => json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": NAME, "version": env!("CARGO_PKG_VERSION") },
        }),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let tool = Tool::deserialize(&message["params"]).map_err(|error| error.to_string());
            return Asks::Tool(id, tool);
        }
        "notifications/cancelled" => {
            return Asks::TakesBack(message["params"]["requestId"].clone());
        }
        "ping" => json!({}),
        _ if method.starts_with("notifications/") => json!({}),
        _ => {
            return Asks::Answer(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": NO_METHOD, "message": "There is no such method." },
            }));
        }
    };
    Asks::Answer(answer(&id, result))
}

/// The answer to a tool: what it did, or why it could not, which the model can
/// do something about.
pub fn did(id: &Value, what: &Result<String, String>) -> Value {
    let (Ok(text) | Err(text)) = what;
    let content = json!([{ "type": "text", "text": text }]);
    answer(id, json!({ "content": content, "isError": what.is_err() }))
}

/// The answer to what needs none.
pub fn heard() -> Value {
    answer(&json!(0), json!({}))
}

fn answer(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn tools() -> Value {
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "name": name,
            "description": description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
            },
            // It has them at hand from the start, and need not look for them.
            "_meta": { "anthropic/alwaysLoad": true },
        })
    };
    let text = |description: &str| json!({ "type": "string", "description": description });
    let worker = text("Its number, as in w3.");
    // Kept to what a Bot cannot do without: what else it is to know, the answers
    // and the errors say when it matters.
    json!([
        tool(
            START,
            "Starts a worker, a Claude Code of its own, and returns at once. Its reply comes to \
             you as a message after your turn.",
            json!({
                "title": text("A few words, for the list that the user sees."),
                "folder": text(
                    "Absolute path. In a git repository, the worker gets a new worktree from the \
                     default branch.",
                ),
                "prompt": text("What it is to do. It sees nothing of this conversation."),
                "in_place": {
                    "type": "boolean",
                    "description": "true to work in the folder itself, as it is now.",
                },
            }),
            &["title", "folder", "prompt"],
        ),
        tool(
            MESSAGE,
            "Tells a worker more. Its reply comes to you as a message after your turn.",
            json!({ "worker": worker, "message": text("What it is to know or do.") }),
            &["worker", "message"],
        ),
        tool(
            STOP,
            "Ends a worker that is done or no longer needed.",
            json!({ "worker": worker }),
            &["worker"],
        ),
    ])
}
