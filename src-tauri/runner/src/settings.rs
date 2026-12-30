//! What every Claude Code that Hako starts is told with `--settings`, whatever the user has
//! in theirs. Of a list like `deny`, the ones of the user stay too.

use serde_json::{Value, json};

use crate::keep::KEEPS_ALL;

/// Those of all, and one that only some have.
pub fn with(name: &str, value: Value) -> Value {
    let (keeps_all, days) = KEEPS_ALL;
    let mut all = json!({
        keeps_all: days,
        // Another Claude Code of the user, in a terminal or for another Bot, would have it
        // begin by itself, and no conversation says so.
        // <https://code.claude.com/docs/en/cross-session-messaging>
        "crossSessionInbound": "refuse",
        // Without the list it does not look for one either. It could still message one that
        // it knows the name of: `SendMessage` is for its subagents too.
        "permissions": {"deny": ["ListAgents"]},
    });
    all[name] = value;
    all
}
