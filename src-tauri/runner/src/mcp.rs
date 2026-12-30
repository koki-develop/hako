//! The tools of Hako, as the MCP server that Claude Code takes them from. There
//! is no process or port for it: what Claude Code asks of it comes as a line of
//! its own, and the answer goes back the same way (`claude.rs`).
//!
//! In here is how it is asked and answered. What the tools do is in
//! `workers.rs` and `between.rs`, which know nothing of MCP, so that a command
//! could be another way to it, and for the Bots in Hako.

use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::messages::{ChangedBot, ChangedSchedule, NewBot, NewSchedule, OneSchedule};

/// The name of the server. Claude Code puts it before the name of each tool.
pub const NAME: &str = "hako";

/// What Hako has for itself in the answer of a tool, in its `_meta`.
pub const META: &str = "hako/did";

const START: &str = "start_worker";
const MESSAGE: &str = "message_worker";
const STOP: &str = "stop_worker";
const LIST: &str = "list_bots";
const CREATE: &str = "create_bot";
const UPDATE: &str = "update_bot";
const TELL: &str = "message_bot";
const LIST_SCHEDULES: &str = "list_schedules";
const CREATE_SCHEDULE: &str = "create_schedule";
const UPDATE_SCHEDULE: &str = "update_schedule";
const DELETE_SCHEDULE: &str = "delete_schedule";

/// The ones that Claude Code does not look into before it uses them. A Bot can have read
/// something that wants it to make or change one, to have one do something, or to do something
/// itself later, so those are not among them: the check of auto mode has to find nothing wrong
/// first.
const ALLOWED: [&str; 6] = [START, MESSAGE, STOP, LIST, LIST_SCHEDULES, DELETE_SCHEDULE];
const CHECKED: [&str; 5] = [CREATE, UPDATE, TELL, CREATE_SCHEDULE, UPDATE_SCHEDULE];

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
    #[serde(rename = "list_bots")]
    ListBots {},
    #[serde(rename = "create_bot")]
    CreateBot(NewBot),
    #[serde(rename = "update_bot")]
    UpdateBot(ChangedBot),
    #[serde(rename = "message_bot")]
    MessageBot(Letter),
    #[serde(rename = "list_schedules")]
    ListSchedules {},
    #[serde(rename = "create_schedule")]
    CreateSchedule(NewSchedule),
    #[serde(rename = "update_schedule")]
    UpdateSchedule(ChangedSchedule),
    #[serde(rename = "delete_schedule")]
    DeleteSchedule(OneSchedule),
}

#[derive(Debug, PartialEq, Deserialize)]
pub struct Letter {
    /// The ID of the one that is to get it.
    pub bot: String,
    pub message: String,
    /// The ID of the request that it replies to.
    pub reply_to: Option<String>,
}

#[derive(Debug, PartialEq, Deserialize)]
pub struct Task {
    pub title: String,
    pub folder: PathBuf,
    pub prompt: String,
    #[serde(default)]
    pub in_place: bool,
}

/// The names of the ones that are [`ALLOWED`] as Claude Code has them, for its arguments.
pub fn allowed() -> String {
    ALLOWED.map(|name| format!("mcp__{NAME}__{name}")).join(",")
}

/// Whether this is one of them, as Claude Code has it.
pub fn is_tool(name: &str) -> bool {
    let name = name.strip_prefix(&format!("mcp__{NAME}__"));
    name.is_some_and(|name| ALLOWED.contains(&name) || CHECKED.contains(&name))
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
/// do something about, and what else it is told `with` it. Claude Code keeps the `meta`
/// for programs, and the model does not get it.
pub fn did(
    id: &Value,
    what: &Result<String, String>,
    with: &[&str],
    meta: Option<&Value>,
) -> Value {
    let (Ok(text) | Err(text)) = what;
    let texts = [text.as_str()].into_iter().chain(with.iter().copied());
    let content: Vec<_> = texts
        .map(|text| json!({ "type": "text", "text": text }))
        .collect();
    let mut result = json!({ "content": content, "isError": what.is_err() });
    if let Some(meta) = meta {
        result["_meta"] = json!({ META: meta });
    }
    answer(id, result)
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
    let schedule = text("Its ID.");
    let prompt = text("What you are to do then.");
    let when = json!({
        "type": "object",
        "description": "On the clock of the user.",
        "properties": {
            "repeat": {
                "type": "string",
                "enum": ["daily", "weekly", "monthly", "interval", "once"],
            },
            "time": text("As in 09:00. For all but interval."),
            "days": {
                "type": "array",
                "items": {
                    "type": "string",
                    "enum": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"],
                },
                "description": "For weekly.",
            },
            "day": { "type": "integer", "description": "For monthly, 1 to 31." },
            "minutes": { "type": "integer", "description": "For interval." },
            "date": text("As in 2026-12-30. For once."),
        },
        "required": ["repeat"],
    });
    // Kept to what a Bot cannot do without: what else it is to know, the answers
    // and the errors say when it matters.
    let mut tools = json!([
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
        tool(
            LIST,
            "Lists the Bots, with what each is to do.",
            json!({}),
            &[],
        ),
        tool(
            CREATE,
            "Makes a Bot, which the user talks to in a conversation of its own.",
            json!({
                "name": { "type": "string" },
                "instructions": text("What it is to do, in its CLAUDE.md."),
            }),
            &["name"],
        ),
        tool(
            UPDATE,
            "Changes a Bot. What is left out stays.",
            json!({
                "bot": text("Its ID."),
                "name": { "type": "string" },
                "instructions": text("All of them, as they are to be."),
            }),
            &["bot"],
        ),
        tool(
            TELL,
            "Sends a message to another Bot, to ask something of it or to reply. Its reply \
             comes to you as a message after your turn.",
            json!({
                "bot": text("Its ID."),
                "message": text("It sees nothing of this conversation."),
                "reply_to": text("The ID of the request that this is the reply to."),
            }),
            &["bot", "message"],
        ),
        tool(LIST_SCHEDULES, "Lists your schedules.", json!({}), &[]),
        tool(
            CREATE_SCHEDULE,
            "Makes a schedule. At each of its times, the prompt comes to you as a message in \
             this conversation, also when the user is away.",
            json!({
                "name": text("A few words, for the user."),
                "prompt": prompt,
                "when": when,
            }),
            &["name", "prompt", "when"],
        ),
        tool(
            UPDATE_SCHEDULE,
            "Changes a schedule. What is left out stays.",
            json!({
                "schedule": schedule,
                "name": { "type": "string" },
                "prompt": prompt,
                "when": when,
            }),
            &["schedule"],
        ),
        tool(
            DELETE_SCHEDULE,
            "Deletes a schedule.",
            json!({ "schedule": schedule }),
            &["schedule"],
        ),
    ]);
    // Longer than it is without this, Claude Code keeps it in a file, and the Bot sees only
    // the start of it. This is the most that there can be.
    tools[3]["_meta"]["anthropic/maxResultSizeChars"] = 500_000.into();
    tools
}
