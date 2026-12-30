//! What the runner knows of Claude Code: how it is started, and the few of its
//! lines that say how it is doing. All the others go through unread.
//!
//! The lines are read into plain structs that name only what is looked at. A
//! line that has half an emoji somewhere else is read that way, and not as a
//! `Value` or an enum with a tag, which take in the whole line first.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::hooks::Notice;
use crate::mcp;
use crate::messages::{INITIALIZED, Session, Start, Unread};

/// Says when Claude Code is at work and when it is done
/// (`session_state_changed`).
const ENVIRONMENT: [(&str, &str); 4] = [
    ("CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS", "1"),
    // Hako has the version it was made with, and gets the next one itself.
    ("DISABLE_UPDATES", "1"),
    // It goes on trying for as long as it cannot reach Anthropic, or Anthropic
    // is too busy.
    ("CLAUDE_CODE_RETRY_WATCHDOG", "1"),
    // Never without this one: it would also wait for hours when the plan of the
    // user is used up, and then go on by itself. With 0 it does.
    ("CLAUDE_CODE_RETRY_WATCHDOG_MAX_USAGE_LIMIT_WAIT_MS", "1"),
];

/// Has it know what comes at a set time ([`say_at_time`]) as that. Without it, it takes that
/// for something the user typed.
const OF_BOTS: [(&str, &str); 1] = [("CLAUDE_CODE_HOST_SCHEDULED_RUN", "1")];

/// It has the schedules of Hako in the place of this one, which ends after 30 days, comes up to
/// half an hour late and does not make up for a time that it did not run at. The user would not
/// see it either.
const NOT_FOR_BOTS: &str = "CronCreate";

/// The ID of the question about the settings. Those of the others that ask are
/// UUIDs.
const SETTINGS: &str = "hako-runner-settings";

/// What the IDs begin with of all that is asked for what it runs with (`runs.rs`).
/// The number of the question comes after it.
const RUNS: &str = "hako-runner-runs";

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
        // It goes by what `--append-system-prompt` says now, and not by what it
        // said when the conversation began.
        "--system-prompt-snapshot",
        "off",
        option,
        id,
    ]
    .into_iter()
    .map(String::from)
    // Nobody is asked whether a Bot may have workers.
    .chain(start.workers.iter().flat_map(|_| {
        [
            "--allowedTools".into(),
            mcp::allowed(),
            "--disallowedTools".into(),
            NOT_FOR_BOTS.into(),
        ]
    }))
    .chain(option_of("--model", start.runs.model.as_ref()))
    .chain(option_of("--effort", start.runs.effort.as_ref()))
    .chain(start.arguments.iter().cloned())
    .collect()
}

fn option_of(name: &str, value: Option<&String>) -> impl Iterator<Item = String> + use<> {
    value
        .map(|value| [name.to_string(), value.clone()])
        .into_iter()
        .flatten()
}

pub fn environment(start: &Start) -> impl Iterator<Item = (&str, &str)> {
    ENVIRONMENT
        .into_iter()
        .chain(start.workers.iter().flat_map(|_| OF_BOTS))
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

/// Asks what it runs with, and what the settings say of that.
pub fn runs_question(number: u64) -> String {
    ask_for_runs(number, &json!({"subtype": "get_settings"}))
}

/// Has it use this model from its next question to the model on. `default` is the
/// one of the account of the user, whatever the settings say. It can answer what is
/// asked after it first.
pub fn set_model(number: u64, model: &str) -> String {
    ask_for_runs(number, &json!({"subtype": "set_model", "model": model}))
}

/// Has it make this much effort from its next answer on. None is what the model
/// does by itself, whatever the settings say.
pub fn set_effort(number: u64, effort: Option<&str>) -> String {
    ask_for_runs(
        number,
        &json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": effort}}),
    )
}

fn ask_for_runs(number: u64, request: &Value) -> String {
    ask(&format!("{RUNS}-{number}"), request)
}

fn ask(id: &str, request: &Value) -> String {
    json!({"type": "control_request", "request_id": id, "request": request}).to_string()
}

/// Begins the conversation, and says whether there are the tools of Hako.
pub fn initialize(start: &Start) -> String {
    let servers: &[&str] = if start.workers.is_some() {
        &[mcp::NAME]
    } else {
        &[]
    };
    ask(
        INITIALIZED,
        &json!({"subtype": "initialize", "sdkMcpServers": servers}),
    )
}

/// The answer to [`Says::AsksHako`].
pub fn answer_of_hako(id: &str, answer: &Value) -> String {
    json!({
        "type": "control_response",
        "response": {
            "subtype": "success",
            "request_id": id,
            "response": { "mcp_response": answer },
        },
    })
    .to_string()
}

/// Has it read something that no person said, which it is told, and answer it,
/// or read it only with what it is told next.
pub fn say(id: &str, text: &str, answer: bool) -> String {
    let mut line = json!({
        "type": "user",
        "message": { "role": "user", "content": text },
        "parent_tool_use_id": null,
        "uuid": id,
        // Both are needed, or it takes this for something a person typed.
        "isSynthetic": true,
        "client_composed": true,
    });
    if !answer {
        line["shouldQuery"] = json!(false);
    }
    line.to_string()
}

/// Has it do what is to be done at this time. Claude is told that nobody is there, and that
/// this is no new permission for anything.
pub fn say_at_time(id: &str, text: &str) -> String {
    let origin = json!({
        "kind": "task-notification",
        "subkind": "scheduled-trigger",
        "fireReason": "scheduled",
    });
    json!({
        "type": "user",
        "message": { "role": "user", "content": text },
        "parent_tool_use_id": null,
        "uuid": id,
        "origin": origin,
    })
    .to_string()
}

/// What a line of Claude Code says of how it is doing.
#[derive(Debug, PartialEq)]
pub enum Says {
    Is(State),
    /// Which conversation it has, by the ID it has there, and where it works. It
    /// says so before each answer.
    Has {
        session: String,
        folder: PathBuf,
    },
    /// A piece of what it is writing, and then the whole of that. With each is the
    /// tool that has an agent of its own, when that writes it.
    Writes(Option<String>),
    Wrote(Option<String>, Wrote),
    /// How an answer ended.
    Answered(Answered),
    /// An answer ended early, as it makes way for what the user said next.
    MakesWay,
    /// It got to what was said with this ID, or dropped it. It also says that it
    /// dropped what it got to, when that was not answered to the end.
    Began(String),
    Dropped(String),
    /// It is done with what was said with this ID.
    Done(String),
    /// A hook of the user held something back ([`crate::hooks`]).
    Hook(Notice),
    /// Whether commands that it left running still do.
    Background(bool),
    /// When it goes on by itself, in milliseconds since 1970, or None when it does not any
    /// more. It has one such timer at most, which is gone when it ends.
    Wakes(Option<u64>),
    /// It waits for an answer to the question with this ID, in words for the
    /// model, or no longer does.
    Asks(String, String),
    TakesBack(String),
    /// It asks this of the tools of Hako, which the runner answers itself.
    AsksHako(String, Value),
    /// It got the answer to that.
    GotAnswer(String),
    /// The answer to [`settings_question`], which is for the runner alone: all
    /// settings are in it, keys too.
    Settings(Result<Vec<Unread>, String>),
    /// The answer to [`runs_question`] with this number, or that something was set,
    /// which is for the runner alone too.
    Runs(u64, Option<Runs>),
}

/// The words in a line of what it wrote. An answer comes in several, and all of them have
/// its ID.
#[derive(Debug, Default, PartialEq)]
pub struct Wrote {
    pub answer: Option<String>,
    pub text: String,
    /// Whether there is a part in it that Hako does not know ([`is_known`]).
    pub unknown: bool,
    /// Whether it uses a tool, and so is not the end of what it has to say.
    pub uses: bool,
    /// What it is to be told when the timer is over that it sets with this
    /// ([`Says::Wakes`]).
    pub timer: Option<String>,
}

/// What it runs with, and what the settings say of that.
#[derive(Debug, PartialEq)]
pub struct Runs {
    pub model: String,
    pub effort: Option<String>,
    pub in_settings: InSettings,
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct InSettings {
    model: Option<String>,
    env: Env,
    #[serde(rename = "modelSettings")]
    of_models: HashMap<String, OfModel>,
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Env {
    #[serde(rename = "ANTHROPIC_MODEL")]
    model: Option<String>,
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct OfModel {
    #[serde(rename = "effortLevel")]
    effort: Option<String>,
}

impl InSettings {
    /// The model that a new conversation would begin with.
    pub fn model(&self) -> &str {
        let chosen = self.env.model.as_ref().or(self.model.as_ref());
        chosen.map_or("default", String::as_str)
    }

    /// The effort that this model would begin with, unless it is what the model does
    /// by itself. An `effortLevel` for all models counts for the older ones alone.
    pub fn effort(&self, model: &str) -> Option<&str> {
        self.of_models.get(model)?.effort.as_deref()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Idle,
    Running,
    /// It waits for an answer of the user.
    RequiresAction,
}

#[derive(Debug, PartialEq)]
pub enum Answered {
    /// With this, which is the last of what it said.
    Done(String),
    /// Something went wrong that another answer may not run into.
    Failed(String),
    /// The answer came to its end, and yet Claude Code finds none in it. This is what it
    /// says of that.
    Empty(String),
    /// Every answer runs into this for now: the plan of the user is used up,
    /// nobody is signed in, or something else is with the account.
    Refused(String),
    /// The user stopped it.
    Stopped,
    /// A hook of the user stopped it, in the middle of what it did.
    Halted,
    /// It is not one of the model: what a command of Claude Code says, or a hook
    /// of the user that did not let it get to the model. With the IDs of what was said.
    Not(String, Vec<String>),
}

#[derive(Deserialize)]
struct Kind {
    r#type: String,
    #[serde(default)]
    subtype: Option<String>,
}

#[derive(Deserialize)]
struct Changed {
    state: State,
}

#[derive(Deserialize)]
struct Init {
    session_id: String,
    cwd: PathBuf,
}

#[derive(Deserialize)]
struct Written {
    #[serde(rename = "parent_tool_use_id", default)]
    by: Option<String>,
}

#[derive(Deserialize)]
struct Ending {
    is_error: bool,
    num_turns: u64,
    #[serde(default)]
    result: String,
    #[serde(default)]
    errors: Vec<String>,
    #[serde(default)]
    terminal_reason: Option<String>,
    #[serde(default)]
    stop_reason: Option<String>,
    #[serde(default)]
    queued_turn_count: u64,
    #[serde(default)]
    api_error: Option<String>,
    #[serde(default)]
    api_error_status: Option<u16>,
    /// What was said that it is the end of.
    #[serde(rename = "user_message_uuids", default)]
    said: Vec<String>,
}

/// What a hook held back. The documentation does not have it, the types of the Agent SDK
/// do.
#[derive(Deserialize)]
struct Held {
    uuid: String,
    #[serde(default)]
    written_at: Option<String>,
    content: String,
    #[serde(rename = "prompt_hook_notice")]
    notice: Place,
    /// Not of a command that the user typed.
    #[serde(rename = "prompt_submit_outcome", default)]
    outcome: Option<Outcome>,
}

/// Where the reason is in the content, in UTF-16. It ends with that when nothing is after
/// it.
#[derive(Deserialize)]
struct Place {
    reason_at: usize,
    #[serde(default)]
    reason_end: Option<usize>,
}

#[derive(Deserialize)]
struct Outcome {
    prompt_kept: bool,
    #[serde(default)]
    reason: String,
}

impl Held {
    fn notice(self) -> Notice {
        let Place {
            reason_at: at,
            reason_end: end,
        } = self.notice;
        let kept = self.outcome.as_ref().is_some_and(|is| is.prompt_kept);
        // It begins with the command of the hook there, and has none here.
        let why = self.outcome.map_or_else(
            || {
                let units = self.content.encode_utf16().skip(at);
                let units: Vec<_> = units
                    .take(end.map_or(usize::MAX, |end| end.saturating_sub(at)))
                    .collect();
                String::from_utf16_lossy(&units)
            },
            |outcome| outcome.reason,
        );
        let why = why.trim();
        Notice {
            id: self.uuid,
            at: self.written_at,
            kept,
            why: (!why.is_empty()).then(|| why.into()),
        }
    }
}

#[derive(Deserialize)]
struct Replayed {
    uuid: String,
    #[serde(rename = "isReplay", default)]
    is_replay: bool,
}

/// What came of `ScheduleWakeup`. No other tool says anything like it.
#[derive(Deserialize)]
struct Timer {
    tool_use_result: Scheduled,
}

#[derive(Deserialize)]
struct Scheduled {
    /// It is 0 when the timer was stopped.
    #[serde(rename = "scheduledFor")]
    scheduled_for: u64,
}

impl Timer {
    fn wakes(&self) -> Option<u64> {
        Some(self.tool_use_result.scheduled_for).filter(|at| *at > 0)
    }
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
struct Asked<T> {
    request_id: String,
    request: T,
}

#[derive(Deserialize)]
struct Request {
    subtype: String,
    #[serde(default)]
    tool_name: Option<String>,
    #[serde(default)]
    input: Value,
    /// What is for an MCP server, or what one asks, in its own words.
    #[serde(default)]
    message: Value,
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

#[derive(Deserialize)]
struct RunsAnswer {
    response: RunsResponse,
}

#[derive(Deserialize)]
struct RunsResponse {
    response: AllSettings,
}

#[derive(Deserialize)]
struct AllSettings {
    applied: Applied,
    #[serde(rename = "effective")]
    in_settings: InSettings,
}

#[derive(Deserialize)]
struct Applied {
    model: String,
    effort: Option<String>,
}

fn read<'a, T: Deserialize<'a>>(line: &'a str) -> Option<T> {
    serde_json::from_str(line).ok()
}

#[derive(Deserialize)]
struct Answering {
    message: OneAnswer,
}

#[derive(Deserialize)]
struct OneAnswer {
    #[serde(default)]
    id: Option<String>,
    content: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    #[serde(default)]
    r#type: String,
    /// One that Hako does not know can have anything here.
    #[serde(default)]
    text: Value,
    #[serde(default)]
    name: Value,
    #[serde(default)]
    input: Value,
}

/// Whether Hako knows this part of an answer: all there are in the types of the API
/// (`BetaContentBlock` of `@anthropic-ai/sdk`). It shows the first two. The others are no
/// words of the answer: what Claude thinks, what the tools that run at Anthropic do, and
/// notes such as that the conversation is shorter or that another model goes on.
pub fn is_known(part: &str) -> bool {
    matches!(
        part,
        "text"
            | "tool_use"
            | "thinking"
            | "redacted_thinking"
            | "server_tool_use"
            | "web_search_tool_result"
            | "web_fetch_tool_result"
            | "advisor_tool_result"
            | "code_execution_tool_result"
            | "bash_code_execution_tool_result"
            | "text_editor_code_execution_tool_result"
            | "tool_search_tool_result"
            | "mcp_tool_use"
            | "mcp_tool_result"
            | "mcp_tool_listing"
            | "container_upload"
            | "compaction"
            | "fallback"
    )
}

impl Part {
    fn is_unknown(&self) -> bool {
        !is_known(&self.r#type) || self.r#type == "text" && !self.text.is_string()
    }
}

/// The words in what it wrote.
fn wrote(line: &str) -> Wrote {
    let Some(Answering { message }) = read(&mend(line)) else {
        return Wrote {
            unknown: true,
            ..Wrote::default()
        };
    };
    let parts = message.content.iter();
    let texts = parts.filter(|part| part.r#type == "text");
    let texts: Vec<_> = texts.filter_map(|part| part.text.as_str()).collect();
    let uses = || {
        let parts = message.content.iter();
        parts.filter(|part| part.r#type == "tool_use")
    };
    Wrote {
        text: texts.join("\n\n"),
        unknown: message.content.iter().any(Part::is_unknown),
        uses: uses().next().is_some(),
        timer: uses()
            .filter(|part| part.name == "ScheduleWakeup")
            .find_map(|part| Some(part.input["prompt"].as_str()?.into())),
        answer: message.id,
    }
}

impl Ending {
    fn is_aborted(&self) -> bool {
        let why = self.terminal_reason.as_ref();
        why.is_some_and(|why| why.starts_with("aborted"))
    }

    fn makes_way(&self) -> bool {
        self.is_aborted() && self.queued_turn_count > 0
    }

    fn answered(self) -> Answered {
        if self.is_aborted() {
            return Answered::Stopped;
        }
        if self.terminal_reason.as_deref() == Some("hook_stopped") {
            return Answered::Halted;
        }
        let text = if self.result.is_empty() {
            self.errors.join("\n")
        } else {
            self.result
        };
        if self.num_turns == 0 {
            Answered::Not(text, self.said)
        } else if !self.is_error {
            Answered::Done(text)
        } else if matches!(self.api_error_status, Some(401..=403 | 429))
            || matches!(
                self.api_error.as_deref(),
                Some("usage_limit_reached" | "no_credential")
            )
        {
            Answered::Refused(text)
        } else if self.api_error_status.is_none() && self.stop_reason.as_deref() == Some("end_turn")
        {
            Answered::Empty(text)
        } else {
            Answered::Failed(text)
        }
    }
}

/// A line whose text can be read. Cut inside an emoji, a text has half of it,
/// which `serde_json` does not read.
fn mend(line: &str) -> Cow<'_, str> {
    let half = |at: &str| {
        at.strip_prefix("\\u")
            .and_then(|code| code.get(..4))
            .and_then(|code| u16::from_str_radix(code, 16).ok())
    };
    let mut mended = String::new();
    let mut taken = 0;
    let mut at = 0;
    while let Some(next) = line[at..].find('\\') {
        at += next;
        at += match half(&line[at..]) {
            Some(0xD800..=0xDBFF)
                if matches!(line.get(at + 6..).and_then(half), Some(0xDC00..=0xDFFF)) =>
            {
                12
            }
            Some(0xD800..=0xDFFF) => {
                mended.push_str(&line[taken..at]);
                mended.push('\u{FFFD}');
                taken = at + 6;
                6
            }
            // Of what else is escaped, no second character is part of one.
            _ => 1 + line[at + 1..].chars().next().map_or(0, char::len_utf8),
        };
    }
    if taken == 0 {
        return Cow::Borrowed(line);
    }
    mended.push_str(&line[taken..]);
    Cow::Owned(mended)
}

impl Says {
    pub fn read(line: &str) -> Option<Says> {
        let kind: Kind = read(line)?;
        match (kind.r#type.as_str(), kind.subtype.as_deref()) {
            ("system", Some("session_state_changed")) => {
                read::<Changed>(line).map(|is| Says::Is(is.state))
            }
            ("system", Some("init")) => read::<Init>(line).map(|is| Says::Has {
                session: is.session_id,
                folder: is.cwd,
            }),
            ("stream_event", _) => read::<Written>(line).map(|is| Says::Writes(is.by)),
            ("assistant", _) => read::<Written>(line).map(|is| Says::Wrote(is.by, wrote(line))),
            ("result", _) => read::<Ending>(&mend(line)).map(|is| match is.makes_way() {
                true => Says::MakesWay,
                false => Says::Answered(is.answered()),
            }),
            ("system", Some("background_tasks_changed")) => {
                read::<Tasks>(line).map(|are| Says::Background(!are.tasks.is_empty()))
            }
            ("system", Some("informational")) => {
                read::<Held>(&mend(line)).map(|held| Says::Hook(held.notice()))
            }
            ("user", _) => match read::<Replayed>(line) {
                Some(said) if said.is_replay => Some(Says::Began(said.uuid)),
                _ => read::<Timer>(line).map(|timer| Says::Wakes(timer.wakes())),
            },
            // What a person said comes back too, a moment later. Anything else
            // may not.
            ("command_lifecycle", _) => {
                read::<Lifecycle>(line).and_then(|is| match is.state.as_str() {
                    "started" => Some(Says::Began(is.command_uuid)),
                    "cancelled" => Some(Says::Dropped(is.command_uuid)),
                    "completed" => Some(Says::Done(is.command_uuid)),
                    _ => None,
                })
            }
            // The tools of Hako are the only ones it asks for in this way.
            ("control_request", _) => {
                let line = &mend(line);
                let is: Asked<Request> = read(line)?;
                if is.request.subtype != "mcp_message" {
                    let what = match is.request.tool_name {
                        Some(tool) => format!("{tool} {}", is.request.input),
                        None => is.request.message.as_str().unwrap_or_default().into(),
                    };
                    return Some(Says::Asks(is.request_id, what));
                }
                Some(Says::AsksHako(is.request_id, is.request.message))
            }
            ("control_cancel_request", _) => {
                read::<Question>(line).map(|is| Says::TakesBack(is.request_id))
            }
            ("control_response", _) => {
                // The answer to another question has other things in it.
                let id = answered(line)?;
                if let Some(number) = id.strip_prefix(RUNS) {
                    let number = number.strip_prefix('-')?.parse().ok()?;
                    return Some(Says::Runs(number, runs(line)));
                }
                if id != SETTINGS {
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

/// Whether a line answers a question with the no of the user, which also stops it.
/// Hako says no by itself to what it cannot ask, and that does not.
pub fn refuses(line: &str) -> bool {
    #[derive(Deserialize)]
    struct Answer {
        response: Response,
    }
    #[derive(Deserialize)]
    struct Response {
        response: Behavior,
    }
    #[derive(Deserialize)]
    struct Behavior {
        #[serde(default)]
        interrupt: bool,
    }
    read::<Answer>(line).is_some_and(|answer| answer.response.response.interrupt)
}

fn runs(line: &str) -> Option<Runs> {
    let AllSettings {
        applied: Applied { model, effort },
        in_settings,
    } = read::<RunsAnswer>(line)?.response.response;
    Some(Runs {
        model,
        effort,
        in_settings,
    })
}

/// A model to choose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    /// What it is called in the settings, such as `opus`. One is `default`.
    pub value: String,
    /// The same as `value` when Claude Code does not say.
    #[serde(rename(deserialize = "resolvedModel"), alias = "id", default)]
    pub id: String,
    #[serde(rename(deserialize = "displayName"), alias = "name")]
    pub name: String,
    #[serde(
        rename(deserialize = "supportedEffortLevels"),
        alias = "efforts",
        default
    )]
    pub efforts: Vec<String>,
}

/// The models that the answer to [`initialize`] has. The account of the user is in
/// it too, and stays there.
pub fn models(line: &str) -> Vec<Model> {
    #[derive(Deserialize)]
    struct Line {
        response: Response,
    }
    #[derive(Deserialize)]
    struct Response {
        response: Models,
    }
    #[derive(Deserialize)]
    struct Models {
        models: Vec<Model>,
    }
    let models = read::<Line>(line).map(|line| line.response.response.models);
    let mut models = models.unwrap_or_default();
    for model in models.iter_mut().filter(|model| model.id.is_empty()) {
        model.id.clone_from(&model.value);
    }
    models
}

/// A command or a skill that the user can start a text with, after a `/`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Command {
    pub name: String,
    pub aliases: Vec<String>,
    /// Whether it comes with Claude Code, and is not one of the user.
    pub builtin: bool,
    /// What Claude reads of it.
    pub description: String,
    /// Shorter, for a person. Only some that come with Claude Code have one.
    pub menu_description: Option<String>,
    /// Where it is from, such as ` (project)`, which the description ends with.
    pub description_ending: Option<String>,
    /// What to write after it, such as `[name]`. Empty when there is nothing to say.
    pub argument_hint: String,
}

/// The time of the timer that it goes on for ([`Says::Wakes`]), when this line says that it
/// begins with that. It says nothing when the timer went with the Claude Code before.
pub fn woke(line: &str) -> Option<u64> {
    #[derive(Deserialize)]
    struct Woke {
        wakeup_source: String,
        scheduled_for: u64,
    }
    let woke = read::<Woke>(line)?;
    (woke.wakeup_source == "loop_wakeup").then_some(woke.scheduled_for)
}

/// All commands there are, when a line has them: the answer to [`initialize`] does,
/// and Claude Code says so again when they change.
pub fn commands(line: &str) -> Option<Vec<Command>> {
    #[derive(Deserialize)]
    struct Answer {
        response: Response,
    }
    #[derive(Deserialize)]
    struct Response {
        response: Commands,
    }
    #[derive(Deserialize)]
    struct Commands {
        commands: Vec<Command>,
    }
    let kind: Kind = read(line)?;
    let commands = match (kind.r#type.as_str(), kind.subtype.as_deref()) {
        ("control_response", _) => read::<Answer>(line)?.response.response,
        ("system", Some("commands_changed")) => read(line)?,
        _ => return None,
    };
    Some(commands.commands)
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

/// The conversation that a line of Claude Code is of, by its ID there.
pub fn session(line: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Of {
        session_id: String,
    }
    read::<Of>(line).map(|of| of.session_id)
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

/// What a line has the user say, in words. What is no text in it is left out.
pub fn words(line: &str) -> String {
    #[derive(Deserialize)]
    struct Said {
        message: Content,
    }
    #[derive(Deserialize)]
    struct Content {
        content: Value,
    }
    match read::<Said>(line).map(|said| said.message.content) {
        Some(Value::String(text)) => text,
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}
