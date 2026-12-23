//! What the runner knows of Claude Code: how it is started, and the few of its
//! lines that say how it is doing. All the others go through unread.
//!
//! The lines are read into plain structs that name only what is looked at. A
//! line that has half an emoji somewhere else is read that way, and not as a
//! `Value` or an enum with a tag, which take in the whole line first.

use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::messages::{Session, Start, Unread};

/// Says when Claude Code is at work and when it is done
/// (`session_state_changed`).
const ENVIRONMENT: [(&str, &str); 2] = [
    ("CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS", "1"),
    // Hako has the version it was made with, and gets the next one itself.
    ("DISABLE_UPDATES", "1"),
];

/// The ID of the question about the settings. Those of the others that ask are
/// UUIDs.
const SETTINGS: &str = "hako-runner-settings";

pub fn arguments(start: &Start) -> Vec<String> {
    let (option, id) = match &start.session {
        Session::New(id) => ("--session-id", id),
        Session::Resume(id) => ("--resume", id),
    };
    [
        "--print",
        "--verbose",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        // What is said comes back once Claude Code gets to it.
        "--replay-user-messages",
        // It asks for permission in JSON.
        "--permission-prompt-tool",
        "stdio",
        option,
        id,
    ]
    .into_iter()
    .map(String::from)
    .chain(start.arguments.iter().cloned())
    .collect()
}

pub fn environment(start: &Start) -> impl Iterator<Item = (&str, &str)> {
    ENVIRONMENT
        .into_iter()
        .chain([("PATH", start.path.as_str())])
}

/// Asks which settings Claude Code could not read. The documentation does not
/// have this one, the types of the Agent SDK do. The tests with the real Claude
/// Code (`tests/`) notice when it changes.
pub fn settings_question() -> String {
    format!(
        r#"{{"type":"control_request","request_id":"{SETTINGS}","request":{{"subtype":"get_settings"}}}}"#
    )
}

/// What a line of Claude Code says of how it is doing.
#[derive(Debug, PartialEq)]
pub enum Says {
    /// Whether it is done for now.
    Idle(bool),
    /// It got to what was said with this ID, or dropped it unread.
    Reached(String),
    /// Whether commands that it left running still do.
    Background(bool),
    /// It waits for an answer to this question, or no longer does.
    Asks(String),
    TakesBack(String),
    /// The answer to [`settings_question`], which is for the runner alone: all
    /// settings are in it, keys too.
    Settings(Result<Vec<Unread>, String>),
}

#[derive(Deserialize)]
struct Kind {
    r#type: String,
    #[serde(default)]
    subtype: Option<String>,
}

#[derive(Deserialize)]
struct State {
    state: String,
}

#[derive(Deserialize)]
struct Replayed {
    uuid: String,
    #[serde(rename = "isReplay", default)]
    is_replay: bool,
}

#[derive(Deserialize)]
struct Lifecycle {
    command_uuid: String,
    state: String,
}

#[derive(Deserialize)]
struct Tasks {
    tasks: Vec<IgnoredAny>,
}

#[derive(Deserialize)]
struct Question {
    request_id: String,
}

#[derive(Deserialize)]
struct Answer {
    response: Response,
}

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    response: Option<Settings>,
}

#[derive(Deserialize)]
struct Settings {
    #[serde(default)]
    errors: Vec<Unread>,
}

fn read<'a, T: Deserialize<'a>>(line: &'a str) -> Option<T> {
    serde_json::from_str(line).ok()
}

impl Says {
    pub fn read(line: &str) -> Option<Says> {
        let kind: Kind = read(line)?;
        match (kind.r#type.as_str(), kind.subtype.as_deref()) {
            ("system", Some("session_state_changed")) => {
                read::<State>(line).map(|is| Says::Idle(is.state == "idle"))
            }
            ("system", Some("background_tasks_changed")) => {
                read::<Tasks>(line).map(|are| Says::Background(!are.tasks.is_empty()))
            }
            ("user", _) => read::<Replayed>(line)
                .filter(|said| said.is_replay)
                .map(|said| Says::Reached(said.uuid)),
            // One that is started comes back as said too, a moment later.
            ("command_lifecycle", _) => read::<Lifecycle>(line)
                .filter(|is| is.state == "cancelled")
                .map(|is| Says::Reached(is.command_uuid)),
            ("control_request", _) => read::<Question>(line).map(|is| Says::Asks(is.request_id)),
            ("control_cancel_request", _) => {
                read::<Question>(line).map(|is| Says::TakesBack(is.request_id))
            }
            ("control_response", _) => {
                // The answer to another question has other things in it.
                if answered(line)? != SETTINGS {
                    return None;
                }
                let settings = match read::<Answer>(line).map(|answer| answer.response) {
                    Some(Response {
                        response: Some(settings),
                        ..
                    }) => Ok(settings.errors),
                    Some(Response {
                        error: Some(error), ..
                    }) => Err(error),
                    _ => Err("Claude Code says of its settings what Hako does not know".into()),
                };
                Some(Says::Settings(settings))
            }
            _ => None,
        }
    }
}

/// The question that a line answers, by its ID.
pub fn answered(line: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Answer {
        response: Question,
    }
    let kind: Kind = read(line)?;
    (kind.r#type == "control_response")
        .then(|| read::<Answer>(line))
        .flatten()
        .map(|answer| answer.response.request_id)
}

/// The ID of what a line has the user say.
pub fn said(line: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Said {
        uuid: String,
    }
    let kind: Kind = read(line)?;
    (kind.r#type == "user")
        .then(|| read::<Said>(line))
        .flatten()
        .map(|said| said.uuid)
}
