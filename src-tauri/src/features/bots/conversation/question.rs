//! What Claude Code asks the user before it goes on, and the answers that it takes.
//! It waits for one for as long as it takes. The answers are the ones of the Agent
//! SDK, and `talks/real.rs` has the real Claude Code take them.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use super::diff::whole;
use super::form::{self, Asked, Done, Field, Page, Unknown, Wants};
use super::line::Text;
use super::tool::{PLAN, QUESTION, title};
use crate::features::bots::asked::{Became, OfServer};
use crate::features::bots::schedules::Schedule;
use crate::features::bots::{bot, words};

/// It asks whether it may use a tool, or what the user wants.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    /// The ID of the item that it is about.
    pub item: Option<String>,
    #[serde(skip)]
    pub about: About,
    /// All that it asks, in one sentence.
    pub sentence: String,
    /// What Claude says that it is for, on one line.
    pub description: Option<String>,
    /// All that the user says yes or no to.
    pub shown: Shown,
    /// What the user filled in so far, as the page has it. It is gone with the question.
    pub filled: Option<Value>,
    /// What Claude Code wants back with a yes to a tool.
    #[serde(skip)]
    input: Option<Box<RawValue>>,
}

/// What the user did with a question before they answered it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SoFar {
    /// Its ID.
    pub question: String,
    filled: Option<Value>,
    opened: bool,
}

impl PartialEq for Question {
    fn eq(&self, other: &Question) -> bool {
        self.id == other.id && self.shown == other.shown
    }
}

/// What it wants to do.
#[derive(Clone, Debug, PartialEq)]
pub enum About {
    Run,
    Edit,
    /// To go ahead with a plan.
    Plan,
    /// To make a Bot with this name.
    MakeBot(String),
    /// To change the Bot with this name.
    ChangeBot(String),
    /// To give the Bot with this name another one, and to change nothing else.
    RenameBot(String),
    /// To send something to the Bot with this name.
    MessageBot(String),
    /// To make a schedule with this name.
    MakeSchedule(String),
    /// To change the schedule with this name.
    ChangeSchedule(String),
    /// To use the tool with this name.
    Use(String),
    /// To know this, and maybe more.
    Ask(String),
    /// An MCP server asks this while a tool of it runs, and wants something for it.
    OfServer {
        server: String,
        message: String,
        wants: Wanted,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Wanted {
    Answer,
    /// Only a yes or a no.
    Confirmation,
    /// To have a page opened.
    Visit,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Shown {
    Code {
        text: String,
    },
    /// Lines of a file or of what a Bot is to do, each with a `-`, a `+` or a space before
    /// it.
    Change {
        path: Option<String>,
        /// The name that a Bot has, and the one it is to get.
        renamed: Option<(String, String)>,
        lines: Vec<String>,
    },
    /// In Markdown.
    Plan {
        text: String,
    },
    /// To another Bot, as it is.
    Message {
        text: String,
    },
    /// All of a schedule as it is to be.
    Schedule {
        /// The name that it has, and the one it is to get.
        renamed: Option<(String, String)>,
        /// In words.
        when: String,
        /// What the Bot is to do then.
        text: String,
    },
    Choices {
        questions: Vec<Choice>,
    },
    /// What an MCP server wants to know. With no fields, only whether it may go on.
    Form {
        server: String,
        fields: Vec<Field>,
    },
    /// The page that an MCP server wants the user to open.
    Link {
        server: String,
        page: Page,
        /// Whether the user had it opened, and is to say when they are done there.
        opened: bool,
    },
}

/// What the user can choose from, or answer in other words.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Choice {
    pub question: Text,
    /// Whether more than one can be chosen.
    #[serde(default, alias = "multiSelect")]
    pub several: bool,
    pub options: Vec<Choosable>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Choosable {
    pub label: Text,
    pub description: Option<Text>,
}

/// What the user does with a question.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Answer {
    Yes,
    /// For each of the choices, what was chosen and written.
    Chosen(Vec<Vec<String>>),
    /// The value of each field, by its key, for the ones that have one.
    Filled(Map<String, Value>),
    /// Claude stops, and waits for what the user says next. To an MCP server it is only a
    /// no: the server and Claude decide how to go on.
    No,
    /// The user says something in the place of an answer, which comes after it.
    Reply,
}

#[derive(Deserialize)]
struct Line {
    request: Request,
}

#[derive(Default, Deserialize)]
struct Request {
    subtype: String,
    tool_name: Option<String>,
    tool_use_id: Option<String>,
    input: Option<Box<RawValue>>,
}

#[derive(Default, Deserialize)]
struct Input {
    command: Option<Text>,
    description: Option<Text>,
    file_path: Option<Text>,
    old_string: Option<Text>,
    #[serde(alias = "content")]
    new_string: Option<Text>,
    plan: Option<Text>,
    questions: Option<Vec<Choice>>,
}

/// What is not asked.
#[derive(Debug)]
pub struct Unasked {
    /// The answer to it.
    pub line: String,
    /// What the conversation says of it, if anything.
    pub what: Option<(String, OfServer)>,
}

/// What there is of what it wants to change.
pub struct Known<'a> {
    /// The name of the Bot with an ID, and what it is to do.
    pub bot: &'a dyn Fn(&str) -> Option<(String, String)>,
    /// Its own schedule with an ID.
    pub schedule: &'a dyn Fn(&str) -> Option<Schedule>,
}

impl Question {
    /// Reads the `control_request` with this ID. When it is none for the user, this is
    /// the line to answer it with, as Claude Code waits for that one too.
    pub fn read(id: String, line: &str, there: &Known) -> Result<Question, Box<Unasked>> {
        let Request {
            subtype,
            tool_name,
            tool_use_id: item,
            input,
        } = serde_json::from_str::<Line>(line)
            .map_or_else(|_| Request::default(), |line| line.request);
        match (subtype.as_str(), tool_name, input) {
            ("can_use_tool", Some(tool), Some(input)) => {
                Ok(Question::new(id, item, tool, input, there))
            }
            ("elicitation", ..) => match form::read(line) {
                Ok(asked) => Ok(Question::of_server(id, asked)),
                Err(Unknown { why, who }) => {
                    log::info!("cannot show what an MCP server asks, for {why}");
                    Err(Box::new(Unasked {
                        line: response(&id, json!({ "action": "cancel" })),
                        what: who.map(|(server, message)| {
                            let what = OfServer {
                                server,
                                message,
                                wanted: Wanted::Answer,
                                became: Became::Unknown,
                            };
                            (id, what)
                        }),
                    }))
                }
            },
            _ => Err(Box::new(Unasked {
                what: None,
                line: json!({
                    "type": "control_response",
                    "response": {
                        "subtype": "error",
                        "request_id": id,
                        "error": "Hako does not know this.",
                    },
                })
                .to_string(),
            })),
        }
    }

    fn new(
        id: String,
        item: Option<String>,
        tool: String,
        input: Box<RawValue>,
        there: &Known,
    ) -> Question {
        let known: Input = serde_json::from_str(input.get()).unwrap_or_default();
        let (about, shown) = match (tool.as_str(), known.command, known.file_path, known.plan) {
            ("Bash", Some(Text(text)), ..) => (About::Run, Shown::Code { text }),
            ("Edit" | "Write", _, Some(Text(path)), _) => {
                let text = |text: Option<Text>| text.unwrap_or_default().0;
                let lines = whole(&text(known.old_string), &text(known.new_string));
                let path = Some(path);
                let renamed = None;
                (
                    About::Edit,
                    Shown::Change {
                        path,
                        renamed,
                        lines,
                    },
                )
            }
            (PLAN, .., Some(Text(text))) => (About::Plan, Shown::Plan { text }),
            (QUESTION, ..) if let Some([first, ..]) = known.questions.as_deref() => {
                let about = About::Ask(first.question.0.clone());
                let questions = known.questions.unwrap_or_default();
                (about, Shown::Choices { questions })
            }
            // Its cells can also go, and move.
            ("NotebookEdit", ..) => (About::Edit, all_of(&input)),
            _ => of_hako(&tool, &input, there)
                .unwrap_or_else(|| (About::Use(title(&tool)), all_of(&input))),
        };
        // Another tool can have something else by this name.
        let description = known.description.filter(|_| about == About::Run);
        let description = description.map(|Text(text)| {
            let words: Vec<_> = text.split_whitespace().collect();
            words.join(" ")
        });
        Question {
            id,
            item,
            sentence: words::sentence(&about),
            about,
            description: description.filter(|text| !text.is_empty()),
            shown,
            filled: None,
            input: Some(input),
        }
    }

    fn of_server(id: String, asked: Asked) -> Question {
        let Asked {
            server,
            message,
            wants,
        } = asked;
        let wanted = match &wants {
            Wants::Form(fields) if fields.is_empty() => Wanted::Confirmation,
            Wants::Form(_) => Wanted::Answer,
            Wants::Link(_) => Wanted::Visit,
        };
        let about = About::OfServer {
            server: server.clone(),
            message,
            wants: wanted,
        };
        Question {
            id,
            // It does not say which tool.
            item: None,
            sentence: words::sentence(&about),
            about,
            description: None,
            shown: match wants {
                Wants::Form(fields) => Shown::Form { server, fields },
                Wants::Link(page) => Shown::Link {
                    server,
                    page,
                    opened: false,
                },
            },
            filled: None,
            input: None,
        }
    }

    /// Whether Claude stops at this answer.
    pub fn is_stopped_by(&self, answer: &Answer) -> bool {
        *answer == Answer::No && self.input.is_some()
    }

    /// What there is to say of it once it was answered so. None when it is of no server:
    /// Claude Code keeps what became of the others.
    pub fn answered(&self, answer: &Answer) -> Option<OfServer> {
        self.became(match (answer, &self.shown) {
            (Answer::Filled(content), Shown::Form { fields, .. }) => {
                Became::Answered(form::given(fields, content))
            }
            (Answer::Yes, Shown::Link { page, .. }) => Became::Opened(page.host.clone()),
            (Answer::Yes, _) => Became::Accepted,
            (Answer::No, _) => Became::Declined,
            _ => Became::Skipped,
        })
    }

    pub fn became(&self, became: Became) -> Option<OfServer> {
        let About::OfServer {
            server,
            message,
            wants,
        } = &self.about
        else {
            return None;
        };
        Some(OfServer {
            server: server.clone(),
            message: message.clone(),
            wanted: *wants,
            became,
        })
    }

    /// The page that it wants the user to open, and whether they had it opened.
    pub fn page(&self) -> Option<(&Page, bool)> {
        match &self.shown {
            Shown::Link { page, opened, .. } => Some((page, *opened)),
            _ => None,
        }
    }

    pub fn is_of_server(&self) -> bool {
        matches!(self.about, About::OfServer { .. })
    }

    /// Whether it is the page that the user is `done` with.
    pub fn is_done(&self, done: &Done) -> bool {
        let page = self.page().and_then(|(page, _)| page.id.as_ref());
        let About::OfServer { server, .. } = &self.about else {
            return false;
        };
        page == Some(&done.id) && *server == done.server
    }

    /// What the user did with it so far, for the next Hako, which has the rest from the line
    /// of Claude Code.
    pub fn so_far(&self) -> SoFar {
        SoFar {
            question: self.id.clone(),
            filled: self.filled.clone(),
            opened: self.page().is_some_and(|(_, opened)| opened),
        }
    }

    pub fn has(&mut self, so_far: SoFar) {
        self.filled = so_far.filled;
        if so_far.opened {
            self.was_opened();
        }
    }

    pub fn was_opened(&mut self) {
        if let Shown::Link { opened, .. } = &mut self.shown {
            *opened = true;
        }
    }

    /// The line for when the user stops all of it.
    pub fn stop(&self) -> String {
        match self.input {
            Some(_) => self.answer(&Answer::No),
            // Nobody said no to the server.
            None => self.answer(&Answer::Reply),
        }
    }

    /// The line that gives Claude Code this answer.
    pub fn answer(&self, answer: &Answer) -> String {
        let Some(input) = &self.input else {
            return response(&self.id, self.to_server(answer));
        };
        match answer {
            Answer::Chosen(chosen) => self.choose(chosen, json!({})),
            Answer::Reply if let Shown::Choices { questions } = &self.shown => {
                // What the user said is told as that, and not as a no.
                let replied = json!({ "unanswered": "replied_in_chat" });
                let notes = questions
                    .iter()
                    .map(|choice| (choice.question.0.clone(), replied.clone()));
                self.choose(&[], notes.collect())
            }
            Answer::Yes => format!(
                r#"{{"type":"control_response","response":{{"subtype":"success","request_id":{},"response":{{"behavior":"allow","updatedInput":{}}}}}}}"#,
                json!(self.id),
                input
            ),
            Answer::Filled(_) => refusal(&self.id),
            // Claude Code has words of its own for Claude, and these are not used.
            Answer::No => response(
                &self.id,
                json!({ "behavior": "deny", "message": "The user said no.", "interrupt": true }),
            ),
            Answer::Reply => {
                let message = "This was not done. The user sent a message instead of answering. \
                               Follow it.";
                response(&self.id, json!({ "behavior": "deny", "message": message }))
            }
        }
    }

    /// What an MCP server gets. A no is an answer, and it may do without; a cancel is none.
    fn to_server(&self, answer: &Answer) -> Value {
        match (answer, &self.shown) {
            (Answer::Yes, Shown::Link { .. }) => json!({ "action": "accept" }),
            (Answer::Yes, _) => json!({ "action": "accept", "content": {} }),
            (Answer::Filled(content), _) => json!({ "action": "accept", "content": content }),
            (Answer::No, _) => json!({ "action": "decline" }),
            (Answer::Reply | Answer::Chosen(_), _) => json!({ "action": "cancel" }),
        }
    }

    /// The line that says what was chosen for each question, and more about them.
    fn choose(&self, chosen: &[Vec<String>], annotations: Value) -> String {
        let (Shown::Choices { questions }, Some(input)) = (&self.shown, &self.input) else {
            return refusal(&self.id);
        };
        let answers = questions.iter().zip(chosen).map(|(choice, chosen)| {
            let answer = if choice.several {
                json!(chosen)
            } else {
                json!(chosen.join("\n"))
            };
            (choice.question.0.clone(), answer)
        });
        let mut input: Value = serde_json::from_str(input.get()).unwrap_or_default();
        input["answers"] = answers.collect();
        input["annotations"] = annotations;
        allowed(&self.id, &input)
    }
}

fn allowed(id: &str, input: &Value) -> String {
    response(id, json!({ "behavior": "allow", "updatedInput": input }))
}

/// What it wants to do with a Bot or a schedule, if it is that.
fn of_hako(tool: &str, input: &RawValue, there: &Known) -> Option<(About, Shown)> {
    let change = |renamed, lines| Shown::Change {
        path: None,
        renamed,
        lines,
    };
    match hako_runner::tool(tool, input.get())? {
        hako_runner::Tool::CreateBot(new) => {
            let about = About::MakeBot(bot::name(&new.name));
            let lines = whole("", &new.instructions.unwrap_or_default());
            Some((about, change(None, lines)))
        }
        hako_runner::Tool::UpdateBot(changed) => {
            let (name, task) = (there.bot)(&changed.bot)?;
            let new = changed.name.map(|name| bot::name(&name));
            let renamed = new
                .filter(|new| *new != name)
                .map(|new| (name.clone(), new));
            let new = changed.instructions.filter(|new| *new != task);
            if renamed.is_some() && new.is_none() {
                return Some((About::RenameBot(name), change(renamed, Vec::new())));
            }
            let lines = whole(&task, new.as_deref().unwrap_or(&task));
            Some((About::ChangeBot(name), change(renamed, lines)))
        }
        hako_runner::Tool::MessageBot(letter) => {
            let (name, _) = (there.bot)(&letter.bot)?;
            let text = letter.message;
            Some((About::MessageBot(name), Shown::Message { text }))
        }
        hako_runner::Tool::CreateSchedule(new) => {
            let shown = Shown::Schedule {
                renamed: None,
                when: words::when(&new.when),
                text: new.prompt,
            };
            Some((About::MakeSchedule(bot::name(&new.name)), shown))
        }
        hako_runner::Tool::UpdateSchedule(changed) => {
            let Schedule {
                name, prompt, when, ..
            } = (there.schedule)(&changed.schedule)?;
            let new = changed.name.map(|name| bot::name(&name));
            let shown = Shown::Schedule {
                renamed: new
                    .filter(|new| *new != name)
                    .map(|new| (name.clone(), new)),
                when: words::when(changed.when.as_ref().unwrap_or(&when)),
                text: changed.prompt.unwrap_or(prompt),
            };
            Some((About::ChangeSchedule(name), shown))
        }
        _ => None,
    }
}

/// All of what a tool gets.
fn all_of(input: &RawValue) -> Shown {
    let text = serde_json::from_str::<serde_json::Value>(input.get())
        .and_then(|input| serde_json::to_string_pretty(&input))
        .unwrap_or_else(|_| input.get().into());
    Shown::Code { text }
}

fn refusal(id: &str) -> String {
    let message = "The user cannot be asked.";
    response(id, json!({ "behavior": "deny", "message": message }))
}

fn response(id: &str, response: serde_json::Value) -> String {
    json!({
        "type": "control_response",
        "response": { "subtype": "success", "request_id": id, "response": response },
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use hako_runner::messages::When;

    use super::*;

    fn asks(tool: &str, input: &str) -> Result<Question, Box<Unasked>> {
        read(&format!(
            r#"{{"type":"control_request","request_id":"1","request":{{"subtype":"can_use_tool","tool_name":"{tool}","input":{input},"tool_use_id":"item","description":"outside"}}}}"#
        ))
    }

    fn read(line: &str) -> Result<Question, Box<Unasked>> {
        let schedule = Schedule {
            id: "s1".into(),
            name: "朝".into(),
            prompt: "a\nb".into(),
            when: When::Daily {
                time: "09:00".into(),
            },
            paused: false,
            since: 0,
            due: None,
        };
        let known = Known {
            bot: &|id| (id == "a1").then(|| ("レビュー".into(), "a\nb".into())),
            schedule: &|id| (id == "s1").then(|| schedule.clone()),
        };
        Question::read("1".into(), line, &known)
    }

    fn json(line: &str) -> Value {
        serde_json::from_str(line).unwrap()
    }

    #[test]
    fn shows_what_it_is_about() {
        let code = |text: &str| Shown::Code { text: text.into() };
        for (tool, input, about, description, shown) in [
            (
                "Bash",
                r#"{"command":"ls\npwd","description":"Look\n around"}"#,
                About::Run,
                Some("Look around"),
                code("ls\npwd"),
            ),
            ("Bash", r#"{"command":"ls"}"#, About::Run, None, code("ls")),
            (
                "Edit",
                r#"{"file_path":"/a","old_string":"a\nb\nc","new_string":"a\nd\ne\nc"}"#,
                About::Edit,
                None,
                Shown::Change {
                    path: Some("/a".into()),
                    renamed: None,
                    lines: [" a", "-b", "+d", "+e", " c"].map(String::from).into(),
                },
            ),
            (
                "Write",
                r#"{"file_path":"/a","content":"a\nb\n"}"#,
                About::Edit,
                None,
                Shown::Change {
                    path: Some("/a".into()),
                    renamed: None,
                    lines: ["+a", "+b"].map(String::from).into(),
                },
            ),
            (
                "ExitPlanMode",
                r##"{"plan":"# a","planFilePath":"/b"}"##,
                About::Plan,
                None,
                Shown::Plan { text: "# a".into() },
            ),
            (
                "NotebookEdit",
                r#"{"notebook_path":"/a.ipynb","edit_mode":"delete"}"#,
                About::Edit,
                None,
                code("{\n  \"edit_mode\": \"delete\",\n  \"notebook_path\": \"/a.ipynb\"\n}"),
            ),
            (
                "mcp__hako__create_bot",
                r#"{"name":" レビュー","instructions":"a\nb"}"#,
                About::MakeBot("レビュー".into()),
                None,
                Shown::Change {
                    path: None,
                    renamed: None,
                    lines: ["+a", "+b"].map(String::from).into(),
                },
            ),
            (
                "mcp__hako__update_bot",
                r#"{"bot":"a1","instructions":"a\nc"}"#,
                About::ChangeBot("レビュー".into()),
                None,
                Shown::Change {
                    path: None,
                    renamed: None,
                    lines: [" a", "-b", "+c"].map(String::from).into(),
                },
            ),
            (
                "mcp__hako__update_bot",
                r#"{"bot":"a1","name":"調べもの"}"#,
                About::RenameBot("レビュー".into()),
                None,
                Shown::Change {
                    path: None,
                    renamed: Some(("レビュー".into(), "調べもの".into())),
                    lines: Vec::new(),
                },
            ),
            (
                "mcp__hako__update_bot",
                r#"{"bot":"a1","name":"調べもの","instructions":"a"}"#,
                About::ChangeBot("レビュー".into()),
                None,
                Shown::Change {
                    path: None,
                    renamed: Some(("レビュー".into(), "調べもの".into())),
                    lines: [" a", "-b"].map(String::from).into(),
                },
            ),
            (
                "mcp__hako__message_bot",
                r#"{"bot":"a1","message":"見て\n<b>"}"#,
                About::MessageBot("レビュー".into()),
                None,
                Shown::Message {
                    text: "見て\n<b>".into(),
                },
            ),
            (
                "mcp__hako__create_schedule",
                r#"{"name":" 朝の\nまとめ","prompt":"a\nb","when":{"repeat":"daily","time":"09:00"}}"#,
                About::MakeSchedule("朝の まとめ".into()),
                None,
                Shown::Schedule {
                    renamed: None,
                    when: "毎日 9:00".into(),
                    text: "a\nb".into(),
                },
            ),
            // All that it is to be, also what stays.
            (
                "mcp__hako__update_schedule",
                r#"{"schedule":"s1","name":"夜","when":{"repeat":"interval","minutes":30}}"#,
                About::ChangeSchedule("朝".into()),
                None,
                Shown::Schedule {
                    renamed: Some(("朝".into(), "夜".into())),
                    when: "30分ごと".into(),
                    text: "a\nb".into(),
                },
            ),
            (
                "mcp__hako__update_schedule",
                r#"{"schedule":"s1","prompt":"c"}"#,
                About::ChangeSchedule("朝".into()),
                None,
                Shown::Schedule {
                    renamed: None,
                    when: "毎日 9:00".into(),
                    text: "c".into(),
                },
            ),
            // One that is not there.
            (
                "mcp__hako__update_bot",
                r#"{"bot":"a2"}"#,
                About::Use("hako: update_bot".into()),
                None,
                code("{\n  \"bot\": \"a2\"\n}"),
            ),
            (
                "mcp__a__b",
                r#"{"description":"c"}"#,
                About::Use("a: b".into()),
                None,
                code("{\n  \"description\": \"c\"\n}"),
            ),
        ] {
            let question = asks(tool, input).unwrap();
            assert_eq!(question.id, "1");
            assert_eq!(question.item.as_deref(), Some("item"));
            assert_eq!(question.about, about);
            assert_eq!(question.description.as_deref(), description);
            assert_eq!(question.shown, shown);
        }
    }

    #[test]
    fn says_what_the_user_answers() {
        // Half an emoji, which is to go back as it came.
        let input = r#"{"command":"ls \ud83d","z":1,"a":2}"#;
        let question = asks("Bash", input).unwrap();
        let yes = question.answer(&Answer::Yes);
        assert!(yes.contains(&format!(r#""updatedInput":{input}"#)), "{yes}");

        let question = asks("Bash", r#"{"command":"ls"}"#).unwrap();
        let answer = |answer: Answer| json(&question.answer(&answer))["response"].clone();
        assert_eq!(answer(Answer::Yes)["request_id"], "1");
        assert_eq!(answer(Answer::Yes)["response"]["behavior"], "allow");
        assert_eq!(answer(Answer::No)["response"]["behavior"], "deny");
        assert_eq!(answer(Answer::No)["response"]["interrupt"], true);
        assert_eq!(answer(Answer::Reply)["response"]["behavior"], "deny");
        assert_eq!(answer(Answer::Reply)["response"]["interrupt"], Value::Null);
    }

    #[test]
    fn lets_the_user_choose() {
        let input = r#"{"questions":[
            {"question":"a?","header":"A","options":[{"label":"1","description":"one"},{"label":"2"}],"multiSelect":false},
            {"question":"b?","header":"B","options":[{"label":"3"},{"label":"4"}],"multiSelect":true}
        ]}"#
        .replace('\n', "");
        let question = asks("AskUserQuestion", &input).unwrap();
        assert_eq!(question.about, About::Ask("a?".into()));
        assert_eq!(
            serde_json::to_value(&question.shown).unwrap(),
            json!({ "type": "choices", "questions": [
                { "question": "a?", "several": false, "options": [
                    { "label": "1", "description": "one" }, { "label": "2", "description": null },
                ] },
                { "question": "b?", "several": true, "options": [
                    { "label": "3", "description": null }, { "label": "4", "description": null },
                ] },
            ] })
        );

        let chosen = r#"{"type":"chosen","value":[["2"],["3","ほか"]]}"#;
        let answer = json(&question.answer(&serde_json::from_str(chosen).unwrap()));
        let given = &answer["response"]["response"];
        assert_eq!(given["behavior"], "allow");
        assert_eq!(
            given["updatedInput"]["answers"],
            json!({ "a?": "2", "b?": ["3", "ほか"] })
        );
        assert_eq!(given["updatedInput"]["questions"][0]["header"], "A");

        let answer = json(&question.answer(&Answer::Reply));
        let given = &answer["response"]["response"];
        assert_eq!(given["behavior"], "allow");
        assert_eq!(given["updatedInput"]["answers"], json!({}));
        assert_eq!(
            given["updatedInput"]["annotations"]["b?"]["unanswered"],
            "replied_in_chat"
        );
    }

    #[test]
    fn hands_a_server_what_the_user_does() {
        let of = |more: &str| {
            read(&format!(
                r#"{{"type":"control_request","request_id":"1","request":{{"subtype":"elicitation","mcp_server_name":"deploy","message":"始めますか？",{more}}}}}"#
            ))
            .unwrap()
        };
        let form = of(
            r#""mode":"form","requested_schema":{"properties":{"a":{"type":"integer"}}},"property_order":["a"]"#,
        );
        let confirm =
            of(r#""mode":"form","requested_schema":{"properties":{}},"property_order":[]"#);
        let link = of(r#""mode":"url","url":"https://a.b""#);
        assert_eq!(form.sentence, "始めますか？");
        assert_eq!(
            serde_json::to_value(&link.shown).unwrap(),
            json!({
                "type": "link", "server": "deploy", "opened": false,
                "page": { "url": "https://a.b/", "host": "a.b", "looks": null },
            })
        );

        let filled = r#"{"type":"filled","value":{"a":2}}"#;
        let filled: Answer = serde_json::from_str(filled).unwrap();
        let accept = json!({ "action": "accept" });
        for (question, answer, expected) in [
            (
                &form,
                &filled,
                json!({ "action": "accept", "content": { "a": 2 } }),
            ),
            (&form, &Answer::No, json!({ "action": "decline" })),
            (&form, &Answer::Reply, json!({ "action": "cancel" })),
            (
                &confirm,
                &Answer::Yes,
                json!({ "action": "accept", "content": {} }),
            ),
            (&link, &Answer::Yes, accept),
        ] {
            let line = json(&question.answer(answer));
            assert_eq!(line["response"]["response"], expected);
            assert!(!question.is_stopped_by(answer));
        }
        assert_eq!(
            json(&form.stop())["response"]["response"]["action"],
            "cancel"
        );
        let run = asks("Bash", r#"{"command":"ls"}"#).unwrap();
        assert!(run.is_stopped_by(&Answer::No));
        assert_eq!(run.stop(), run.answer(&Answer::No));
    }

    #[test]
    fn answers_itself_what_it_cannot_ask() {
        let of = |line: &str| json(&read(line).unwrap_err().line)["response"].clone();
        let form = of(
            r#"{"type":"control_request","request_id":"1","request":{"subtype":"elicitation","message":"x"}}"#,
        );
        assert_eq!(form["response"]["action"], "cancel");
        let new = of(r#"{"type":"control_request","request_id":"1","request":{"subtype":"new"}}"#);
        assert_eq!(new["subtype"], "error");
    }
}
