//! What the window shows of a conversation with Claude Code: a list of items,
//! made from the lines of Claude Code. The same items come of the lines it says
//! while it works and of the ones it keeps, so that a conversation looks the
//! same after Hako was opened again. Nothing of a line that Hako does not know
//! or does not show gets out of here. No Tauri types.

mod line;
mod tool;

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;

use line::{Block, Content, Kind, Line, Message};
use tool::{Outcome, Output, Tool};

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Its own in the conversation, and the same each time it is read.
    pub id: String,
    /// When it was said or began, as Claude Code writes it (RFC 3339).
    pub at: Option<String>,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The user said it.
    Said { parts: Vec<Part> },
    /// Claude said it, in Markdown.
    Answer {
        text: String,
        /// Whether the user stopped it before its end.
        cut: bool,
    },
    /// Claude used a tool.
    Step { tool: Tool, end: Option<End> },
    /// Claude asked the user.
    Asked {
        questions: Vec<String>,
        reply: Option<Reply>,
    },
    /// What a command of Claude Code itself printed, such as `/context`.
    Printed { text: String },
    /// Claude knows nothing of what is above it.
    Cleared,
    /// Claude Code could not go on, for the reason it gives.
    Trouble { error: String, text: String },
}

/// What the user says is in parts, as not all of it is text.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    /// A command or skill by its name, such as `/context`.
    Command(String),
}

/// How a step ended.
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub at: Option<String>,
    pub outcome: Outcome,
    /// The lines that an edit added and removed.
    pub added: usize,
    pub removed: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// One for each question.
    Answers(Vec<String>),
    /// The user went on without an answer.
    Skipped,
}

/// What a line changes in what is shown.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// A new item, at the end or before the one with the ID `before`.
    Add { item: Item, before: Option<String> },
    /// An item that is there is now this.
    Replace(Item),
    /// Claude wrote more of the answer that is on its way, which is below all
    /// items.
    Writes(String),
    /// That answer is no more: it is an item now, or was given up.
    Written,
}

#[derive(Default)]
pub struct Conversation {
    items: Vec<Item>,
    /// What came out of each step, by its ID. The items go to the page without
    /// it, as it can be long and few are looked at.
    outputs: HashMap<String, Output>,
    /// The answer that is on its way.
    writing: String,
    /// The start of the next thing said, which was said and shown on its own.
    said: String,
    /// The ID of what a command printed whose name is yet to come.
    printed: Option<String>,
    /// What was said while Claude Code was busy, as it notes down in what it
    /// keeps. It keeps texts that waited together as one, and here they are apart.
    waited: Vec<String>,
}

impl Conversation {
    /// Reads what Claude Code keeps. `/clear` starts a new file, so there can be
    /// several, the oldest first. When one is gone, the conversation starts after
    /// it.
    ///
    /// It takes a moment when it is long, so it is not for the main thread.
    pub fn kept(files: &[PathBuf]) -> io::Result<Conversation> {
        let mut conversation = Conversation::default();
        let mut gone = false;
        for file in files {
            let file = match File::open(file) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    gone = true;
                    continue;
                }
                Err(error) => return Err(error),
            };
            if std::mem::take(&mut gone) {
                conversation = Conversation::default();
            }
            let mut from = BufReader::new(file);
            let mut line = Vec::new();
            while from.read_until(b'\n', &mut line)? > 0 {
                conversation.take(&String::from_utf8_lossy(&line));
                line.clear();
            }
            conversation.waited.clear();
        }
        Ok(conversation)
    }

    /// Up to `count` items: the last ones, or the ones before the one with the ID
    /// `before`.
    pub fn items(&self, before: Option<&str>, count: usize) -> &[Item] {
        let end = before
            .and_then(|id| self.position(id))
            .unwrap_or(self.items.len());
        &self.items[end.saturating_sub(count)..end]
    }

    /// What Claude wrote so far of the answer that is on its way.
    pub fn writing(&self) -> &str {
        &self.writing
    }

    /// What came out of the step with this ID, unless there is nothing to show.
    pub fn output(&self, id: &str) -> Option<&Output> {
        self.outputs.get(id)
    }

    /// Takes in the next line of Claude Code.
    pub fn take(&mut self, text: &str) -> Vec<Change> {
        let mut changes = Vec::new();
        let kind = serde_json::from_str::<Kind>(text);
        let line = kind.and_then(|kind| {
            Ok(match (kind.r#type.as_str(), kind.subtype.as_deref()) {
                ("user" | "assistant" | "stream_event" | "attachment" | "queue-operation", _)
                | ("system", Some("local_command")) => {
                    Some((kind.r#type, serde_json::from_str::<Line>(text)?))
                }
                _ => None,
            })
        });
        match line {
            Ok(Some((kind, line))) => self.read(&kind, line, &mut changes),
            Ok(None) => {}
            // The error can quote the line, which the record may not have.
            Err(error) => log::error!(
                "a line of Claude Code is not as expected ({:?}, at {} of {} bytes)",
                error.classify(),
                error.column(),
                text.len()
            ),
        }
        changes
    }

    fn read(&mut self, kind: &str, mut line: Line, changes: &mut Vec<Change>) {
        if line.sidechain || line.parent_tool_use_id.is_some() {
            return;
        }
        match (kind, line.message.take()) {
            ("user", Some(message)) => self.user(&line, message, changes),
            ("assistant", Some(message)) => self.assistant(line, message, changes),
            ("stream_event", _) => self.piece(line, changes),
            ("system", _) => {
                let text = line.content.as_ref().map(Content::text).unwrap_or_default();
                let text = between(&text, "local-command-stdout").unwrap_or_default();
                if !text.is_empty() {
                    let text = text.into();
                    self.add(line.uuid, line.timestamp, What::Printed { text }, changes);
                }
            }
            ("attachment", _) => {
                let Some(said) = line.attachment else { return };
                if said.r#type == "queued_command"
                    && said.mode.as_deref() == Some("prompt")
                    && said.origin.is_none_or(|origin| origin.kind == "human")
                    && let Some(prompt) = said.prompt
                {
                    let parts = parts(prompt.text());
                    let id = said.source_uuid.or(line.uuid);
                    self.add(id, line.timestamp, What::Said { parts }, changes);
                }
            }
            ("queue-operation", _) if line.operation.as_deref() == Some("enqueue") => {
                self.waited
                    .extend(line.content.map(|content| content.text()));
            }
            _ => {}
        }
    }

    fn user(&mut self, line: &Line, message: Message, changes: &mut Vec<Change>) {
        if let Content::Blocks(blocks) = &message.content {
            let mut results = blocks
                .iter()
                .filter(|block| block.r#type == "tool_result")
                .peekable();
            if results.peek().is_some() {
                for result in results {
                    self.end(line, result, changes);
                }
                return;
            }
        }
        // Whatever Claude Code says to Claude is a `user` too.
        if line.meta
            || line.summary
            || line
                .origin
                .as_ref()
                .is_some_and(|origin| origin.kind != "human")
        {
            return;
        }
        let text = message.content.text();
        if matches!(message.content, Content::Blocks(_)) && text.starts_with(INTERRUPTED) {
            self.cut(changes);
            return;
        }
        if text.starts_with("<local-command-") {
            return;
        }
        self.said(line, text, changes);
    }

    fn said(&mut self, line: &Line, text: String, changes: &mut Vec<Change>) {
        let at = || line.timestamp.clone();
        let id = || line.uuid.clone();

        // Texts that waited together come one by one, and at last all in one,
        // which has the ID of the last. Only that one is kept.
        if at().is_none() {
            self.said.push_str(&text);
            self.said.push('\n');
            let parts = parts(text);
            self.add(id(), None, What::Said { parts }, changes);
            return;
        }
        let before = std::mem::take(&mut self.said);
        if !line.merged.is_empty()
            && let Some(texts) = self
                .waited
                .windows(line.merged.len() + 1)
                .find(|texts| texts.join("\n") == text)
        {
            let ids = line.merged.iter().cloned().map(Some).chain([id()]);
            for (id, text) in ids.zip(texts.to_vec()) {
                let parts = parts(text);
                self.add(id, at(), What::Said { parts }, changes);
            }
            return;
        }
        let text = match text.strip_prefix(&before) {
            Some(rest) => rest.into(),
            None => text,
        };

        let parts = parts(text);
        let clears = parts == [Part::Command("/clear".into())] && !self.items.is_empty();
        // What a command printed is said before its name, and kept after it.
        let is_command = matches!(parts[..], [Part::Command(_), ..]);
        let before = self.printed.take_if(|_| is_command);
        self.insert(id(), at(), What::Said { parts }, before, changes);
        if clears {
            let id = id().map(|id| format!("{id}/cleared"));
            self.add(id, at(), What::Cleared, changes);
        }
    }

    fn assistant(&mut self, line: Line, message: Message, changes: &mut Vec<Change>) {
        if message.model.as_deref() == Some("<synthetic>") {
            let text = message.content.text();
            if line.is_api_error_message {
                self.give_up_writing(changes);
                let error = line.api_error.or(line.error).unwrap_or_default();
                let what = What::Trouble { error, text };
                self.add(line.uuid, line.timestamp, what, changes);
            } else if line.command.is_some() {
                self.printed = line.uuid.clone();
                self.add(line.uuid, line.timestamp, What::Printed { text }, changes);
            }
            // Any other is there for Claude alone.
            return;
        }
        let Content::Blocks(blocks) = message.content else {
            return;
        };
        for block in blocks {
            let at = line.timestamp.clone();
            match block.r#type.as_str() {
                "text" => {
                    self.give_up_writing(changes);
                    let text = block.text.unwrap_or_default().0;
                    let what = What::Answer { text, cut: false };
                    self.add(line.uuid.clone(), at, what, changes);
                }
                "tool_use" => {
                    let name = block.name.as_deref().unwrap_or_default();
                    let what = if name == tool::QUESTION {
                        What::Asked {
                            questions: tool::questions(&block),
                            reply: None,
                        }
                    } else {
                        What::Step {
                            tool: tool::tool(name, &block),
                            end: None,
                        }
                    };
                    self.add(block.id, at, what, changes);
                }
                _ => {}
            }
        }
    }

    /// Takes in a piece of the answer that is on its way.
    fn piece(&mut self, line: Line, changes: &mut Vec<Change>) {
        let Some(event) = line.event else { return };
        match (event.r#type.as_str(), event.delta) {
            // Another try, when the first broke off.
            ("message_start", _) => self.give_up_writing(changes),
            ("content_block_delta", Some(delta)) => {
                if delta.r#type.as_deref() == Some("text_delta")
                    && let Some(text) = delta.text
                {
                    self.writing.push_str(&text.0);
                    changes.push(Change::Writes(text.0));
                }
            }
            _ => {}
        }
    }

    fn give_up_writing(&mut self, changes: &mut Vec<Change>) {
        if !self.writing.is_empty() {
            self.writing.clear();
            changes.push(Change::Written);
        }
    }

    /// The user stopped Claude. An answer that was on its way is an item by then.
    fn cut(&mut self, changes: &mut Vec<Change>) {
        self.give_up_writing(changes);
        if let Some(item) = self.items.last_mut()
            && let What::Answer { cut, .. } = &mut item.what
        {
            *cut = true;
            changes.push(Change::Replace(item.clone()));
        }
    }

    /// A tool gave something back.
    fn end(&mut self, line: &Line, result: &Block, changes: &mut Vec<Change>) {
        let Some(at) = result
            .tool_use_id
            .as_deref()
            .and_then(|id| self.position(id))
        else {
            return;
        };
        let item = &mut self.items[at];
        match &mut item.what {
            What::Step { tool, end } => {
                let outcome = tool::outcome(line, result);
                let output = tool::output(tool, outcome, line, result);
                let count = |sign| output.as_ref().map_or(0, |output| output.count(sign));
                *end = Some(End {
                    at: line.timestamp.clone(),
                    outcome,
                    added: count('+'),
                    removed: count('-'),
                });
                if let Some(output) = output {
                    self.outputs.insert(item.id.clone(), output);
                }
            }
            What::Asked { questions, reply } => {
                let answers = tool::answers(questions, line, result);
                *reply = Some(answers.map_or(Reply::Skipped, Reply::Answers));
            }
            _ => return,
        }
        changes.push(Change::Replace(item.clone()));
    }

    fn add(
        &mut self,
        id: Option<String>,
        at: Option<String>,
        what: What,
        changes: &mut Vec<Change>,
    ) {
        self.insert(id, at, what, None, changes);
    }

    fn insert(
        &mut self,
        id: Option<String>,
        at: Option<String>,
        what: What,
        before: Option<String>,
        changes: &mut Vec<Change>,
    ) {
        // Each line that becomes an item has one.
        let Some(id) = id else { return };
        let item = Item { id, at, what };
        let position = before.as_deref().and_then(|id| self.position(id));
        self.items
            .insert(position.unwrap_or(self.items.len()), item.clone());
        changes.push(Change::Add { item, before });
    }

    /// Where the item with this ID is. The ones asked for are near the end.
    fn position(&self, id: &str) -> Option<usize> {
        self.items.iter().rposition(|item| item.id == id)
    }
}

/// What Claude Code says as the user when the user stops it. While a tool runs,
/// it goes on with ` for tool use]`.
const INTERRUPTED: &str = "[Request interrupted by user";

/// The parts of what the user said. Claude Code puts a command in tags.
fn parts(text: String) -> Vec<Part> {
    let Some(name) = between(&text, "command-name") else {
        return vec![Part::Text(text)];
    };
    let mut parts = vec![Part::Command(name.into())];
    if let Some(arguments) = between(&text, "command-args").filter(|text| !text.is_empty()) {
        parts.push(Part::Text(arguments.into()));
    }
    parts
}

fn between<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("<{tag}>"))?;
    let (inside, _) = rest.rsplit_once(&format!("</{tag}>"))?;
    Some(inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the real Claude Code 2.1.352 said and kept of the same conversations,
    /// with a server that stands in for the model. What is long and never read is
    /// cut out of the lines.
    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src/bots/conversation/fixtures")
            .join(format!("{name}.jsonl"))
    }

    fn kept(names: &[&str]) -> Conversation {
        let files: Vec<_> = names.iter().map(|name| fixture(name)).collect();
        assert!(files.iter().all(|file| file.is_file()), "{files:?}");
        Conversation::kept(&files).unwrap()
    }

    /// The conversation, and the items of a page that only followed the changes.
    fn followed<'a>(lines: impl IntoIterator<Item = &'a str>) -> (Conversation, Vec<Item>) {
        let mut conversation = Conversation::default();
        let mut page: Vec<Item> = Vec::new();
        let mut writing = String::new();
        for line in lines {
            for change in conversation.take(line) {
                let at = |id: &str| page.iter().position(|item| item.id == id).unwrap();
                match change {
                    Change::Add { item, before } => {
                        let at = before.map_or(page.len(), |id| at(&id));
                        page.insert(at, item);
                    }
                    Change::Replace(item) => {
                        let at = at(&item.id);
                        page[at] = item;
                    }
                    Change::Writes(text) => writing.push_str(&text),
                    Change::Written => writing.clear(),
                }
            }
            assert_eq!(writing, conversation.writing());
        }
        (conversation, page)
    }

    fn said(name: &str) -> (Conversation, Vec<Item>) {
        let lines = std::fs::read_to_string(fixture(name)).unwrap();
        followed(lines.lines())
    }

    /// Each item in a few words, with the instructions for the model cut off.
    fn words(items: &[Item]) -> Vec<String> {
        let short = |text: &str| text.split(" CALL").next().unwrap().replace('\n', "|");
        items
            .iter()
            .map(|item| match &item.what {
                What::Said { parts } => {
                    let parts = parts.iter().map(|part| match part {
                        Part::Text(text) => short(text),
                        Part::Command(name) => format!("[{name}]"),
                    });
                    format!("> {}", parts.collect::<Vec<_>>().join(" "))
                }
                What::Answer { text, cut } => {
                    let start: String = text.chars().take(10).collect();
                    let end = if *cut { "…" } else { "" };
                    format!("{}{end}", short(&start))
                }
                What::Step { tool, end } => {
                    let end = end
                        .as_ref()
                        .map(|end| (end.outcome, end.added, end.removed));
                    format!("{tool:?} {end:?}")
                }
                What::Asked { questions, reply } => format!("{questions:?} {reply:?}"),
                What::Printed { text } => {
                    format!("printed {}", text.lines().next().unwrap_or_default())
                }
                What::Cleared => "---".into(),
                What::Trouble { error, text } => format!("! {error}: {text}"),
            })
            .collect()
    }

    #[test]
    fn looks_the_same_while_claude_works_and_after_hako_was_opened_again() {
        for (lines, files) in [
            ("work.live", &["work.kept"][..]),
            ("asks.live", &["asks.kept"]),
            ("queue.live", &["queue.kept"]),
            ("clear.live", &["clear-1.kept", "clear-2.kept"]),
        ] {
            let (conversation, page) = said(lines);
            let kept = kept(files);
            // Of texts that waited together, only the last one says when.
            let timeless = |items: &[Item]| {
                let mut items = items.to_vec();
                items
                    .iter_mut()
                    .filter(|item| matches!(item.what, What::Said { .. }))
                    .for_each(|item| item.at = None);
                items
            };
            assert_eq!(timeless(&conversation.items), timeless(&kept.items));
            assert_eq!(conversation.items, page, "{lines}");
            assert_eq!(conversation.outputs, kept.outputs, "{lines}");
        }
    }

    #[test]
    fn shows_what_claude_did() {
        let work = kept(&["work.kept"]);
        assert_eq!(
            words(&work.items),
            [
                "> 直して",
                "やります。",
                r#"Run { command: "echo ok" } Some((Done, 0, 0))"#,
                "やります。",
                r#"Run { command: "true" } Some((Done, 0, 0))"#,
                "やります。",
                r#"Run { command: "printf '\\033[31mred\\033[0m'; echo; exit 1" } Some((Failed, 0, 0))"#,
                "やります。",
                r#"Edit { path: "/tmp/bots/hako/a.txt" } Some((Done, 2, 0))"#,
                "やります。",
                r#"Edit { path: "/tmp/bots/hako/a.txt" } Some((Done, 2, 1))"#,
                "やります。",
                r#"Read { path: "/tmp/bots/hako/a.txt" } Some((Done, 0, 0))"#,
                "やります。",
                r#"Search { pattern: "one" } Some((Done, 0, 0))"#,
                "やります。",
                r#"Other { name: "NoSuch" } Some((Failed, 0, 0))"#,
                "はい、終わりました。",
                "> [/context]",
                "printed ## Context Usage",
                "> FAIL 400",
                "! unknown: API Error: 400 だめ",
            ]
        );

        let output = |id: &Item| match work.output(&id.id) {
            Some(Output::Text(text)) => text.clone(),
            Some(Output::Changes { created, hunks }) => {
                let hunks = hunks.iter().map(|hunk| {
                    let lines = hunk.lines.iter().map(|line| line.0.as_str());
                    let lines = lines.collect::<Vec<_>>().join("|");
                    format!("{} {} {lines}", hunk.old_start, hunk.new_start)
                });
                format!("{created} {}", hunks.collect::<String>())
            }
            None => "none".into(),
        };
        let steps = work.items.iter();
        let steps = steps.filter(|item| matches!(item.what, What::Step { .. }));
        assert_eq!(
            steps.map(output).collect::<Vec<_>>(),
            [
                "ok",
                "",
                "Exit code 1\nred",
                "true 0 1 +one|+two",
                "false 1 1  one|-two|+three|+four",
                "none",
                "Found 1 file\na.txt",
                "<tool_use_error>Error: No such tool available: NoSuch</tool_use_error>",
            ]
        );
    }

    #[test]
    fn shows_what_was_asked_refused_and_stopped() {
        assert_eq!(
            words(&kept(&["asks.kept"]).items),
            [
                "> 答える",
                "やります。",
                r#"["消しますか？", "いつ？"] Some(Answers(["残す", "来週"]))"#,
                "はい、終わりました。",
                "> スキップ",
                "やります。",
                r#"["消しますか？", "いつ？"] Some(Skipped)"#,
                "> 別の件",
                "はい、終わりました。",
                "> 拒否",
                "やります。",
                r#"Run { command: "git push --force" } Some((Refused, 0, 0))"#,
                "> 下から",
                "やります。",
                r#"Run { command: "git push --force" } Some((Refused, 0, 0))"#,
                "> push はしないで",
                "はい、終わりました。",
                "> 質問を止める",
                "やります。",
                r#"["消しますか？", "いつ？"] Some(Skipped)"#,
                "> LONG 止める",
                "原因は2つありました…",
                "> コマンドを止める",
                "やります。",
                r#"Run { command: "sleep 5" } Some((Stopped, 0, 0))"#,
                "> もういちど",
                "はい、終わりました。",
            ]
        );
    }

    #[test]
    fn shows_what_was_said_while_claude_was_busy() {
        assert_eq!(
            words(&kept(&["queue.kept"]).items),
            [
                "> LONG",
                "原因は2つありました",
                "> ひとつ",
                "> ふたつ|2行目",
                "> みっつ",
                "はい、終わりました。",
                "> 途中",
                "やります。",
                r#"Run { command: "sleep 1; echo x" } Some((Done, 0, 0))"#,
                "> 途中で送る",
                "はい、終わりました。",
                "> [/note] 0.6.0",
                "はい、終わりました。",
                "> /nosuch x",
                "はい、終わりました。",
                // The answer to what a command in the background came to is there,
                // and not what Claude Code said of it to Claude.
                "> 裏で",
                "やります。",
                r#"Run { command: "sleep 1; echo done" } Some((Done, 0, 0))"#,
                "はい、終わりました。",
                "はい、終わりました。",
                // Nor what the other agent said.
                "> 頼む",
                "やります。",
                r#"Other { name: "Agent" } Some((Done, 0, 0))"#,
                "はい、終わりました。",
                "はい、終わりました。",
            ]
        );
    }

    #[test]
    fn a_line_parts_what_was_said_before_clear() {
        let after = [
            "> [/clear]",
            "> あと",
            "はい、終わりました。",
            "> [/compact]",
            "> 圧縮のあと",
            "はい、終わりました。",
        ];
        assert_eq!(
            words(&kept(&["clear-1.kept", "clear-2.kept"]).items),
            [
                &["> まえ", "はい、終わりました。", after[0], "---"][..],
                &after[1..]
            ]
            .concat()
        );

        // Without the one before, there is nothing to part.
        let files = ["work.kept", "gone", "clear-2.kept"].map(fixture);
        assert_eq!(words(&Conversation::kept(&files).unwrap().items), after);
        let files = ["clear-1.kept", "gone"].map(fixture);
        assert_eq!(Conversation::kept(&files).unwrap().items.len(), 2);
    }

    #[test]
    fn shows_what_claude_code_ended_in_the_middle_of() {
        assert_eq!(
            words(&kept(&["ended.kept"]).items),
            [
                "> 走る",
                "やります。",
                r#"Run { command: "sleep 20" } Some((Stopped, 0, 0))"#,
                "> 聞く",
                "やります。",
                r#"["消しますか？", "いつ？"] Some(Skipped)"#,
                "> つづき",
                "はい、終わりました。",
            ]
        );
    }

    #[test]
    fn a_page_gets_the_last_items_and_then_the_ones_before() {
        let work = kept(&["work.kept"]);
        let all = &work.items;
        assert_eq!(work.items(None, 5), &all[all.len() - 5..]);
        assert_eq!(work.items(Some(&all[4].id), 3), &all[1..4]);
        assert_eq!(work.items(Some(&all[1].id), 3), &all[..1]);
        assert_eq!(work.items(None, 1000), &all[..]);
        assert_eq!(Conversation::default().items(None, 5), &[]);
    }

    const PIECE: &str = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"きょう"}}}"#;

    #[test]
    fn starts_over_when_claude_does() {
        let start = r#"{"type":"stream_event","event":{"type":"message_start"}}"#;
        let (conversation, _) = followed([start, PIECE, PIECE]);
        assert_eq!(conversation.writing(), "きょうきょう");
        let (conversation, page) = followed([start, PIECE, start]);
        assert_eq!((conversation.writing(), page.len()), ("", 0));
    }

    #[test]
    fn another_agent_writes_nothing_in_the_answer() {
        let piece = PIECE.replacen('{', r#"{"parent_tool_use_id":"toolu_1","#, 1);
        assert!(Conversation::default().take(&piece).is_empty());
    }

    #[test]
    fn half_an_emoji_does_no_harm() {
        let (conversation, page) = followed([
            r#"{"type":"user","uuid":"1","timestamp":"t","message":{"content":"a\ud83d"},"else":"\ude00"}"#,
            r#"{"type":"assistant","uuid":"2","message":{"model":"m","content":[{"type":"tool_use","id":"3","name":"Bash","input":{"command":"b\ud83d"}}]}}"#,
            r#"{"type":"user","uuid":"4","message":{"content":[{"type":"tool_result","tool_use_id":"3","content":[{"type":"text","text":"c\ud83d🎉"}]}]}}"#,
        ]);
        assert_eq!(
            words(&page),
            [
                "> a\u{fffd}",
                "Run { command: \"b\u{fffd}\" } Some((Done, 0, 0))"
            ]
        );
        let output = Output::Text("c\u{fffd}🎉".into());
        assert_eq!(conversation.output("3"), Some(&output));
    }

    #[test]
    fn shows_the_start_of_a_long_output_and_not_where_the_rest_is() {
        let (conversation, _) = followed([
            r#"{"type":"assistant","uuid":"1","message":{"content":[{"type":"tool_use","id":"2","name":"Bash","input":{"command":"seq 9"}}]}}"#,
            r#"{"type":"user","uuid":"3","message":{"content":[{"type":"tool_result","tool_use_id":"2","content":"<persisted-output>\nOutput too large"}]},"tool_use_result":{"stdout":"1\n2","stderr":"","persistedOutputPath":"/x.txt"}}"#,
        ]);
        let output = Output::Text("1\n2".into());
        assert_eq!(conversation.output("2"), Some(&output));
    }

    #[test]
    fn leaves_out_what_it_does_not_know() {
        for line in [
            "",
            "{",
            r#"{"type":"user","message":{"content":7}}"#,
            r#"{"type":"something-new","message":7}"#,
            r#"{"type":"control_response","response":{"response":{"account":{"email":"a@a.example"}}}}"#,
            r#"{"type":"user","uuid":"1","origin":{"kind":"something-new"},"message":{"content":"x"}}"#,
            r#"{"type":"assistant","uuid":"1","message":{"content":[{"type":"thinking","thinking":"x"}]}}"#,
            r#"{"type":"user","uuid":"1","message":{"content":[{"type":"tool_result","tool_use_id":"1","content":"x"}]}}"#,
        ] {
            assert_eq!(Conversation::default().take(line), [], "{line}");
        }
    }
}
