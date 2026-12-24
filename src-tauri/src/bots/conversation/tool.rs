//! The tools that Claude uses: what the window says of each, and what comes out.

use std::collections::HashMap;

use serde::Deserialize;

use super::line::{self, Block, Content, Line, Text};

#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    Run {
        command: String,
    },
    /// Also makes files.
    Edit {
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Done,
    Failed,
    /// It never ran, as the user said no to it, or said something else.
    Refused,
    /// The user stopped it, or Claude Code ended in the middle of it.
    Stopped,
}

/// What came out of a tool.
#[derive(Clone, Debug, PartialEq)]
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
#[derive(Clone, Debug, PartialEq, Deserialize)]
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

#[derive(Deserialize)]
struct Input {
    command: Option<Text>,
    file_path: Option<Text>,
    notebook_path: Option<Text>,
    pattern: Option<Text>,
    query: Option<Text>,
    url: Option<Text>,
}

/// The tool of a `tool_use`.
pub fn tool(name: &str, call: &Block) -> Tool {
    let known = line::read::<Input>(&call.input).and_then(|input| {
        Some(match name {
            "Bash" => Tool::Run {
                command: input.command?.0,
            },
            "Edit" | "Write" => Tool::Edit {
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
    known.unwrap_or_else(|| Tool::Other { name: name.into() })
}

/// How the tool of a `tool_result` in `line` went.
pub fn outcome(line: &Line, result: &Block) -> Outcome {
    // Said while it works, or kept.
    let meta = line.tool_result_meta.iter().flatten();
    let meta = meta
        .into_iter()
        .find(|meta| Some(&meta.id) == result.tool_use_id.as_ref());
    let kind = meta
        .and_then(|meta| meta.non_execution_kind.as_deref())
        .or(line.denial.as_deref());
    let ended = meta
        .and_then(|meta| meta.call_ended.as_deref())
        .or(line.ended.as_deref());
    let decision = meta
        .and_then(|meta| meta.permission_decision.as_ref())
        .or(line.decision.as_ref())
        .and_then(|decision| decision.source.as_deref());

    if kind == Some("interrupted") || ended == Some("stopped_during_run") {
        Outcome::Stopped
    } else if kind == Some("user-rejected") || decision == Some("user_reject") {
        Outcome::Refused
    } else if result.is_error {
        Outcome::Failed
    } else {
        Outcome::Done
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
    // What Claude is told then says nothing to the user.
    if matches!(outcome, Outcome::Refused | Outcome::Stopped) || matches!(tool, Tool::Read { .. }) {
        return None;
    }
    if matches!(tool, Tool::Edit { .. })
        && let Some(edited) = line::read::<Edited>(&line.tool_use_result)
    {
        return Some(changes(edited));
    }
    if matches!(tool, Tool::Run { .. })
        && let Some(ran) = line::read::<Ran>(&line.tool_use_result)
    {
        // Claude is told in English that there was none.
        if ran.stdout.0.is_empty() && ran.stderr.0.is_empty() && ran.background_task_id.is_none() {
            return Some(Output::Text(String::new()));
        }
        // Claude gets the start of a long one alone, and where the rest is.
        if ran.persisted_output_path.is_some() {
            return Some(Output::Text(plain(&ran.stdout.0)));
        }
    }
    let text = result.content.as_ref().map(Content::text);
    Some(Output::Text(plain(&text.unwrap_or_default())))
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

/// The answer to each of `questions`, or nothing when they were not answered.
pub fn answers(questions: &[String], line: &Line, result: &Block) -> Option<Vec<String>> {
    #[derive(Deserialize)]
    struct Answered {
        answers: HashMap<Text, Text>,
    }
    let Answered { answers } = line::read(&line.tool_use_result).filter(|_| !result.is_error)?;
    (!answers.is_empty()).then(|| {
        questions
            .iter()
            .map(|question| answers.get(&Text(question.clone())))
            .map(|answer| answer.map(|text| text.0.clone()).unwrap_or_default())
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
}
