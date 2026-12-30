//! The tools that Claude uses: what the window says of each, and what comes out.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::super::notes;
use super::line::{self, Block, Content, Decision, Line, Text, Texts};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Tool {
    Run {
        command: String,
    },
    Edit {
        path: String,
    },
    /// The whole file, which can be new.
    Write {
        path: String,
    },
    /// An edit or a whole file, in what the Bot notes down ([`notes`]).
    Note {
        path: String,
    },
    /// An edit or a whole file, in what Claude Code remembers.
    Memory {
        path: String,
    },
    Read {
        path: String,
    },
    Search {
        pattern: String,
    },
    SearchWeb {
        query: String,
    },
    Fetch {
        url: String,
    },
    Other {
        name: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Done,
    Failed,
    /// The user said no to it, or said something else.
    Refused,
    /// The user stopped it, or Claude Code ended in the middle of it.
    Stopped,
    /// It was next when Claude was stopped, and never ran.
    NotRun,
}

/// What came out of a tool.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Output {
    Text(String),
    /// What an edit changed.
    Changes {
        /// Whether it made the file.
        created: bool,
        hunks: Vec<Hunk>,
    },
}

impl Output {
    /// Whether it is a new file.
    pub fn created(&self) -> bool {
        matches!(self, Output::Changes { created: true, .. })
    }

    /// Whether there is something to show. There is none of an empty file.
    pub fn shows(&self) -> bool {
        !matches!(self, Output::Changes { hunks, .. } if hunks.is_empty())
    }

    /// The lines that start with `sign`, of what an edit changed.
    pub fn count(&self, sign: char) -> usize {
        match self {
            Output::Text(_) => 0,
            Output::Changes { hunks, .. } => hunks
                .iter()
                .flat_map(|hunk| &hunk.lines)
                .filter(|line| line.0.starts_with(sign))
                .count(),
        }
    }
}

/// Lines of a file that changed, with some around them.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    /// The numbers of its first line, before and after.
    pub old_start: u32,
    pub new_start: u32,
    /// Each starts with `+`, `-` or a space, or with `\` when it is no line but
    /// says that the file ends without a line break.
    pub lines: Vec<Text>,
}

/// The tool that asks the user.
pub const QUESTION: &str = "AskUserQuestion";

/// The tool that shows the user a plan, and asks whether to go ahead with it.
pub const PLAN: &str = "ExitPlanMode";

/// Whether nothing is said of a `tool_use`: the window shows the workers and the plans
/// in ways of their own, and what is done with the Bots.
pub fn is_quiet(name: &str, call: &Block) -> bool {
    let is_plan = |path: &str| of_claude_code(path).is_some_and(|path| path.starts_with("plans"));
    hako_runner::is_tool(name)
        || name == "EnterPlanMode"
        || matches!(tool(name, call, None), Tool::Edit { path } | Tool::Write { path } if is_plan(&path))
}

/// Where `path` is in the folder that Claude Code has for itself.
fn of_claude_code(path: &str) -> Option<PathBuf> {
    let folder = std::env::home_dir()?.join(".claude");
    let path = without_tilde(path);
    Some(path.strip_prefix(folder).ok()?.to_path_buf())
}

/// Claude can write a path with a `~`, which Claude Code takes too.
fn without_tilde(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::home_dir()) {
        (Some(path), Some(home)) => home.join(path),
        _ => path.into(),
    }
}

/// Whether the file is part of what is remembered in some folder
/// (`projects/<folder>/memory/`): of a repository that a worker works in, or of a Bot, which
/// had that before it had notes.
fn is_memory(path: &str) -> bool {
    of_claude_code(path).is_some_and(|path| {
        let mut parts = path.components().map(Component::as_os_str);
        parts.next().is_some_and(|part| part == "projects")
            && parts.nth(1).is_some_and(|part| part == "memory")
            && parts.next().is_some()
    })
}

#[derive(Deserialize)]
struct Input {
    command: Option<Text>,
    file_path: Option<Text>,
    notebook_path: Option<Text>,
    pattern: Option<Text>,
    query: Option<Text>,
    url: Option<Text>,
}

/// What a `tool_use` has done with a worker or a Bot, if it is for that.
pub fn of_hako(name: &str, call: &Block) -> Option<hako_runner::Tool> {
    hako_runner::tool(name, call.input.as_deref()?.get())
}

/// What is kept for Hako of what the Bot did with a Bot, with the answer of the tool. That is
/// in one place while Claude Code works, and in another in what it keeps.
pub fn kept<T: DeserializeOwned>(line: &Line) -> Option<T> {
    #[derive(Deserialize)]
    struct Given {
        _meta: HashMap<String, Box<RawValue>>,
    }
    let given = [&line.mcp_meta, &line.tool_use_result];
    let mut given = given.into_iter().filter_map(line::read::<Given>);
    let did = given.find_map(|mut given| given._meta.remove(hako_runner::META))?;
    serde_json::from_str(did.get()).ok()
}

/// The tool of a `tool_use`. `folder` is the one that the Bot works in, if it is one that
/// uses it.
pub fn tool(name: &str, call: &Block, folder: Option<&Path>) -> Tool {
    let is_note =
        |path: &str| folder.is_some_and(|folder| notes::is_note(folder, &without_tilde(path)));
    let known = line::read::<Input>(&call.input).and_then(|input| {
        Some(match name {
            "Bash" => Tool::Run {
                command: input.command?.0,
            },
            "Edit" => Tool::Edit {
                path: input.file_path?.0,
            },
            "Write" => Tool::Write {
                path: input.file_path?.0,
            },
            "NotebookEdit" => Tool::Edit {
                path: input.notebook_path?.0,
            },
            "Read" => Tool::Read {
                path: input.file_path?.0,
            },
            "Grep" | "Glob" => Tool::Search {
                pattern: input.pattern?.0,
            },
            "WebSearch" => Tool::SearchWeb {
                query: input.query?.0,
            },
            "WebFetch" => Tool::Fetch { url: input.url?.0 },
            _ => return None,
        })
    });
    match known {
        Some(Tool::Edit { path } | Tool::Write { path }) if is_note(&path) => Tool::Note { path },
        Some(Tool::Edit { path } | Tool::Write { path }) if is_memory(&path) => {
            Tool::Memory { path }
        }
        Some(tool) => tool,
        None => Tool::Other { name: title(name) },
    }
}

/// What a tool is called. One of an MCP server is `mcp__<server>__<tool>` for Claude Code.
pub fn title(name: &str) -> String {
    let of_server = name.strip_prefix("mcp__");
    match of_server.and_then(|name| name.split_once("__")) {
        Some((server, tool)) => format!("{server}: {tool}"),
        None => name.into(),
    }
}

/// What a line says of how a tool ended, which is in another place while Claude
/// Code works than in what it keeps.
struct Ending<'a> {
    kind: Option<&'a str>,
    ended: Option<&'a str>,
    decision: Option<&'a Decision>,
    for_claude: &'a [Text],
}

impl<'a> Ending<'a> {
    fn new(line: &'a Line, result: &Block) -> Ending<'a> {
        let id = result.tool_use_id.as_ref();
        let mut metas = line.tool_result_meta.iter().flatten();
        match metas.find(|meta| Some(&meta.id) == id) {
            Some(meta) => Ending {
                kind: meta.non_execution_kind.as_deref(),
                ended: meta.call_ended.as_deref(),
                decision: meta.permission_decision.as_ref(),
                for_claude: meta.for_claude.as_deref().unwrap_or_default(),
            },
            None => Ending {
                kind: line.denial.as_deref(),
                ended: line.ended.as_deref(),
                decision: line.decision.as_ref(),
                for_claude: line.for_claude.as_deref().unwrap_or_default(),
            },
        }
    }
}

/// What Claude is told of a command that Claude Code ended with itself. Nothing
/// else says that it did not fail.
const CUT_OFF: &str = "This command was cut off: it was killed while Claude Code was shutting down";

/// How the tool of a `tool_result` in `line` went.
pub fn outcome(line: &Line, result: &Block) -> Outcome {
    let ending = Ending::new(line, result);
    let refused = ending
        .decision
        .is_some_and(|decision| decision.source.as_deref() == Some("user_reject"));
    match (ending.ended, ending.kind) {
        (Some("stopped_before_run"), _) => Outcome::NotRun,
        (Some("stopped_during_run"), _) | (_, Some("interrupted")) => Outcome::Stopped,
        (_, Some("user-rejected")) => Outcome::Refused,
        _ if refused => Outcome::Refused,
        _ if !result.is_error => Outcome::Done,
        _ if ending
            .for_claude
            .iter()
            .any(|text| text.0.contains(CUT_OFF)) =>
        {
            Outcome::Stopped
        }
        _ => Outcome::Failed,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ran {
    stdout: Text,
    stderr: Text,
    background_task_id: Option<String>,
    persisted_output_path: Option<Text>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edited {
    r#type: Option<String>,
    content: Option<Text>,
    structured_patch: Vec<Hunk>,
}

/// What came out of `tool`, unless there is nothing to show of it.
pub fn output(tool: &Tool, outcome: Outcome, line: &Line, result: &Block) -> Option<Output> {
    // What Claude is told of these says nothing to the user.
    if !matches!(outcome, Outcome::Done | Outcome::Failed) || matches!(tool, Tool::Read { .. }) {
        return None;
    }
    if matches!(
        tool,
        Tool::Edit { .. } | Tool::Write { .. } | Tool::Note { .. } | Tool::Memory { .. }
    ) && outcome == Outcome::Done
    {
        // Claude Code does not say what changed in a notebook, or when it is a lot.
        return line::read::<Edited>(&line.tool_use_result)
            .map(changes)
            .filter(|output| output.created() || output.shows());
    }
    if matches!(tool, Tool::Run { .. })
        && let Some(ran) = line::read::<Ran>(&line.tool_use_result)
    {
        // Claude is told in English that there was none.
        if ran.stdout.0.is_empty() && ran.stderr.0.is_empty() && ran.background_task_id.is_none() {
            return Some(Output::Text(String::new()));
        }
        // There is more of a long one here than Claude gets.
        if ran.persisted_output_path.is_some() {
            return Some(Output::Text(plain(&ran.stdout.0)));
        }
    }
    let mut text = match &result.content {
        Some(Content::Text(text)) => text.clone(),
        Some(Content::Blocks(blocks)) => {
            let texts = blocks.iter().filter_map(|block| block.text.as_ref());
            let texts: Vec<_> = texts.map(|text| text.0.as_str()).collect();
            // Pictures alone.
            if texts.is_empty() && !blocks.is_empty() {
                return None;
            }
            texts.join("\n")
        }
        None => String::new(),
    };
    for part in Ending::new(line, result).for_claude {
        text = text.replace(&part.0, "");
    }
    let text = if outcome == Outcome::Failed {
        inside(&text, "tool_use_error").unwrap_or(&text)
    } else {
        start_of_long(&text).unwrap_or(&text)
    };
    Some(Output::Text(plain(text)))
}

/// What is in the tag `tag`, when `text` is that alone.
fn inside<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    text.strip_prefix(&format!("<{tag}>"))?
        .strip_suffix(&format!("</{tag}>"))
}

/// Of a long output Claude gets the start, and is told where the rest is.
fn start_of_long(text: &str) -> Option<&str> {
    let (_, start) = inside(text, "persisted-output")?.split_once("\n\nPreview (")?;
    let (_, start) = start.split_once(":\n")?;
    Some(start.trim_end().trim_end_matches("\n..."))
}

fn changes(edited: Edited) -> Output {
    let created = edited.r#type.as_deref() == Some("create");
    let hunks = match edited.content {
        // A new file comes without what changed, as all of it did.
        Some(Text(content)) if created && !content.is_empty() => vec![Hunk {
            old_start: 0,
            new_start: 1,
            lines: content
                .lines()
                .map(|line| Text(format!("+{line}")))
                .collect(),
        }],
        _ => edited.structured_patch,
    };
    Output::Changes { created, hunks }
}

/// `text` without the colors and moves of a terminal.
fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text.chars();
    while let Some(char) = rest.next() {
        if char != '\u{1b}' {
            plain.push(char);
            continue;
        }
        match rest.next() {
            // Numbers, and the letter of what to do.
            Some('[') => {
                rest.find(|char| matches!(char, '@'..='~'));
            }
            // A title or a link, up to a bell or ESC \.
            Some(']') => {
                if rest.find(|char| matches!(char, '\u{7}' | '\u{1b}')) == Some('\u{1b}') {
                    rest.next();
                }
            }
            // The set of characters.
            Some('(' | ')') => {
                rest.next();
            }
            _ => {}
        }
    }
    plain
}

#[derive(Deserialize)]
struct Asked {
    questions: Vec<Question>,
}

#[derive(Deserialize)]
struct Question {
    question: Text,
}

/// The questions of a `tool_use` of [`QUESTION`].
pub fn questions(call: &Block) -> Vec<String> {
    line::read::<Asked>(&call.input)
        .into_iter()
        .flat_map(|asked| asked.questions)
        .map(|question| question.question.0)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanReply {
    Approved,
    /// The user said something in the place of an answer.
    Replied,
    Stopped,
    /// Nobody was asked, as Claude was not to go ahead with one.
    Failed,
}

/// The plan of a `tool_use` of [`PLAN`].
pub fn plan(call: &Block) -> String {
    #[derive(Deserialize)]
    struct Input {
        plan: Text,
    }
    line::read::<Input>(&call.input).map_or(String::new(), |input| input.plan.0)
}

pub fn plan_reply(line: &Line, result: &Block) -> PlanReply {
    let is_stop = Ending::new(line, result).kind == Some("user-rejected");
    match outcome(line, result) {
        Outcome::Done => PlanReply::Approved,
        Outcome::Refused if !is_stop => PlanReply::Replied,
        Outcome::Failed => PlanReply::Failed,
        _ => PlanReply::Stopped,
    }
}

/// The answers to each of `questions`, which are several where more than one
/// option can be chosen. Nothing when they were not answered.
pub fn answers(questions: &[String], line: &Line, result: &Block) -> Option<Vec<Vec<String>>> {
    #[derive(Deserialize)]
    struct Answered {
        answers: HashMap<Text, Texts>,
    }
    let Answered { answers } = line::read(&line.tool_use_result).filter(|_| !result.is_error)?;
    (!answers.is_empty()).then(|| {
        questions
            .iter()
            .map(|question| answers.get(&Text(question.clone())))
            .map(|answer| answer.map(|texts| texts.0.clone()).unwrap_or_default())
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_what_only_a_terminal_understands() {
        for (text, shown) in [
            ("\u{1b}[31mred\u{1b}[0m\nerr", "red\nerr"),
            ("\u{1b}[1;38;5;9mx\u{1b}[K", "x"),
            (
                "\u{1b}]8;;https://a.example\u{1b}\\link\u{1b}]8;;\u{1b}\\",
                "link",
            ),
            ("\u{1b}]0;title\u{7}after", "after"),
            ("\u{1b}(Bx\u{1b}", "x"),
            ("[31m", "[31m"),
        ] {
            assert_eq!(plain(text), shown);
        }
    }

    #[test]
    fn leaves_out_what_claude_code_says_around_a_long_output() {
        let long = "<persisted-output>\nOutput too large (426.3KB). Full output saved to: \
                    /a.txt\n\nPreview (first 2KB):\n1: a\n2: b\n...\n</persisted-output>";
        assert_eq!(start_of_long(long), Some("1: a\n2: b"));
        assert_eq!(start_of_long(&format!("a\n{long}")), None);
    }
}
