//! What the window shows of a conversation with Claude Code: a list of items,
//! made from the lines of Claude Code. The same items come of the lines it says
//! while it works and of the ones it keeps, so that a conversation looks the
//! same after Hako was opened again. What became of what an MCP server asked is in
//! none of these lines, and is put in between them ([`super::asked`]). Of what Hako
//! does not know, only what Claude said gets out of here (`unknown.rs`). No Tauri
//! types.

pub mod diff;
pub mod form;
mod line;
pub mod question;
mod tool;
mod unknown;

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::asked::{Asked, OfServer};
use super::markdown;
use super::picture::{About, Line as Where, Place};
use super::said::{self, Image, Part};
use super::schedules::Schedule;
use super::trouble::Trouble;
use super::words;
use hako_runner::Sent;
use hako_runner::messages;
use hako_runner::reports::{self, How, Kind as Passes, Of};
use line::{
    Block, Boundary, Compaction, Content, Kind, Limit, Line, Message, Origin, Status, Text,
    Unreadable, When,
};
pub use tool::{Hunk, Outcome, Output, PlanReply, Tool};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Its own in the conversation, and the same each time it is read.
    pub id: String,
    /// When it was said or began, as Claude Code writes it (RFC 3339).
    pub at: Option<String>,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum What {
    /// The user said it.
    Said { parts: Vec<Part> },
    /// To a worker, by its Bot.
    Told { text: String },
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
    /// Claude asked whether to go ahead with a plan, which is in Markdown.
    Plan {
        text: String,
        reply: Option<PlanReply>,
    },
    /// Claude said something in a form that Hako does not know, which is there to be
    /// opened ([`Conversation::output`]).
    Unknown,
    /// What a command of Claude Code itself printed, such as `/context`.
    Printed { text: String },
    /// Claude Code made the conversation shorter for Claude, which knows a summary
    /// ([`Conversation::output`]) of what is above it.
    Compacted {
        /// How long that took, in milliseconds.
        took: Option<u64>,
    },
    /// Claude knows nothing of what is above it.
    Cleared,
    /// Something between the Bot and the worker with this number.
    Worker {
        worker: u64,
        did: Did,
        /// Whether there is a text to it ([`Conversation::output`]).
        output: bool,
    },
    /// The Bot made a Bot, or changed one.
    Bot {
        /// Its ID.
        bot: String,
        name: String,
        /// The one it had, if that is another one.
        before: Option<String>,
        created: bool,
        /// The lines of what it is to do that are new, and that are no more.
        added: usize,
        removed: usize,
        /// Whether there are any ([`Conversation::output`]).
        output: bool,
    },
    /// Something went between the Bot and another one.
    Message {
        /// The ID of the other one.
        bot: String,
        name: String,
        did: Passed,
        /// Whether there is a text to it ([`Conversation::output`]).
        output: bool,
    },
    /// The Bot made a schedule, or changed or deleted one.
    Schedule {
        name: String,
        /// The one it had, if that is another one.
        before: Option<String>,
        did: Put,
        /// In words.
        when: String,
        /// Whether there is something to do then ([`Conversation::output`]).
        output: bool,
    },
    /// The time of a schedule came, and the Bot began with it.
    Scheduled {
        name: String,
        /// The time that it was for, on the clock of the user, as in `2026-12-30T09:00`.
        due: String,
        /// Whether there is something to do ([`Conversation::output`]).
        output: bool,
    },
    /// An MCP server asked the user something, and that is over.
    Server(OfServer),
    /// Claude Code could not go on, for the reason it gives.
    Trouble(Trouble),
}

impl What {
    /// Whether it tells the user something.
    fn is_words(&self) -> bool {
        matches!(
            self,
            What::Answer { .. } | What::Unknown | What::Printed { .. } | What::Trouble(_)
        )
    }

    /// Whether it can come at any time, and is no answer to what is above it. What the Bot
    /// did with a worker or sent to another Bot is an answer.
    fn is_aside(&self) -> bool {
        matches!(
            self,
            What::Worker {
                did: Did::Done | Did::Failed | Did::NotAllowed,
                ..
            } | What::Message {
                did: Passed::Received | Passed::GotReply | Passed::Ended,
                ..
            } | What::Scheduled { .. }
        )
    }
}

/// What a Bot did with a Bot. Claude Code keeps it for Hako with the answer of the tool
/// ([`hako_runner::META`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfBot {
    pub bot: String,
    pub name: String,
    pub before: Option<String>,
    pub created: bool,
    pub hunks: Vec<Hunk>,
}

/// What a Bot did with a schedule, kept in the same way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfSchedule {
    name: String,
    before: Option<String>,
    did: Put,
    when: messages::When,
    prompt: String,
}

impl OfSchedule {
    pub fn made(is: &Schedule) -> OfSchedule {
        OfSchedule {
            name: is.name.clone(),
            before: None,
            did: Put::Created,
            when: is.when.clone(),
            prompt: is.prompt.clone(),
        }
    }

    pub fn changed(before: &Schedule, now: &Schedule) -> OfSchedule {
        OfSchedule {
            before: (before.name != now.name).then(|| before.name.clone()),
            did: Put::Changed,
            ..OfSchedule::made(now)
        }
    }

    pub fn deleted(is: &Schedule) -> OfSchedule {
        OfSchedule {
            did: Put::Deleted,
            ..OfSchedule::made(is)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Put {
    Created,
    Changed,
    Deleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Did {
    /// The Bot started it, with what it is to do.
    Started,
    /// The Bot said something to it.
    Messaged,
    /// It is done for now, and said something.
    Done,
    /// It did not start, or could not go on, for some reason.
    Failed,
    /// It does nothing more for now, as the user did not allow something.
    NotAllowed,
    /// The Bot is done with it.
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Passed {
    /// The Bot asked something of the other one.
    Sent,
    /// It replied to what the other one asked.
    Replied,
    /// The other one asked something of it.
    Received,
    /// The other one replied.
    GotReply,
    /// The other one will not. The page does not say so, and counts from when it was how long
    /// the Bot is at what it does about that.
    Ended,
}

/// How a step ended.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct End {
    pub at: Option<String>,
    pub outcome: Outcome,
    /// Whether it made the file that it wrote.
    pub created: bool,
    /// The lines that an edit added and removed.
    pub added: usize,
    pub removed: usize,
    /// Whether something came out that there is to show ([`Conversation::output`]).
    pub output: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Reply {
    /// For each question, what the user chose or wrote.
    Answers(Vec<Vec<String>>),
    /// The user went on without an answer.
    Skipped,
}

/// What a hook of the user kept from Claude that is not theirs.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Held {
    pub id: String,
    pub at: Option<String>,
    pub whys: Vec<String>,
    /// What a Bot said to its worker, by its ID.
    pub told: Vec<(String, String)>,
}

/// What a line changes in what is shown.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Change {
    /// A new item, at the end or before the one with the ID `before`.
    Add { item: Item, before: Option<String> },
    /// An item that is there is now this.
    Replace(Item),
    /// The item with this ID is no more.
    Remove(String),
    /// Claude wrote more of the answer that is on its way, which is below all
    /// items.
    Writes(String),
    /// That answer is no more: it is an item now, or was given up.
    Written,
    /// Since when Claude Code makes the conversation shorter, if it does.
    Compacts(Option<String>),
}

impl Change {
    /// Whether Claude knows only a summary of all before it.
    pub fn is_shorter(&self) -> bool {
        let is = |item: &Item| matches!(item.what, What::Compacted { .. });
        matches!(self, Change::Add { item, .. } if is(item))
    }
}

#[derive(Default)]
pub struct Conversation {
    items: Vec<Item>,
    /// How many of the items there ever were are words ([`What::is_words`]).
    words: usize,
    /// How many of them were there before the answer that came last.
    before: usize,
    /// Whether Claude was told something that it has not said a word to yet.
    asked: bool,
    turn: Turn,
    /// Whether that is over, so that Claude goes on by itself if it does: Claude Code does not
    /// say what a timer or a command that is done tells it.
    is_over: bool,
    /// What the last line that was said to Claude has as its [`Line::prompt`].
    prompt: Option<String>,
    /// The ID of what no person said to Claude last.
    told: Option<String>,
    /// The IDs of what it said in turns before that was not for the user ([`Turn::is_quiet`]).
    quiet: HashSet<String>,
    /// The IDs of the items, and of what no person said.
    ids: HashSet<String>,
    /// The IDs of the items of a line, by its own, when they have others.
    of_line: HashMap<String, Vec<String>>,
    /// What the Bot is about to have done with a worker or a Bot, by the ID of the tool.
    calls: HashMap<String, hako_runner::Tool>,
    /// What came out of each step, each summary, what Claude said in a form that Hako does
    /// not know, what was said to a worker or another Bot and by it, and what changed in what
    /// a Bot is to do, by the ID of the item. The items go to the page without it, as it can
    /// be long and few are looked at.
    outputs: HashMap<String, Output>,
    /// The answer that is on its way.
    writing: String,
    /// The start of the next thing said, which was said and shown on its own.
    said: Said,
    /// The ID of what came of a command whose name is yet to come.
    printed: Option<String>,
    /// What a skill with an agent of its own answered, until the turn is over: Claude Code
    /// says it before what the user said.
    answer: Option<Item>,
    /// Whether what was said last is a command of Claude Code itself, and no skill.
    is_command: bool,
    /// Whether what the user says next ran a skill with an agent of its own: it comes as it
    /// was typed, and only what comes before it tells that it is no text for Claude.
    runs: bool,
    /// Since when Claude Code makes the conversation shorter.
    compacting: Option<String>,
    /// How it did that, until the summary comes.
    compaction: Option<Compaction>,
    /// Whether Claude had something done at set times since the last `/clear`, which Claude
    /// Code goes on with when it goes on with the conversation.
    schedules: bool,
    /// Whether it goes on for more than the plan costs, and whether that was said.
    pays: Option<bool>,
    /// What was said and is not read yet, as Claude Code notes it down in what it
    /// keeps. It keeps texts that waited together as one, and here they are apart.
    waited: Vec<String>,
    /// The IDs of what the user said in Hako, until Claude Code says it too.
    sent: HashSet<String>,
    /// Why hooks of the user stopped the answer that is read, as it is kept, with the ID and
    /// the time of the first. Tools that ran together can each have one.
    halts: Option<(String, Option<String>, Vec<String>)>,
    /// Whether it is the one of a worker, and shows what the Bot says there. The one of a
    /// Bot shows what it is told of its workers and by other Bots.
    of_worker: bool,
    /// The folder that the Bot works in. None in the one of a worker.
    folder: Option<PathBuf>,
    /// Where the line that is read is kept. None for one that Claude Code says.
    line: Option<Where>,
    /// Where the images in the lines that are kept are, by their IDs.
    pictures: Vec<(String, Place)>,
    /// The ID of a skill whose images are yet to come: Claude Code keeps them with the
    /// next thing it says to Claude.
    skill: Option<String>,
}

/// What Claude was told and what it did with that, until it is told something else.
#[derive(Default)]
struct Turn {
    /// Whether it was told something by the user.
    of_user: bool,
    /// Whether another Bot asked something of it.
    of_request: bool,
    /// Whether it was told anything else.
    of_other: bool,
    /// Whether it did anything since.
    is_begun: bool,
    /// Whether it replied to another Bot.
    replied: bool,
    /// The IDs of what it said.
    words: Vec<String>,
}

#[derive(Clone, Copy)]
enum By {
    User,
    Request,
    Other,
}

impl Turn {
    /// Whether what it said is for another Bot, and nothing new for the user: that one tells
    /// them what comes of it.
    fn is_quiet(&self) -> bool {
        !self.of_user && (self.replied || self.of_request && !self.of_other)
    }
}

/// Texts that waited together, before the last one comes with all of them.
#[derive(Default)]
struct Said {
    /// Each with a line break after it.
    text: String,
    /// How many blocks they are, as with one that is no text it all comes in blocks.
    blocks: usize,
}

impl Conversation {
    /// Reads what Claude Code keeps. `/clear` starts a new file, so there can be
    /// several, the oldest first. When one is gone, the conversation starts after
    /// it. What was on its way when Claude Code ended is so still, until `end_all`.
    /// None is one that is gone. `folder` is the one that the Bot works in, and None for the
    /// conversation of a worker.
    ///
    /// It takes a moment when it is long, so it is not for the main thread.
    pub fn kept(files: &[Option<PathBuf>], folder: Option<&Path>) -> io::Result<Conversation> {
        let new = || Conversation {
            of_worker: folder.is_none(),
            folder: folder.map(Path::to_path_buf),
            ..Conversation::default()
        };
        let mut conversation = new();
        let mut gone = false;
        for file in files {
            let Some(file) = file else {
                gone = true;
                continue;
            };
            let opened = File::open(file)?;
            if mem::take(&mut gone) {
                conversation = new();
            }
            let mut from = BufReader::new(opened);
            let mut line = Vec::new();
            let (file, mut at) = (Arc::from(file.as_path()), 0);
            while from.read_until(b'\n', &mut line)? > 0 {
                conversation.line = Some(Where {
                    file: Arc::clone(&file),
                    at,
                    length: line.len(),
                });
                conversation.take(&String::from_utf8_lossy(&line));
                at += line.len() as u64;
                line.clear();
            }
        }
        conversation.halts(&mut Vec::new());
        conversation.waited.clear();
        conversation.line = None;
        Ok(conversation)
    }

    /// Where the images are that were read with what is kept, by their IDs. They are here
    /// once.
    pub fn take_pictures(&mut self) -> Vec<(String, Place)> {
        mem::take(&mut self.pictures)
    }

    /// Up to `count` items: the last ones, or the ones before the one with the ID
    /// `before`. None when that one is no more.
    pub fn items(&self, before: Option<&str>, count: usize) -> &[Item] {
        let end = match before {
            Some(id) => self.position(id).unwrap_or(0),
            None => self.items.len(),
        };
        &self.items[end.saturating_sub(count)..end]
    }

    /// Whether something can be done at a set time, for which Claude Code has to run. It can
    /// be over by now.
    pub fn schedules(&self) -> bool {
        self.schedules
    }

    /// How often something was said to the user, which is only ever more.
    pub fn words(&self) -> usize {
        self.words
    }

    /// How many of the last `count` of them are something new for the user.
    pub fn new_among(&self, count: usize) -> usize {
        self.new_words().take_while(|(at, _)| *at < count).count()
    }

    /// What was said that is for the user, the last first, with how many came after it, also
    /// of those that are not.
    fn new_words(&self) -> impl Iterator<Item = (usize, &What)> {
        let words = self.items.iter().rev().filter(|item| item.what.is_words());
        let is_new = |(_, item): &(usize, &Item)| {
            let is_of_turn = self.turn.is_quiet() && self.turn.words.contains(&item.id);
            !is_of_turn && !self.quiet.contains(&item.id)
        };
        let new = words.enumerate().filter(is_new);
        new.map(|(at, item)| (at, &item.what))
    }

    /// The ID of the last of them.
    pub fn last_of_words(&self) -> Option<&str> {
        let words = self.items.iter().rfind(|item| item.what.is_words());
        words.map(|item| item.id.as_str())
    }

    /// How many of them come after the one with this ID, or after nothing. None of them do
    /// when it is not there: Claude Code does not keep all.
    pub fn words_after(&self, id: Option<&str>) -> usize {
        let after = match id {
            Some(id) => self.position(id).map_or(self.items.len(), |at| at + 1),
            None => 0,
        };
        let items = self.items[after..].iter();
        items.filter(|item| item.what.is_words()).count()
    }

    /// The last thing that was said to the user, in one line. Not what went wrong.
    pub fn last_words(&self) -> String {
        let words = || {
            let items = self.items.iter().rev().map(|item| &item.what);
            items.filter(|what| what.is_words())
        };
        let text = |what: &What| match what {
            What::Answer { text, .. } | What::Printed { text } => Some(markdown::line(text)),
            _ => None,
        };
        let mut of_last = words().take(self.words - self.before);
        // There is no word in the answer that Hako knows how to show.
        if of_last.clone().any(|what| *what == What::Unknown)
            && !of_last.any(|what| text(what).is_some())
        {
            return unknown::SHORT.into();
        }
        words().find_map(text).unwrap_or_default()
    }

    /// The first line of the last thing that was said to the user, also of what came in
    /// the place of an answer, among the last ones that are new for them, `among` in number.
    /// Empty when nothing of them is text.
    pub fn last_line(&self, among: usize) -> String {
        let mut unknown = "";
        let mut lines = self.new_words().take(among).map(|(_, what)| match what {
            What::Answer { text, .. } | What::Printed { text } => markdown::first_line(text),
            What::Trouble(trouble) => trouble.short.to_string(),
            What::Unknown => {
                unknown = unknown::SHORT;
                String::new()
            }
            _ => String::new(),
        });
        let line = lines.find(|line| !line.is_empty());
        line.unwrap_or_else(|| unknown.into())
    }

    /// What came in the place of an answer, when that is the last thing there is, besides
    /// what came of the workers since.
    pub fn trouble(&self) -> Option<&Trouble> {
        match &self.items[self.last_before(self.items.len())?].what {
            What::Trouble(trouble) if !trouble.short.is_empty() => Some(trouble),
            _ => None,
        }
    }

    /// Whether what was said with this ID is in it, also when that is only a part of what
    /// has another one.
    pub fn has(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    /// What Claude wrote so far of the answer that is on its way.
    pub fn writing(&self) -> &str {
        &self.writing
    }

    /// Since when Claude Code makes the conversation shorter, if it does.
    pub fn compacting(&self) -> Option<&str> {
        self.compacting.as_deref()
    }

    /// What came out of the step with this ID, the summary with it, what a worker, its Bot
    /// or another one said there, or what changed in what a Bot is to do, unless there is nothing to show.
    pub fn output(&self, id: &str) -> Option<&Output> {
        self.outputs.get(id)
    }

    /// Claude Code ended, and with it all that was on its way. It notes that down
    /// only once it goes on, and says nothing of it then. Of the items with the IDs in
    /// `unanswered` it had only asked, so nothing was done.
    pub fn end_all(&mut self, unanswered: &[String]) -> Vec<Change> {
        let mut changes = Vec::new();
        self.give_up_writing(&mut changes);
        self.compacts(None, &mut changes);
        for item in &mut self.items {
            match &mut item.what {
                // It is there when Claude Code has noted it down.
                What::Step { end: Some(end), .. }
                    if end.outcome == Outcome::Stopped && unanswered.contains(&item.id) =>
                {
                    end.outcome = Outcome::Refused;
                }
                What::Step {
                    end: end @ None, ..
                } => {
                    *end = Some(End {
                        at: None,
                        outcome: if unanswered.contains(&item.id) {
                            Outcome::Refused
                        } else {
                            Outcome::Stopped
                        },
                        created: false,
                        added: 0,
                        removed: 0,
                        output: false,
                    });
                }
                What::Asked {
                    reply: reply @ None,
                    ..
                } => *reply = Some(Reply::Skipped),
                What::Plan {
                    reply: reply @ None,
                    ..
                } => *reply = Some(PlanReply::Stopped),
                _ => continue,
            }
            changes.push(Change::Replace(item.clone()));
        }
        changes
    }

    /// The user says something. It is shown at once: Claude Code says it too, with
    /// the same ID, but only once it gets to it, and that can take long.
    pub fn say(&mut self, id: &str, parts: &[Part]) -> Vec<Change> {
        let mut changes = Vec::new();
        let parts = typed(&said::text(parts), images(parts));
        self.add(Some(id.into()), None, What::Said { parts }, &mut changes);
        self.sent.insert(id.into());
        changes
    }

    /// The Bot says something to its worker, or hears of its workers or of other Bots. Claude
    /// Code says it too, with the same ID, but not always.
    pub fn tell(&mut self, id: &str, at: Option<String>, text: &str) -> Vec<Change> {
        let mut changes = Vec::new();
        self.is_told(id, at, text, &mut changes);
        for change in &changes {
            if let Change::Add { item, .. } = change
                && let What::Message { did, .. } = &item.what
                && *did == Passed::Ended
            {
                log::info!("a Bot is done with what another one asked, without a reply");
            }
        }
        changes
    }

    /// Claude is told something that is not of the user, and has not begun with it.
    fn is_told(&mut self, id: &str, at: Option<String>, text: &str, changes: &mut Vec<Change>) {
        // Claude Code can say it too.
        if self.told.as_deref() != Some(id) {
            self.told = Some(id.into());
            let all = reports::read(text);
            let is_request = |of: &Of| matches!(of, Of::Bot(of) if of.kind == Passes::Request);
            let requests = all.iter().filter(|report| is_request(&report.of)).count();
            if requests > 0 {
                self.begins(By::Request);
            }
            if requests < all.len() || all.is_empty() {
                self.begins(By::Other);
            }
        }
        self.hear(id, at, text, changes);
        // Not all of it is an item.
        self.ids.insert(id.into());
    }

    fn hear(&mut self, id: &str, at: Option<String>, text: &str, changes: &mut Vec<Change>) {
        if self.of_worker {
            let text = text.into();
            self.add(Some(id.into()), at, What::Told { text }, changes);
            return;
        }
        for report in reports::read(text) {
            let id = format!("{id}/{}", report.at);
            match report.of {
                Of::Worker(worker, how) => {
                    let (did, text) = match how {
                        How::Done => (Did::Done, report.text),
                        How::Failed => (Did::Failed, report.text),
                        // The user knows what that was.
                        How::NotAllowed => (Did::NotAllowed, String::new()),
                    };
                    self.of(worker, did, text, id, at.clone(), changes);
                }
                Of::Bot(of) => {
                    let (did, text) = match of.kind {
                        Passes::Request => (Passed::Received, report.text),
                        Passes::Reply => (Passed::GotReply, report.text),
                        // It is for the Bot alone.
                        Passes::Ended => (Passed::Ended, String::new()),
                    };
                    let with = (of.bot, of.name);
                    self.passed(with, did, text, id, at.clone(), changes);
                }
                Of::Schedule(of) => {
                    let output = (!report.text.trim().is_empty()).then_some(report.text);
                    let what = What::Scheduled {
                        name: of.name,
                        due: of.at,
                        output: output.is_some(),
                    };
                    self.did(id, at.clone(), what, output.map(Output::Text), changes);
                }
            }
        }
    }

    /// Something went between the Bot and another one, by its ID and name.
    fn passed(
        &mut self,
        (bot, name): (String, String),
        did: Passed,
        text: String,
        id: String,
        at: Option<String>,
        changes: &mut Vec<Change>,
    ) {
        let output = (!text.trim().is_empty()).then_some(Output::Text(text));
        let what = What::Message {
            bot,
            name,
            did,
            output: output.is_some(),
        };
        self.did(id, at, what, output, changes);
    }

    /// Claude is told something.
    fn begins(&mut self, by: By) {
        if mem::take(&mut self.is_over) || self.turn.is_begun {
            let turn = mem::take(&mut self.turn);
            if turn.is_quiet() {
                self.quiet.extend(turn.words);
            }
        }
        match by {
            By::User => self.turn.of_user = true,
            By::Request => self.turn.of_request = true,
            By::Other => self.turn.of_other = true,
        }
    }

    /// Something happened between the Bot and this worker.
    fn of(
        &mut self,
        worker: u64,
        did: Did,
        text: String,
        id: String,
        at: Option<String>,
        changes: &mut Vec<Change>,
    ) {
        let output = (!text.trim().is_empty()).then_some(Output::Text(text));
        let what = What::Worker {
            worker,
            did,
            output: output.is_some(),
        };
        self.did(id, at, what, output, changes);
    }

    fn of_bot(&mut self, did: OfBot, id: String, at: Option<String>, changes: &mut Vec<Change>) {
        let created = did.created;
        let hunks = did.hunks;
        let output = Output::Changes { created, hunks };
        let what = What::Bot {
            bot: did.bot,
            name: did.name,
            before: did.before,
            created,
            added: output.count('+'),
            removed: output.count('-'),
            output: output.shows(),
        };
        let output = Some(output).filter(Output::shows);
        self.did(id, at, what, output, changes);
    }

    fn of_schedule(
        &mut self,
        of: OfSchedule,
        id: String,
        at: Option<String>,
        changes: &mut Vec<Change>,
    ) {
        let output = (of.did != Put::Deleted).then_some(Output::Text(of.prompt));
        let what = What::Schedule {
            name: of.name,
            before: of.before,
            did: of.did,
            when: words::when(&of.when),
            output: output.is_some(),
        };
        self.did(id, at, what, output, changes);
    }

    /// What an MCP server asked is over.
    pub fn asked(&mut self, asked: &Asked) -> Vec<Change> {
        let mut changes = Vec::new();
        let (id, at) = (asked.id.clone(), Some(asked.at.clone()));
        let what = What::Server(asked.what.clone());
        self.did(id, at, what, None, &mut changes);
        changes
    }

    /// Puts in what became of what MCP servers asked, the oldest first, as it is not in
    /// what Claude Code keeps. Each is below what there was then. With nothing before it,
    /// it is of a part that is gone.
    pub fn put_in(&mut self, asked: &[Asked]) {
        for asked in asked {
            let was = |item: &Item| item.at.as_ref().is_some_and(|at| *at <= asked.at);
            let Some(last) = self.items.iter().rposition(was) else {
                continue;
            };
            // What the user said while the tool ran is read after it.
            let is_said = |item: &Item| matches!(item.what, What::Said { .. });
            let before = self.items[..=last].iter().rposition(|item| !is_said(item));
            let ran = |item: &Item| matches!(item.what, What::Step { .. } | What::Server(_));
            let at = before.filter(|at| ran(&self.items[*at])).unwrap_or(last);
            if self.ids.insert(asked.id.clone()) {
                let item = Item {
                    id: asked.id.clone(),
                    at: Some(asked.at.clone()),
                    what: What::Server(asked.what.clone()),
                };
                self.items.insert(at + 1, item);
            }
        }
    }

    /// What the Bot had done, or what became of that.
    fn did(
        &mut self,
        id: String,
        at: Option<String>,
        what: What,
        output: Option<Output>,
        changes: &mut Vec<Change>,
    ) {
        // Hako shows what the user says before Claude gets to it, and it gets to this first.
        let is_unread = |item: &&Item| self.sent.contains(&item.id);
        let unread = self.items.iter().rev().take_while(is_unread).last();
        let before = unread.map(|item| item.id.clone());
        if let Some(output) = output {
            self.outputs.insert(id.clone(), output);
        }
        self.insert(Some(id), at, what, before, changes);
    }

    /// A hook of the user kept something from Claude that does not go back to the box, which
    /// says so where it happened: what a Bot said to its worker, or that a command is done.
    /// Claude Code keeps none of it with whom it was from, so it is said again each time that
    /// the conversation is read, until Hako Bots ends.
    pub fn hold(&mut self, held: &Held) -> Vec<Change> {
        let mut changes = Vec::new();
        let is_later = |item: &Item| held.at.is_some() && item.at > held.at;
        let later = self.items.iter().position(is_later);
        let before = later.map(|at| self.items[at].id.clone());
        for (id, text) in &held.told {
            let (id, at) = (Some(id.clone()), held.at.clone());
            let what = What::Told { text: text.clone() };
            self.insert(id, at, what, before.clone(), &mut changes);
        }
        let what = What::Trouble(Trouble::blocked(&held.whys));
        let id = Some(held.id.clone());
        self.insert(id, held.at.clone(), what, before, &mut changes);
        changes
    }

    /// A hook of the user stopped Claude, with this notice.
    pub fn halt(&mut self, id: String, at: Option<String>, whys: &[String]) -> Vec<Change> {
        let mut changes = Vec::new();
        self.halted(id, at, whys, &mut changes);
        changes
    }

    fn halted(
        &mut self,
        id: String,
        at: Option<String>,
        whys: &[String],
        changes: &mut Vec<Change>,
    ) {
        let what = What::Trouble(Trouble::halted(whys));
        self.add(Some(id), at, what, changes);
    }

    /// The answer ended that hooks stopped.
    fn halts(&mut self, changes: &mut Vec<Change>) {
        if let Some((id, at, whys)) = self.halts.take() {
            self.halted(id, at, &whys, changes);
        }
    }

    /// The last that says that a hook stopped Claude, for one that does not have it yet:
    /// Claude Code gives no reason in what it says, and only keeps it.
    pub fn last_halt(&self, of: &Conversation) -> Option<Item> {
        let is_halt = |item: &&Item| match &item.what {
            What::Trouble(trouble) => trouble.is_halt() && !of.ids.contains(&item.id),
            _ => false,
        };
        self.items.iter().rev().find(is_halt).cloned()
    }

    /// Has an item that was read elsewhere.
    pub fn have(&mut self, item: Item) -> Vec<Change> {
        let mut changes = Vec::new();
        self.add(Some(item.id), item.at, item.what, &mut changes);
        changes
    }

    /// What the user said with these IDs never gets to Claude.
    pub fn unsay(&mut self, ids: &[String]) -> Vec<Change> {
        let mut changes = Vec::new();
        for id in ids {
            self.sent.remove(id);
            self.remove(id, &mut changes);
        }
        changes
    }

    /// Takes in the next line of Claude Code.
    pub fn take(&mut self, text: &str) -> Vec<Change> {
        let mut changes = Vec::new();
        let kind = serde_json::from_str::<Kind>(text);
        let read = kind.and_then(|kind| {
            match (kind.r#type.as_str(), kind.subtype.as_deref()) {
                (
                    "user" | "assistant" | "stream_event" | "attachment" | "queue-operation"
                    | "result",
                    _,
                )
                | ("system", Some("local_command" | "informational")) => {
                    let read = serde_json::from_str(text)
                        .and_then(|line| self.read(&kind.r#type, line, &mut changes));
                    if read.is_err() && kind.r#type == "assistant" {
                        self.unreadable(serde_json::from_str(text)?, &mut changes);
                    }
                    read?;
                }
                ("system", Some("status")) => {
                    let status: Status = serde_json::from_str(text)?;
                    let compacts = status.status.as_deref() == Some("compacting");
                    self.compacts(status.written_at.filter(|_| compacts), &mut changes);
                }
                ("rate_limit_event", _) => {
                    let pays = serde_json::from_str::<Limit>(text)?.is.pays;
                    self.pays = pays.then(|| self.pays.unwrap_or(false));
                }
                ("system", Some("compact_boundary")) => {
                    self.compaction = Some(serde_json::from_str::<Boundary>(text)?.compaction);
                }
                _ => {}
            }
            Ok(())
        });
        // The error can quote the line, which the record may not have.
        if let Err(error) = read {
            log::error!(
                "a line of Claude Code is not as expected ({:?}, at {} of {} bytes)",
                error.classify(),
                error.column(),
                text.len()
            );
        }
        changes
    }

    /// Once, and only when Claude did go on. Claude Code does not keep it, so it is only
    /// there until the conversation is read again.
    fn says_that_it_pays(&mut self, kind: &str, line: &Line, changes: &mut Vec<Change>) {
        if line.is_api_error_message {
            self.pays = None;
        } else if self.pays == Some(false) && ["assistant", "result"].contains(&kind) {
            self.pays = Some(true);
            let id = line.uuid.as_ref().map(|id| format!("{id}-pays"));
            let what = What::Trouble(Trouble::pays());
            self.add(id, line.timestamp.clone(), what, changes);
        }
    }

    fn read(
        &mut self,
        kind: &str,
        mut line: Line,
        changes: &mut Vec<Change>,
    ) -> serde_json::Result<()> {
        if let Some(by) = &line.parent_tool_use_id {
            self.runs |= by.starts_with(RUN);
        }
        if line.sidechain || line.parent_tool_use_id.is_some() {
            return Ok(());
        }
        for id in line.retracted.iter().chain(&line.supersedes) {
            self.remove(id, changes);
        }
        self.says_that_it_pays(kind, &line, changes);
        match (kind, line.message.take()) {
            ("user", Some(message)) => self.user(&line, message.content()?, changes),
            ("assistant", Some(message)) => self.assistant(line, &message, changes)?,
            ("stream_event", _) => self.piece(line, changes),
            // Not with a command that the user typed, which goes back to them.
            ("system", _) if line.prevents => {
                let text = line.content.as_ref().map(Content::text).unwrap_or_default();
                if let Some(why) = text.strip_prefix(HALTED)
                    && self.asked
                    && let Some(id) = line.uuid
                {
                    self.halted(id, line.timestamp, &[why.into()], changes);
                }
            }
            ("system", _) => {
                let text = line.content.as_ref().map(Content::text).unwrap_or_default();
                if line.submitted.is_some() {
                    // A command that is not there, which comes as it was typed.
                    let (name, arguments) = text.split_once(' ').unwrap_or((&text, ""));
                    let images = line.submitted.as_ref().and_then(|id| self.sent_images(id));
                    let parts = command(name, arguments, images.unwrap_or_default());
                    let what = What::Said { parts };
                    self.add(line.submitted, line.timestamp, what, changes);
                } else {
                    let text = output(&text);
                    if line.is_of_command() {
                        self.printed(&line, &text, changes);
                    } else {
                        self.answered(answer(&line, &text), changes);
                    }
                }
            }
            ("result", _) => {
                // The turn is over, also when a hook kept one of the texts that
                // waited together from Claude and the last did not come.
                self.said = Said::default();
                self.is_over = true;
                let answer = self.answer.take();
                self.answered(answer, changes);
            }
            ("attachment", _) => {
                let Some(said) = line.attachment else {
                    return Ok(());
                };
                // What Claude had to say is there when it is one that runs at the end of it.
                if said.r#type == "hook_stopped_continuation"
                    && said.event.as_deref() != Some("Stop")
                    && let (Some(id), Some(Text(why))) = (&line.uuid, &said.message)
                {
                    let new = || (id.clone(), line.timestamp.clone(), Vec::new());
                    let (_, _, whys) = self.halts.get_or_insert_with(new);
                    let why = why.trim().to_string();
                    if !whys.contains(&why) {
                        whys.push(why);
                    }
                    return Ok(());
                }
                if said.r#type == "queued_command"
                    && said.mode.as_deref() == Some("prompt")
                    && let Some(prompt) = said.prompt
                {
                    let id = said.source_uuid.or_else(|| line.uuid.clone());
                    let what = if is_of_no_person(said.origin.as_ref()) {
                        if let Some(id) = id {
                            self.is_told(&id, line.timestamp, &prompt.text(), changes);
                        }
                        return Ok(());
                    } else if said.origin.is_none_or(|origin| origin.kind == "human") {
                        let images = self.images(line.uuid.as_ref(), &prompt);
                        let parts = parts(&prompt.text(), images);
                        self.begins(By::User);
                        What::Said { parts }
                    } else {
                        return Ok(());
                    };
                    self.add(id, line.timestamp, what, changes);
                }
            }
            ("queue-operation", _) => {
                let Some(text) = line.content.map(|content| content.text()) else {
                    return Ok(());
                };
                match line.operation.as_deref() {
                    Some("enqueue") => self.waited.push(text),
                    // Read in the middle of an answer, or taken back.
                    Some("remove") => self.read_one(|waited| waited == text),
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn user(&mut self, line: &Line, content: Content, changes: &mut Vec<Change>) {
        if let Content::Blocks(blocks) = &content {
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
        // A skill has another tag first, or comes as it was typed.
        self.is_command = content.text().starts_with("<command-name>");
        let runs = mem::replace(&mut self.runs, line.meta && content.text().starts_with(RAN));
        // Also what no person says, such as that a command is done that was left running.
        if line.origin.is_some() {
            self.halts(changes);
        }
        self.asked |= line.origin.is_some();
        let is_next = line.prompt.is_some() && self.prompt != line.prompt;
        if is_next {
            self.prompt.clone_from(&line.prompt);
            // A summary comes in the middle of one.
            self.is_over |= !line.summary;
        }
        // The next thing that Claude Code says to Claude has the images of a skill.
        if line.companion
            && let Some(skill) = self.skill.take()
        {
            let images = self.images(line.uuid.as_ref(), &content);
            self.fill(&skill, images, changes);
        }
        // Or it is the summary.
        if (line.meta || line.summary)
            && let Some(compaction) = self.compaction.take()
        {
            self.compacted(line, &compaction, &content.text(), changes);
            return;
        }
        if is_of_no_person(line.origin.as_ref()) {
            self.told(line, &content.text(), changes);
            return;
        }
        // Whatever Claude Code says to Claude is a `user` too.
        if line.meta
            || line.summary
            || line.no_command_ran
            || line
                .origin
                .as_ref()
                .is_some_and(|origin| origin.kind != "human")
        {
            // What a timer tells Claude has no origin.
            if line.origin.is_some() || line.meta && !line.summary && is_next {
                self.begins(By::Other);
            }
            return;
        }
        // What the user says has an origin, and what Claude Code says as the user
        // has none.
        if line.origin.is_none() {
            let text = content.text();
            if INTERRUPTED.contains(&text.as_str()) || text.starts_with("<local-command-std") {
                return;
            }
        }
        self.begins(By::User);
        // What is kept has the same prompt as what it was told before it.
        self.said(line, content, runs && !is_next, changes);
    }

    /// Texts that waited together are kept as one, as the ones of the user are.
    fn told(&mut self, line: &Line, text: &str, changes: &mut Vec<Change>) {
        // It tells Claude so as well.
        if text.starts_with(HALTED) {
            return;
        }
        let text = text.strip_prefix(NOT_OF_USER).unwrap_or(text);
        let texts = find(text, line.merged.len() + 1, &self.waited);
        let ids = line.merged.iter().chain(&line.uuid);
        for (id, text) in ids.zip(texts.unwrap_or_else(|| vec![text.into()])) {
            self.read_one(|waited| waited == text);
            self.is_told(id, line.timestamp.clone(), &text, changes);
        }
    }

    /// The conversation is shorter from here on, for Claude.
    fn compacted(
        &mut self,
        line: &Line,
        compaction: &Compaction,
        text: &str,
        changes: &mut Vec<Change>,
    ) {
        let took = compaction.took;
        self.add(
            line.uuid.clone(),
            line.timestamp.clone(),
            What::Compacted { took },
            changes,
        );
        if let Some(id) = &line.uuid {
            let summary = Output::Text(summary(text).into());
            self.outputs.insert(id.clone(), summary);
            // The name of the command comes after what came of it.
            if compaction.trigger == "manual" {
                self.printed = Some(id.clone());
            }
        }
    }

    fn compacts(&mut self, since: Option<String>, changes: &mut Vec<Change>) {
        // Claude Code can say so again while it does.
        if since.is_some() != self.compacting.is_some() {
            self.compacting = since.clone();
            changes.push(Change::Compacts(since));
        }
    }

    /// The user said it, which ran a skill with an agent of its own if it `runs`.
    fn said(&mut self, line: &Line, content: Content, runs: bool, changes: &mut Vec<Change>) {
        let id = line.uuid.as_ref();
        if id.is_some_and(|id| self.ids.contains(id) && !self.sent.contains(id)) {
            // What it printed is after it already.
            self.printed = None;
            return;
        }
        let at = line.timestamp.clone();

        // Texts that waited together come one by one, and at last all in one,
        // which has the ID of the last. Only that one is kept.
        if at.is_none() {
            let text = content.text();
            let parts = parts(&text, self.images(id, &content));
            self.said.text.push_str(&text);
            self.said.text.push('\n');
            self.said.blocks += match &content {
                Content::Text(_) => 1,
                Content::Blocks(blocks) => blocks.len(),
            };
            self.add(line.uuid.clone(), None, What::Said { parts }, changes);
            return;
        }
        let before = mem::take(&mut self.said);
        let texts = if line.merged.is_empty() {
            None
        } else {
            apart(&content, line.merged.len() + 1, &self.waited)
        };
        if let Some(texts) = texts {
            let mut kept = self.kept_images(id, &content).into_iter();
            let ids = line.merged.iter().chain(&line.uuid);
            for (id, Apart { text, images }) in ids.zip(texts) {
                self.read_one(|waited| waited == text);
                let kept = kept.by_ref().take(images).collect();
                let images = self.sent_images(id).unwrap_or(kept);
                let parts = parts(&text, images);
                self.add(Some(id.clone()), at.clone(), What::Said { parts }, changes);
            }
            return;
        }
        self.ids.extend(line.merged.iter().cloned());
        let images = self.images(id, &content);
        let text = match content {
            Content::Blocks(mut blocks) => {
                blocks.drain(..before.blocks.min(blocks.len()));
                Content::Blocks(blocks).text()
            }
            Content::Text(text) => match text.strip_prefix(&before.text) {
                Some(rest) => rest.into(),
                None => text,
            },
        };

        let has_images = !images.is_empty();
        let runs = runs && text.starts_with('/');
        let parts = if runs {
            let (name, arguments) = name_of(&text);
            command(name, arguments, images)
        } else {
            parts(&text, images)
        };
        let name = match parts.first() {
            Some(Part::Command(name)) => {
                self.read_one(|waited| waited.split_whitespace().next() == Some(name));
                Some(name.clone())
            }
            _ => {
                self.read_one(|waited| waited == text);
                None
            }
        };
        self.skill = id
            .filter(|_| name.is_some() && !runs && !has_images)
            .cloned();
        let is_first = self.items.iter().all(|item| Some(&item.id) == id);
        // What a command printed is said before its name, and kept after it.
        let before = self.printed.take_if(|_| name.is_some());
        let id = line.uuid.clone();
        self.insert(
            id.clone(),
            at.clone(),
            What::Said { parts },
            before,
            changes,
        );
        if name.as_deref() == Some("/clear") && !runs && !is_first {
            let id = id.map(|id| format!("{id}/cleared"));
            self.add(id, at, What::Cleared, changes);
            self.schedules = false;
        }
    }

    fn assistant(
        &mut self,
        line: Line,
        message: &Message,
        changes: &mut Vec<Change>,
    ) -> serde_json::Result<()> {
        if message.model.as_deref() == Some("<synthetic>") {
            let text = message.content()?.text();
            if line.is_api_error_message {
                self.give_up_writing(changes);
                let why = line.error_params.and_then(|params| params.compaction_error);
                let error = line.api_error.or(line.error).unwrap_or_default();
                let what = What::Trouble(match why {
                    Some(why) => Trouble::not_compacted(&why),
                    None => Trouble::answer(&error, text),
                });
                self.add(line.uuid, line.timestamp, what, changes);
            } else if line.is_of_command() {
                let is_new = self.printed(&line, &text, changes);
                // The name of one that is not there does not come.
                if is_new && line.command.is_some() {
                    self.printed = line.uuid;
                }
            } else if line.source.is_some() {
                self.answer = answer(&line, &text);
            }
            // Any other is there for Claude alone.
            return Ok(());
        }
        let parts = message.parts()?;
        let count = parts.len();
        if self.is_over {
            self.begins(By::Other);
        }
        self.turn.is_begun = true;
        for (at, part) in parts.into_iter().enumerate() {
            let id = line.uuid.as_ref().map(|id| part_id(id, at, count));
            let at = line.timestamp.clone();
            let kind = serde_json::from_str(part.get()).map(|kind: Kind| kind.r#type);
            let kind = kind.unwrap_or_default();
            if hako_runner::is_known(&kind) && !["text", "tool_use"].contains(&kind.as_str()) {
                continue;
            }
            let block: Option<Block> = serde_json::from_str(part.get()).ok();
            match (kind.as_str(), block) {
                ("text", Some(block)) if block.text.is_some() => {
                    self.give_up_writing(changes);
                    let text = block.text.unwrap_or_default().0;
                    // Claude Code keeps it, and does not say it.
                    if text.trim().is_empty() {
                        continue;
                    }
                    let what = What::Answer {
                        text,
                        cut: line.aborted,
                    };
                    self.note(&line, id.as_ref());
                    self.add(id, at, what, changes);
                }
                ("tool_use", Some(block)) if block.id.is_some() => {
                    self.give_up_writing(changes);
                    let name = block.name.as_deref().unwrap_or_default();
                    self.schedules |= name == "CronCreate";
                    if let (Some(call), Some(id)) = (tool::of_hako(name, &block), &block.id) {
                        self.calls.insert(id.clone(), call);
                    }
                    if tool::is_quiet(name, &block) {
                        continue;
                    }
                    let what = match name {
                        tool::QUESTION => What::Asked {
                            questions: tool::questions(&block),
                            reply: None,
                        },
                        tool::PLAN => What::Plan {
                            text: tool::plan(&block),
                            reply: None,
                        },
                        _ => What::Step {
                            tool: tool::tool(name, &block, self.folder.as_deref()),
                            end: None,
                        },
                    };
                    self.note(&line, block.id.as_ref());
                    self.add(block.id, at, what, changes);
                }
                _ => {
                    self.note(&line, id.as_ref());
                    self.unknown(id, at, &part, changes);
                }
            }
        }
        Ok(())
    }

    /// The item with this ID is of the line.
    fn note(&mut self, line: &Line, id: Option<&String>) {
        if let (Some(line), Some(id)) = (&line.uuid, id)
            && line != id
        {
            self.of_line
                .entry(line.clone())
                .or_default()
                .push(id.clone());
        }
    }

    /// Claude said something, and no more than that is known.
    fn unreadable(&mut self, line: Unreadable, changes: &mut Vec<Change>) {
        if let Some(message) = line.message
            && !line.sidechain
            && line.parent_tool_use_id.is_none()
        {
            self.unknown(line.uuid, line.timestamp, &message, changes);
        }
    }

    fn unknown(
        &mut self,
        id: Option<String>,
        at: Option<String>,
        raw: &RawValue,
        changes: &mut Vec<Change>,
    ) {
        self.give_up_writing(changes);
        let Some(id) = id.filter(|id| !self.ids.contains(id)) else {
            return;
        };
        let text = unknown::shown(raw);
        // Claude Code asks for an answer once more when there was nothing else in it, and
        // what comes then is mostly the same again.
        if let Some(Item {
            id: last,
            what: What::Unknown,
            ..
        }) = self.items.last()
            && !self.asked
            && let Some(Output::Text(before)) = self.outputs.get_mut(last)
        {
            *before = unknown::joined(before, &text);
            self.ids.insert(id);
            return;
        }
        self.outputs.insert(id.clone(), Output::Text(text));
        self.add(Some(id), at, What::Unknown, changes);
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

    /// A command of Claude Code itself printed something. False when there is no new
    /// item: it was nothing, or Claude Code says it again, as it does after `/compact`.
    fn printed(&mut self, line: &Line, text: &str, changes: &mut Vec<Change>) -> bool {
        let count = self.items.len();
        if !text.is_empty() {
            let command = line.command.as_ref().and_then(|run| run.command.as_deref());
            // It prints nothing when it went well, as there is a summary then.
            let what = if command == Some("compact") {
                What::Trouble(Trouble::not_compacted(text))
            } else {
                What::Printed { text: text.into() }
            };
            self.add(line.uuid.clone(), line.timestamp.clone(), what, changes);
        }
        self.items.len() > count
    }

    /// A skill with an agent of its own answered. That the user stopped a command of Claude
    /// Code itself comes in the same form, and is not shown.
    fn answered(&mut self, answer: Option<Item>, changes: &mut Vec<Change>) {
        if let Some(Item { id, at, what }) = answer.filter(|_| !self.is_command) {
            self.add(Some(id), at, what, changes);
        }
    }

    /// The images in what the user said with this ID.
    fn images(&mut self, id: Option<&String>, content: &Content) -> Vec<Image> {
        let sent = id.and_then(|id| self.sent_images(id));
        sent.unwrap_or_else(|| self.kept_images(id, content))
    }

    /// The ones in what the user said in Hako, where they are still as they were attached.
    fn sent_images(&self, id: &str) -> Option<Vec<Image>> {
        let item = &self.items[self.position(id)?];
        match &item.what {
            What::Said { parts } => Some(images(parts)),
            _ => None,
        }
    }

    /// The ones in the line with this ID that is kept.
    fn kept_images(&mut self, id: Option<&String>, content: &Content) -> Vec<Image> {
        let (Some(id), Some(line)) = (id, &self.line) else {
            return Vec::new();
        };
        let mut images = Vec::new();
        for (before, data) in content.images().enumerate() {
            let Some(About { width, height, .. }) = About::of_base64(&data) else {
                continue;
            };
            let id = format!("{id}-{before}");
            let line = line.clone();
            self.pictures
                .push((id.clone(), Place::Line { line, before }));
            images.push(Image {
                id,
                path: None,
                width,
                height,
            });
        }
        images
    }

    /// Puts the images where their names are in what the user said with this ID.
    fn fill(&mut self, id: &str, images: Vec<Image>, changes: &mut Vec<Change>) {
        let Some(at) = self.position(id).filter(|_| !images.is_empty()) else {
            return;
        };
        let item = &mut self.items[at];
        if let What::Said { parts } = &mut item.what
            && let [Part::Command(name), arguments @ ..] = &parts[..]
        {
            *parts = command(name, &said::text(arguments), images);
            changes.push(Change::Replace(item.clone()));
        }
    }

    /// What was said is read.
    fn read_one(&mut self, is_it: impl Fn(&str) -> bool) {
        if let Some(at) = self.waited.iter().position(|waited| is_it(waited)) {
            self.waited.remove(at);
        }
    }

    /// Takes out the items of the line with this ID.
    fn remove(&mut self, line: &str, changes: &mut Vec<Change>) {
        let ids = self.of_line.remove(line);
        for id in ids.unwrap_or_else(|| vec![line.into()]) {
            if let Some(at) = self.position(&id) {
                self.items.remove(at);
                self.outputs.remove(&id);
                changes.push(Change::Remove(id));
            }
        }
    }

    /// A tool gave something back.
    fn end(&mut self, line: &Line, result: &Block, changes: &mut Vec<Change>) {
        let Some(id) = &result.tool_use_id else {
            return;
        };
        if let Some(call) = self.calls.remove(id) {
            self.called(line, id, call, result, changes);
            return;
        }
        let Some(at) = self.position(id) else {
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
                    created: output.as_ref().is_some_and(Output::created),
                    added: count('+'),
                    removed: count('-'),
                    output: output.as_ref().is_some_and(Output::shows),
                });
                if let Some(output) = output {
                    self.outputs.insert(item.id.clone(), output);
                }
            }
            What::Asked { questions, reply } => {
                let answers = tool::answers(questions, line, result);
                *reply = Some(answers.map_or(Reply::Skipped, Reply::Answers));
            }
            What::Plan { reply, .. } => *reply = Some(tool::plan_reply(line, result)),
            _ => return,
        }
        changes.push(Change::Replace(item.clone()));
    }

    /// The Bot had something done with a worker or a Bot, and can be told of any worker with
    /// it.
    fn called(
        &mut self,
        line: &Line,
        id: &str,
        call: hako_runner::Tool,
        result: &Block,
        changes: &mut Vec<Change>,
    ) {
        let at = &line.timestamp;
        let answer = result.content.as_ref().map(Content::text);
        let mut answer = answer.unwrap_or_default();
        let of = match call {
            hako_runner::Tool::ListBots {}
            | hako_runner::Tool::CreateBot(_)
            | hako_runner::Tool::UpdateBot(_)
            | hako_runner::Tool::MessageBot(_) => {
                // What the Bots are to do is in the first, and can have anything in it.
                let rest = result.content.as_ref().map(Content::rest);
                answer = rest.unwrap_or_default();
                if let hako_runner::Tool::MessageBot(letter) = call {
                    self.sent(line, id, letter.message, result, changes);
                } else if let Some(did) = tool::kept(line) {
                    self.of_bot(did, id.into(), at.clone(), changes);
                }
                None
            }
            hako_runner::Tool::ListSchedules {}
            | hako_runner::Tool::CreateSchedule(_)
            | hako_runner::Tool::UpdateSchedule(_)
            | hako_runner::Tool::DeleteSchedule(_) => {
                // What it is to do can have anything in it.
                let rest = result.content.as_ref().map(Content::rest);
                answer = rest.unwrap_or_default();
                if let Some(did) = tool::kept(line) {
                    self.of_schedule(did, id.into(), at.clone(), changes);
                }
                None
            }
            _ if result.is_error => None,
            hako_runner::Tool::Start(task) => {
                hako_runner::started(&answer).map(|worker| (worker, Did::Started, task.prompt))
            }
            hako_runner::Tool::Message { worker, message } => {
                hako_runner::number(&worker).map(|worker| (worker, Did::Messaged, message))
            }
            hako_runner::Tool::Stop { worker } => {
                hako_runner::number(&worker).map(|worker| (worker, Did::Finished, String::new()))
            }
        };
        if let Some((worker, did, text)) = of {
            self.of(worker, did, text, id.into(), at.clone(), changes);
        }
        self.hear(id, at.clone(), &answer, changes);
    }

    /// The Bot had something for another one, which got it or did not.
    fn sent(
        &mut self,
        line: &Line,
        id: &str,
        text: String,
        result: &Block,
        changes: &mut Vec<Change>,
    ) {
        let Some(sent) = tool::kept::<Sent>(line) else {
            // What is kept says it again.
            if self.line.is_none() {
                let outcome = tool::outcome(line, result);
                log::info!("a message to a Bot was not sent: {outcome:?}");
            }
            return;
        };
        let did = if sent.reply {
            self.turn.replied = true;
            Passed::Replied
        } else {
            Passed::Sent
        };
        let at = line.timestamp.clone();
        let with = (sent.bot, sent.name);
        self.passed(with, did, text, id.into(), at, changes);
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
        if self.sent.remove(&item.id) {
            // It can be a command after all, or none.
            if let Some(position) = self.position(&item.id) {
                self.items[position] = item.clone();
                changes.push(Change::Replace(item));
            }
            return;
        }
        // One that is there already comes again when it is sent again.
        if !self.ids.insert(item.id.clone()) {
            return;
        }
        if before.is_none() && !item.what.is_aside() {
            self.signed_in(&item.what, changes);
        }
        if item.what.is_words() {
            if mem::take(&mut self.asked) {
                self.before = self.words;
            }
            self.words += 1;
            if !matches!(item.what, What::Trouble(_)) {
                self.turn.words.push(item.id.clone());
            }
        }
        let position = before.as_deref().and_then(|id| self.position(id));
        self.items
            .insert(position.unwrap_or(self.items.len()), item.clone());
        changes.push(Change::Add { item, before });
    }

    /// Something comes after the line that says that the user is not signed in, which is
    /// not worth a line any more. What is said again right after it is there only once.
    fn signed_in(&mut self, next: &What, changes: &mut Vec<Change>) {
        if !self.trouble().is_some_and(Trouble::is_signed_out) {
            return;
        }
        let Some(last) = self.last_before(self.items.len()) else {
            return;
        };
        let is_again =
            |at: &usize| matches!(next, What::Said { .. }) && self.items[*at].what == *next;
        let again = self.last_before(last).filter(is_again);
        for at in [Some(last), again].into_iter().flatten() {
            changes.push(Change::Remove(self.items.remove(at).id));
        }
    }

    /// Where the last item before `end` is that is not from a worker.
    fn last_before(&self, end: usize) -> Option<usize> {
        self.items[..end]
            .iter()
            .rposition(|item| !item.what.is_aside())
    }

    /// What the user said right before the last item, as they typed it. Claude has what they
    /// said before that too, and sees that there is no answer to it.
    pub fn unread(&self) -> Option<Vec<Part>> {
        let last = self.last_before(self.items.len())?;
        match &self.items[self.last_before(last)?].what {
            What::Said { parts } => Some(said::typed(parts)),
            _ => None,
        }
    }

    /// Where the item with this ID is. The ones asked for are near the end.
    fn position(&self, id: &str) -> Option<usize> {
        self.items.iter().rposition(|item| item.id == id)
    }
}

/// The ID of a part of an answer, of which the line with the ID `line` has `count`. Claude
/// Code keeps an answer in one line when it did not come in pieces, but says each part in a
/// line of its own, with this ID.
fn part_id(line: &str, at: usize, count: usize) -> String {
    match line.get(..24) {
        Some(start) if count > 1 => format!("{start}{at:012x}"),
        _ => line.into(),
    }
}

/// Whether Hako said it: for a Bot to its worker or to another one, to a Bot of its workers, or
/// as the time of a schedule came. Nothing else that no person says has the first origin, and
/// what Claude Code does at set times itself has the second one too, but no words of Hako.
fn is_of_no_person(origin: Option<&Origin>) -> bool {
    origin.is_some_and(|Origin { kind, subkind }| {
        kind == "unclassified" || subkind.as_deref() == Some("scheduled-trigger")
    })
}

/// When Claude Code said a line.
pub fn said_at(line: &str) -> Option<String> {
    let when: When = serde_json::from_str(line).ok()?;
    when.timestamp.or(when.written_at)
}

/// The summary in what Claude Code tells Claude of what was said before, which has words
/// for Claude alone around it.
fn summary(text: &str) -> &str {
    let text = text
        .split_once("</system-reminder>\n")
        .map_or(text, |(_, text)| text);
    let text = text.strip_prefix("Summary:\n").unwrap_or(text);
    text.rsplit_once("\n\nIf you need specific details from before compaction")
        .map_or(text, |(text, _)| text)
}

/// What Claude Code says as the user when the user stops it.
const INTERRUPTED: [&str; 2] = [
    "[Request interrupted by user]",
    "[Request interrupted by user for tool use]",
];

/// What the lines of a skill with an agent of its own start with, as the tool that they are of,
/// when the user ran it. They come right before what the user said, once it is over.
const RUN: &str = "forked-command-";

/// What Claude Code tells Claude in what it keeps, right before each thing that the user ran.
const RAN: &str = "<local-command-caveat>";

/// What is before the reason when a hook has Claude not answer to what was said.
const HALTED: &str = "Operation stopped by hook: ";

/// What Claude Code puts before what no person said, in what it keeps.
const NOT_OF_USER: &str = "[MESSAGE FROM NON-USER SOURCE - NOT USER INPUT]\n";

/// One of the texts that waited together, and how many images are in it.
#[derive(Default)]
struct Apart {
    text: String,
    images: usize,
}

/// The `count` texts that `content` was made of. As a text it has a line break
/// between them, and `waited` has each, among others that may be there still. In
/// blocks there is one at the end of each but the last. Nothing tells where one ends
/// whose last part is an image.
fn apart(content: &Content, count: usize, waited: &[String]) -> Option<Vec<Apart>> {
    let blocks = match content {
        Content::Text(text) => {
            let texts = find(text, count, waited)?.into_iter();
            return Some(texts.map(|text| Apart { text, images: 0 }).collect());
        }
        Content::Blocks(blocks) => blocks,
    };
    let mut all = vec![Apart::default()];
    let mut after_text = false;
    for block in blocks {
        let is_image = block.r#type == "image";
        let mut last = all.pop()?;
        // The name of an image is right before it.
        if after_text && (!is_image || last.text.ends_with('\n')) {
            if last.text.ends_with('\n') {
                last.text.pop();
            }
            all.push(mem::take(&mut last));
        }
        if is_image {
            last.images += 1;
        } else {
            last.text.push_str(&block.text.as_ref()?.0);
        }
        all.push(last);
        after_text = !is_image;
    }
    (all.len() == count).then_some(all)
}

/// The `count` ones of `waited`, in their order, that make up `text`.
fn find(text: &str, count: usize, waited: &[String]) -> Option<Vec<String>> {
    waited.iter().enumerate().find_map(|(at, next)| {
        // The same text again would not do either.
        if waited[..at].contains(next) {
            return None;
        }
        let rest = text.strip_prefix(next.as_str())?;
        if count == 1 {
            return rest.is_empty().then(|| vec![next.clone()]);
        }
        let after = find(rest.strip_prefix('\n')?, count - 1, &waited[at + 1..])?;
        Some([vec![next.clone()], after].concat())
    })
}

/// The parts of what the user said. Claude Code puts a command in tags, and has
/// nothing before them.
fn parts(text: &str, images: Vec<Image>) -> Vec<Part> {
    match between(text, "command-name").filter(|_| text.starts_with("<command-")) {
        Some(name) => {
            let arguments = between(text, "command-args").unwrap_or_default();
            command(name, arguments, images)
        }
        None => said::parts(text, images),
    }
}

/// The same for what the user typed, which has no tags yet.
fn typed(text: &str, images: Vec<Image>) -> Vec<Part> {
    let (name, arguments) = name_of(text);
    let is_command = name.strip_prefix('/').is_some_and(|name| {
        let is_in_names = |char: char| char.is_ascii_alphanumeric() || "-_:".contains(char);
        !name.is_empty() && name.chars().all(is_in_names)
    });
    if is_command {
        command(name, arguments, images)
    } else {
        said::parts(text, images)
    }
}

/// The name of a command as it was typed, and what comes after it.
fn name_of(text: &str) -> (&str, &str) {
    text.split_once(char::is_whitespace).unwrap_or((text, ""))
}

fn command(name: &str, arguments: &str, images: Vec<Image>) -> Vec<Part> {
    let mut parts = vec![Part::Command(name.into())];
    parts.extend(said::parts(arguments, images));
    parts
}

fn images(parts: &[Part]) -> Vec<Image> {
    let images = parts.iter().filter_map(|part| match part {
        Part::Image(image) => Some(image.clone()),
        _ => None,
    });
    images.collect()
}

/// The image, in base64, that has this many `before` it in a line that is kept.
pub fn image_in(line: &[u8], before: usize) -> Option<String> {
    let line: Line = serde_json::from_slice(line).ok()?;
    let prompt = line.attachment.and_then(|said| said.prompt);
    let said = line.message.and_then(|message| message.content().ok());
    let content = said.or(prompt)?;
    content.images().nth(before)
}

/// What came of a command, in what is kept of it, as Claude Code says it: what is kept has
/// its own tags escaped in there, and the spaces around it.
fn output(kept: &str) -> String {
    let text = between(kept, "local-command-stdout")
        .or_else(|| between(kept, "local-command-stderr"))
        .unwrap_or_default();
    let text = text.replace("&lt;", "<").replace("&gt;", ">");
    text.replace("&amp;", "&").trim().into()
}

/// What a skill with an agent of its own answered, if it is anything. Claude Code says and
/// keeps it with the same ID, as if a command had printed it.
fn answer(line: &Line, text: &str) -> Option<Item> {
    let id = line.uuid.clone().filter(|_| !text.is_empty())?;
    let text = text.into();
    Some(Item {
        id,
        at: line.timestamp.clone(),
        what: What::Answer { text, cut: false },
    })
}

fn between<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("<{tag}>"))?;
    let (inside, _) = rest.rsplit_once(&format!("</{tag}>"))?;
    Some(inside)
}

#[cfg(test)]
mod tests {
    mod bots;
    mod hooks;
    mod messages;
    mod schedules;
    mod unknown;
    mod workers;

    use super::super::asked::Became;
    use super::super::picture::Pictures;
    use super::question::Wanted;
    use super::*;
    use crate::testing::Folder;

    /// What the real Claude Code 2.1.352 said and kept of the same conversations,
    /// with a server that stands in for the model. What is long and never read is
    /// cut out of the lines.
    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src/features/bots/conversation/fixtures")
            .join(format!("{name}.jsonl"))
    }

    fn kept(names: &[&str]) -> Conversation {
        let files: Vec<_> = names.iter().map(|name| fixture(name)).collect();
        let files: Vec<_> = files.into_iter().map(Some).collect();
        Conversation::kept(&files, Some(Path::new("/bot"))).unwrap()
    }

    #[test]
    fn knows_whether_something_is_done_at_set_times() {
        let used = |name: &str| {
            let mut conversation = Conversation::default();
            conversation.take(&format!(
                r#"{{"type":"assistant","uuid":"1","message":{{"content":[{{"type":"tool_use","id":"2","name":"{name}","input":{{}}}}]}}}}"#
            ));
            conversation.schedules()
        };
        assert!(used("CronCreate") && !used("CronList"));
    }

    #[test]
    fn puts_what_a_server_asked_below_what_there_was_then() {
        let at = |second: u32| format!("2026-12-24T03:07:{second:02}.000Z");
        let item = |second: u32, what| Item {
            id: second.to_string(),
            at: Some(at(second)),
            what,
        };
        let tool = Tool::Other { name: "a".into() };
        let step = What::Step { tool, end: None };
        let answer = What::Answer {
            text: "a".into(),
            cut: false,
        };
        let said = What::Said {
            parts: vec!["a".into()],
        };
        let asked = |second: u32| Asked {
            of: "a".into(),
            id: format!("asked {second}"),
            at: at(second),
            what: OfServer {
                server: "a".into(),
                message: "b".into(),
                wanted: Wanted::Confirmation,
                became: Became::Accepted,
            },
        };
        let mut conversation = Conversation {
            items: vec![
                item(10, answer.clone()),
                item(20, step),
                item(25, said),
                item(30, answer),
            ],
            ..Default::default()
        };
        conversation.put_in(&[asked(5), asked(15), asked(26), asked(27), asked(31)]);
        let ids: Vec<_> = conversation.items.iter().map(|item| &*item.id).collect();
        // The first was before all that is left of it.
        let expected = [
            "10", "asked 15", "20", "asked 26", "asked 27", "25", "30", "asked 31",
        ];
        assert_eq!(ids, expected);
    }

    /// The conversation, and the items of a page that only followed the changes.
    fn followed<'a>(lines: impl IntoIterator<Item = &'a str>) -> (Conversation, Vec<Item>) {
        let mut conversation = Conversation::default();
        let mut page: Vec<Item> = Vec::new();
        let mut writing = String::new();
        let mut compacting = None;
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
                    Change::Remove(id) => {
                        page.remove(at(&id));
                    }
                    Change::Writes(text) => writing.push_str(&text),
                    Change::Written => writing.clear(),
                    Change::Compacts(since) => compacting = since,
                }
            }
            assert_eq!(writing, conversation.writing());
            assert_eq!(compacting.as_deref(), conversation.compacting());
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
                        Part::Image(image) => {
                            let name = image.path.as_deref().unwrap_or_default();
                            format!("<{name} {}x{}>", image.width, image.height)
                        }
                        Part::File(file) => format!("<{}>", file.path),
                    });
                    format!("> {}", parts.collect::<Vec<_>>().join(" "))
                }
                What::Told { text } => format!(">> {}", short(text)),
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
                What::Plan { text, reply } => format!("plan {text:?} {reply:?}"),
                What::Server(of) => format!("{:?}", of.became),
                What::Worker { worker, did, .. } => format!("w{worker} {did:?}"),
                What::Message { name, did, .. } => format!("{name} {did:?}"),
                What::Bot {
                    name,
                    before,
                    created,
                    added,
                    removed,
                    ..
                } => format!("{name} {before:?} {created} +{added} -{removed}"),
                What::Schedule {
                    name,
                    before,
                    did,
                    when,
                    ..
                } => format!("{name} {before:?} {did:?} {when}"),
                What::Scheduled { name, due, .. } => format!("{name} {due}"),
                What::Printed { text } => {
                    format!("printed {}", text.lines().next().unwrap_or_default())
                }
                What::Unknown => "?".into(),
                What::Compacted { took } => format!("compacted {took:?}"),
                What::Cleared => "---".into(),
                What::Trouble(trouble) => {
                    format!("! {} {:?}", trouble.says, trouble.why.as_deref())
                }
            })
            .collect()
    }

    #[test]
    fn looks_the_same_while_claude_works_and_after_hako_was_opened_again() {
        for (lines, files) in [
            ("work.live", &["work.kept"][..]),
            ("asks.live", &["asks.kept"]),
            ("plan.live", &["plan.kept"]),
            ("queue.live", &["queue.kept"]),
            ("clear.live", &["clear-1.kept", "clear-2.kept"]),
            ("compact.live", &["compact.kept"]),
            ("skill.live", &["skill.kept"]),
            ("stopped.live", &["stopped.kept"]),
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
            // One command is not there, and does not come back when it is said.
            let mut items = timeless(&kept.items);
            items.retain(|item| {
                let there = conversation.ids.contains(&item.id);
                assert!(there || words(std::slice::from_ref(item)) == ["> [/help]"]);
                there
            });
            assert_eq!(timeless(&conversation.items), items);
            assert_eq!(conversation.items, page, "{lines}");
            assert_eq!(conversation.outputs, kept.outputs, "{lines}");
        }
    }

    #[test]
    fn has_each_image_where_the_user_put_it() {
        let mut kept = kept(&["images.kept"]);
        assert_eq!(
            words(&kept.items)
                .iter()
                .filter(|item| item.starts_with('>'))
                .collect::<Vec<_>>(),
            [
                "> 一覧、 < 30x20>  は下が切れてる。 </a b/ui [1].png 40x20>",
                "> [/release-note] 0.6.0  < 50x20>  を見て",
                "> /Users/a を  < 60x20>",
                "> [/context] < 70x20>",
                "> CALL [[\"Bash\",{\"command\":\"sleep 2; echo hi\"}]]",
                "> 途中  < 80x20>  後",
                "> SLOWTEXT",
                "> ひとつ  < 90x20>  と",
                "> ふたつ",
                "> < 100x20>",
                "> SLOWTEXT",
                // Claude Code has them as one, and nothing in it says where one ends.
                "> < 110x20> まとめて",
            ]
        );

        // Each is read again from where it is kept.
        let folder = Folder::new();
        let pictures = Pictures::new(folder.join("attached"), &HashSet::new());
        pictures.add(kept.take_pictures());
        let mut count = 0;
        for item in &kept.items {
            let What::Said { parts } = &item.what else {
                continue;
            };
            for image in images(parts) {
                let (_, data) = pictures.read(&image.id).unwrap();
                assert_eq!(About::of(&data).unwrap().width, image.width);
                count += 1;
            }
        }
        assert_eq!(count, 9);
    }

    /// Claude Code says less of them while it works than it keeps.
    #[test]
    fn the_images_stay_as_they_were_attached() {
        let lines = std::fs::read_to_string(fixture("images.live")).unwrap();
        let mut conversation = Conversation::default();
        let sent = |parts: &[Part]| {
            let images = images(parts).into_iter();
            images.map(|image| image.id).collect::<Vec<_>>()
        };
        for item in kept(&["images.kept"]).items {
            if let What::Said { parts } = &item.what {
                conversation.say(&item.id, parts);
            }
        }
        let before: Vec<_> = conversation.items.clone();
        for line in lines.lines() {
            conversation.take(line);
        }
        for item in before {
            let What::Said { parts } = &item.what else {
                panic!("{item:?}");
            };
            let now = &conversation.items[conversation.position(&item.id).unwrap()].what;
            let What::Said { parts: now } = now else {
                panic!("{now:?}");
            };
            assert_eq!(sent(now), sent(parts));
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
                r#"Write { path: "/tmp/bots/hako/a.txt" } Some((Done, 2, 0))"#,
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
                r#"! Claude からエラーが返りました。 Some("API Error: 400 だめ")"#,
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
                "Error: No such tool available: NoSuch",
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
                r#"["消しますか？", "いつ？"] Some(Answers([["残す"], ["来週"]]))"#,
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
                "> 並べて拒否",
                "やります。",
                r#"Run { command: "git push --force" } Some((Refused, 0, 0))"#,
                r#"Run { command: "sleep 1" } Some((NotRun, 0, 0))"#,
                "> いくつも",
                "やります。",
                r#"["消しますか？", "いつ？"] Some(Answers([["消す", "残す"], ["今"]]))"#,
                "はい、終わりました。",
                "> もういちど",
                "はい、終わりました。",
            ]
        );
    }

    #[test]
    fn shows_what_became_of_a_plan() {
        // In between, Claude wrote the plan down, and says that it does.
        let mut plan = words(&kept(&["plan.kept"]).items);
        plan.retain(|words| words != "やります。");
        assert_eq!(
            plan,
            [
                "> 承認",
                r##"plan "# 計画\n\n1. a" Some(Approved)"##,
                "はい、終わりました。",
                "> 返信",
                r##"plan "# 計画\n\n1. a" Some(Replied)"##,
                "> a はやめて",
                "はい、終わりました。",
                "> 中止",
                r##"plan "# 計画\n\n1. a" Some(Stopped)"##,
            ]
        );
    }

    /// It says that it is not in the plan mode, or that there is a mistake in it.
    #[test]
    fn a_plan_that_the_user_never_saw_was_not_stopped() {
        let lines = [
            r##"{"type":"assistant","uuid":"1","message":{"content":[{"type":"tool_use","id":"a","name":"ExitPlanMode","input":{"plan":"# a"}}]}}"##,
            r#"{"type":"user","uuid":"2","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true,"content":"You are not in plan mode."}]}}"#,
        ];
        let (_, page) = followed(lines);
        assert_eq!(words(&page), [r##"plan "# a" Some(Failed)"##]);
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
                // Another one was said between these, and taken back.
                "> LONG 取り消す",
                "原因は2つありました",
                "> A",
                "> CC",
                "はい、終わりました。",
                "> [/help]",
                "printed /help isn't available in this environment.",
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

    /// When a worker is opened, some of what Hako Bots has is in what Claude Code keeps
    /// too, however far that got.
    #[test]
    fn stays_as_it_is_when_a_line_that_was_kept_comes_again() {
        for name in [
            "work", "asks", "plan", "queue", "compact", "skill", "stopped", "worker",
        ] {
            let read = |kind| std::fs::read_to_string(fixture(&format!("{name}.{kind}"))).unwrap();
            let (file, lines) = (read("kept"), read("live"));
            let file: Vec<_> = file.lines().collect();
            let whole = Conversation::kept(&[Some(fixture(&format!("{name}.kept")))], None);
            let whole = whole.unwrap().items;
            // Not of what Claude Code itself says to Claude, such as a skill.
            let is_told = |item: &Item| matches!(item.what, What::Told { .. });
            assert_eq!(whole.iter().any(is_told), name == "worker", "{name}");
            // Hako Bots has what came since the last answer ended.
            let ends = lines.lines().enumerate();
            let ends = ends.filter(|(_, line)| line.contains(r#""state":"idle""#));
            let answers = ends.map(|(at, _)| {
                let lines = lines.lines().take(at + 1);
                (at + 1, followed(lines).1)
            });
            let answers: Vec<_> = answers.collect();
            for count in 0..=file.len() {
                let mut conversation = Conversation {
                    of_worker: true,
                    ..Conversation::default()
                };
                for line in &file[..count] {
                    conversation.take(line);
                }
                let is_there = |item: &Item| {
                    let mut items = conversation.items.iter();
                    items.any(|one| (&one.id, &one.what) == (&item.id, &item.what))
                };
                let is_in = |(_, items): &&(usize, Vec<Item>)| items.iter().all(is_there);
                let from = answers.iter().rfind(is_in).map_or(0, |(from, _)| *from);
                for line in lines.lines().skip(from) {
                    conversation.take(line);
                }
                let what = format!("{name} {count}");
                // Claude Code does not say what was said to it, but Hako knows that.
                let is_there = |item: &&Item| conversation.ids.contains(&item.id);
                let (expected, missing): (Vec<_>, Vec<_>) =
                    whole.iter().cloned().partition(|item| is_there(&item));
                let is_known =
                    |item: &Item| matches!(item.what, What::Said { .. } | What::Told { .. });
                assert!(missing.iter().all(is_known), "{what} {:?}", words(&missing));
                assert_eq!(words(&conversation.items), words(&expected), "{what}");
                assert_eq!(conversation.writing(), "");
            }
        }
    }

    #[test]
    fn a_worker_shows_what_its_bot_says_to_it() {
        let file = [Some(fixture("worker.kept"))];
        let kept = Conversation::kept(&file, None).unwrap();
        let shown = [
            ">> ログインを直してください",
            "ok 5faf",
            "> RUN:sleep 2;; 途中",
            "Run { command: \"sleep 2\" } Some((Done, 0, 0))",
            ">> テストも足して",
            ">> CI も見て",
            "> 急がなくていい",
            "ok",
            "> SLOW ゆっくり",
            "0 1 2 3 4 ",
            ">> ひとつ目",
            ">> ふたつ目",
            "ok",
        ];
        let start = |words: &[String]| -> Vec<String> {
            let is_said = |words: &&String| words.contains('>') || words.starts_with('0');
            words.iter().filter(is_said).cloned().collect()
        };
        let expected: Vec<String> = shown.map(String::from).to_vec();
        assert_eq!(start(&words(&kept.items)), start(&expected));
        assert_eq!(kept.items.len(), shown.len());

        // Hako says what Claude Code only tells the ID of.
        let lines = std::fs::read_to_string(fixture("worker.live")).unwrap();
        let mut live = Conversation {
            of_worker: true,
            ..Conversation::default()
        };
        for line in lines.lines() {
            let read: serde_json::Value = serde_json::from_str(line).unwrap();
            let is_it = |item: &&Item| read["command_uuid"] == item.id;
            if read["state"] == "started"
                && let Some(item) = kept.items.iter().find(is_it)
                && let What::Told { text } = &item.what
            {
                live.tell(&item.id, None, text);
            }
            live.take(line);
        }
        let ids = |conversation: &Conversation| -> Vec<_> {
            let items = conversation.items.iter();
            items
                .map(|item| (item.id.clone(), item.what.clone()))
                .collect()
        };
        assert_eq!(ids(&live), ids(&kept));

        // To a Bot it is nothing, as it is not of a worker or another Bot.
        let of_bot = Conversation::kept(&file, Some(Path::new("/bot"))).unwrap();
        assert!(!format!("{:?}", of_bot.items).contains("ひとつ目"));
    }

    #[test]
    fn a_line_parts_what_was_said_before_clear() {
        let after = [
            "> [/clear]",
            "> あと",
            "はい、終わりました。",
            "> [/compact]",
            "compacted Some(104)",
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
        let files = [Some("work.kept"), None, Some("clear-2.kept")].map(|name| name.map(fixture));
        assert_eq!(
            words(
                &Conversation::kept(&files, Some(Path::new("/bot")))
                    .unwrap()
                    .items
            ),
            after
        );
        let files = [Some(fixture("clear-1.kept")), None];
        assert_eq!(
            Conversation::kept(&files, Some(Path::new("/bot")))
                .unwrap()
                .items
                .len(),
            2
        );
    }

    #[test]
    fn has_nothing_twice_that_was_said_again_after_signing_in() {
        let mut number = 0;
        let mut said = |text: &str| {
            number += 1;
            let id = number.to_string();
            (id, text.to_string())
        };
        let out = |id: &str| {
            format!(
                r#"{{"type":"assistant","uuid":"{id}","message":{{"role":"assistant","model":"<synthetic>","content":[{{"type":"text","text":"a"}}]}},"is_api_error_message":true,"error":"authentication_failed"}}"#
            )
        };
        let answer = r#"{"type":"assistant","uuid":"b","message":{"role":"assistant","content":[{"type":"text","text":"b"}]}}"#;
        let mut talk = Conversation::default();
        let mut say = |talk: &mut Conversation, text: &str| {
            let (id, text) = said(text);
            talk.say(&id, &[text.as_str().into()])
        };
        say(&mut talk, "/a 一 二");
        say(&mut talk, "三");
        talk.take(&out("o1"));
        assert_eq!(talk.unread(), Some(vec!["三".into()]));
        let changes = say(&mut talk, "三");
        assert_eq!(changes.len(), 3, "{changes:?}");
        assert_eq!(words(&talk.items), ["> [/a] 一 二", "> 三"]);
        // Something else was said instead, also what was said before.
        talk.take(&out("o2"));
        say(&mut talk, "/a 一 二");
        let shown = ["> [/a] 一 二", "> 三", "> [/a] 一 二"];
        assert_eq!(words(&talk.items), shown);
        // Claude Code tried once more by itself.
        talk.take(&out("o3"));
        talk.take(&out("o4"));
        assert_eq!(talk.items.len(), 4);
        assert_eq!(talk.unread(), Some(vec!["/a 一 二".into()]));
        // It was in the middle of something.
        talk.take(answer);
        talk.take(&out("o5"));
        assert_eq!(talk.unread(), None);
        say(&mut talk, "続けて");
        assert_eq!(words(&talk.items)[3..], ["b", "> 続けて"]);
    }

    #[test]
    fn says_once_that_it_goes_on_for_more_than_the_plan() {
        let limit = |pays: bool| {
            format!(
                r#"{{"type":"rate_limit_event","rate_limit_info":{{"status":"rejected","isUsingOverage":{pays}}}}}"#
            )
        };
        let answer = |id: &str| {
            format!(
                r#"{{"type":"assistant","uuid":"{id}","message":{{"role":"assistant","content":[{{"type":"text","text":"{id}"}}]}}}}"#
            )
        };
        let over = r#"{"type":"assistant","uuid":"e","message":{"role":"assistant","model":"<synthetic>","content":[{"type":"text","text":"a"}]},"is_api_error_message":true,"api_error":"usage_limit_reached"}"#;
        let ends = |id: &str| format!(r#"{{"type":"result","uuid":"{id}"}}"#);
        let mut talk = Conversation::default();
        for line in [
            // It got no answer.
            limit(true),
            over.into(),
            ends("r0"),
            answer("a"),
            limit(true),
            ends("r1"),
            limit(true),
            answer("b"),
            ends("r2"),
            limit(false),
            answer("c"),
        ] {
            talk.take(&line);
        }
        let pays = "! プランの上限に達しました。追加料金で続けています。 None";
        let over = "! Claude のプランの上限に達しました。 None";
        assert_eq!(words(&talk.items), [over, "a", pays, "b", "c"]);
        talk.take(&limit(true));
        talk.take(&ends("r3"));
        assert_eq!(talk.items.len(), 6);
        assert_eq!(talk.trouble(), None);
    }

    #[test]
    fn shows_that_the_conversation_was_made_shorter_or_why_not() {
        let compact = kept(&["compact.kept"]);
        let shown = words(&compact.items);
        let shown: Vec<_> = shown
            .iter()
            .filter(|words| *words != "はい、終わりました。")
            .collect();
        assert_eq!(
            shown,
            [
                "> [/compact]",
                r#"! コンテキストを圧縮できませんでした。 Some("No messages to compact")"#,
                "> まえ",
                "> [/compact] 名前を残して",
                "compacted Some(4219)",
                "> [/compact]",
                r#"! コンテキストを圧縮できませんでした。 Some("Not enough messages to compact.")"#,
                "> つづき",
                "> [/compact]",
                r#"! コンテキストを圧縮できませんでした。 Some("API Error: 400 bad thing")"#,
                // The plan is used up, and then what was paid for besides.
                "> [/compact]",
                "! Claude のプランの上限に達しました。 None",
                "> [/compact]",
                "! Claude のプランの上限に達しました。 None",
                // It was stopped.
                "> [/compact]",
                "> MID 1",
                // From here on, Claude Code does it on its own.
                "> 自動",
                "compacted Some(4213)",
                "> [/note] 0.6.0",
                "> MID TOOL",
                r#"Run { command: "echo hi" } Some((Done, 0, 0))"#,
                "compacted Some(4214)",
                "> MID 2",
                // It could not, and Claude went on without it.
                "> 続く",
                "> BIG 1",
                "> 止まる",
                r#"! コンテキストを圧縮できませんでした。 Some("API Error: 400 bad thing")"#,
                "> 上限",
                "! Claude のプランの上限に達しました。 None",
                "> 長すぎる",
                "compacted Some(4212)",
                r#"! Claude からエラーが返りました。 Some("Prompt is too long")"#,
                "> おわり",
            ]
        );

        let summary = "1. Primary Request and Intent:\n   設定画面のアプリ一覧を名前順にする。\n\n\
            2. Key Technical Concepts:\n   - Tauri 2\n   - `launcher.rs`\n\n\
            3. Next Step:\n   テストを足す。";
        let summaries: Vec<_> = compact
            .items
            .iter()
            .filter(|item| matches!(item.what, What::Compacted { .. }))
            .map(|item| compact.output(&item.id).unwrap().clone())
            .collect();
        assert_eq!(summaries, vec![Output::Text(summary.into()); 4]);
        // One without the word that the others begin with.
        let clear = kept(&["clear-2.kept"]);
        let summary = clear.items.iter().find_map(|item| clear.output(&item.id));
        assert_eq!(summary, Some(&Output::Text("はい、終わりました。".into())));
    }

    #[test]
    fn says_since_when_the_conversation_is_being_made_shorter() {
        let status = |status: &str, at: &str| {
            format!(
                r#"{{"type":"system","subtype":"status","status":{status},"written_at":"{at}"}}"#
            )
        };
        let begins = status(r#""compacting""#, "1");
        let (mut conversation, _) = followed([begins.as_str(), &status(r#""compacting""#, "2")]);
        assert_eq!(conversation.compacting(), Some("1"));
        assert_eq!(
            conversation.take(&status("null", "3")),
            [Change::Compacts(None)]
        );
        assert_eq!(conversation.take(&status(r#""requesting""#, "4")), []);

        // Claude Code ends in the middle of it, and says nothing of that.
        conversation.take(&begins);
        assert_eq!(conversation.end_all(&[]), [Change::Compacts(None)]);
        assert_eq!(conversation.compacting(), None);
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
                "> 終える",
                "やります。",
                r#"Run { command: "sleep 20" } Some((Stopped, 0, 0))"#,
            ]
        );
    }

    #[test]
    fn all_that_was_on_its_way_ends_with_claude_code() {
        let lines = std::fs::read_to_string(fixture("asks.live")).unwrap();
        // Up to a question, and up to a command that waits for an answer.
        for (count, last) in [
            (1, r#"["消しますか？", "いつ？"] Some(Skipped)"#),
            (
                3,
                r#"Run { command: "git push --force" } Some((Stopped, 0, 0))"#,
            ),
        ] {
            let mut asked = 0;
            let (mut conversation, mut page) = followed(lines.lines().take_while(|line| {
                asked += usize::from(line.contains(r#""type":"control_request""#));
                asked < count
            }));
            let changes = conversation.end_all(&[]);
            let [Change::Replace(item)] = &changes[..] else {
                panic!("{changes:?}")
            };
            *page.last_mut().unwrap() = item.clone();
            assert_eq!(words(&page).last().unwrap(), last);
            assert_eq!(conversation.items, page);
            assert_eq!(conversation.end_all(&[]), []);
        }

        let (mut conversation, _) = followed([PIECE]);
        assert_eq!(conversation.end_all(&[]), [Change::Written]);
    }

    #[test]
    fn a_page_gets_the_last_items_and_then_the_ones_before() {
        let work = kept(&["work.kept"]);
        let all = &work.items;
        assert_eq!(work.items(None, 5), &all[all.len() - 5..]);
        assert_eq!(work.items(Some(&all[4].id), 3), &all[1..4]);
        assert_eq!(work.items(Some(&all[1].id), 3), &all[..1]);
        assert_eq!(work.items(None, 1000), &all[..]);
        assert_eq!(work.items(Some("gone"), 3), &[]);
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

    /// What was said, as the user said it to a Claude Code that works.
    fn say(id: &str, at: &str, content: &str) -> String {
        format!(
            r#"{{"type":"user","uuid":"{id}",{at}"origin":{{"kind":"human"}},"message":{{"content":{content}}}}}"#
        )
    }

    const AT: &str = r#""timestamp":"t","#;

    #[test]
    fn a_stop_after_an_answer_does_not_cut_it() {
        let (_, page) = followed([
            r#"{"type":"assistant","uuid":"1","message":{"content":[{"type":"text","text":"a"}]}}"#,
            r#"{"type":"user","uuid":"2","timestamp":"t","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#,
        ]);
        assert_eq!(words(&page), ["a"]);
    }

    #[test]
    fn what_the_user_says_can_look_like_what_claude_code_says() {
        for text in [
            "[Request interrupted by user]",
            "<local-command-stdout>a</local-command-stdout>",
            "a <command-name>/b</command-name> c",
        ] {
            let (_, page) = followed([say("1", AT, &format!("{text:?}")).as_str()]);
            assert_eq!(words(&page), [format!("> {text}")]);
        }
    }

    #[test]
    fn a_model_that_hako_set_is_not_what_the_user_says() {
        let line = |id: &str, more: &str| {
            let content = "<command-name>/model</command-name><command-args>opus</command-args>";
            format!(
                r#"{{"type":"user","uuid":"{id}",{AT}{more}"message":{{"content":"{content}"}}}}"#
            )
        };
        let (_, page) = followed([
            line("1", "").as_str(),
            &line("2", r#""noCommandRan":true,"#),
            r#"{"type":"user","uuid":"3","timestamp":"t","message":{"content":"<local-command-stdout>Set model to `opus`</local-command-stdout>"}}"#,
        ]);
        assert_eq!(words(&page), ["> [/model] opus"]);
    }

    #[test]
    fn what_is_sent_twice_is_said_once() {
        let again = say("1", "", r#""a""#);
        let (_, page) = followed([
            say("1", AT, r#""a""#).as_str(),
            &again,
            &say("2", AT, r#""a\nb""#),
        ]);
        assert_eq!(words(&page), ["> a", "> a|b"]);
    }

    #[test]
    fn texts_that_waited_together_are_apart_in_blocks_too() {
        let (a, b) = (
            r#"{"type":"text","text":"a"}"#,
            r#"{"type":"text","text":"b"}"#,
        );
        let image = r#"{"type":"image","source":{}}"#;
        let (_, page) = followed([
            say("1", "", &format!("[{a},{image}]")).as_str(),
            &say("2", AT, &format!("[{a},{image},{b}]")),
        ]);
        assert_eq!(words(&page), ["> a", "> b"]);

        let merged = format!(r#""mergedSendUuids":["1"],{AT}"#);
        let both = r#"[{"type":"text","text":"a\n"},{"type":"text","text":"b"}]"#;
        let (_, page) = followed([say("2", &merged, both).as_str()]);
        assert_eq!(words(&page), ["> a", "> b"]);
    }

    #[test]
    fn what_claude_starts_over_with_is_there_once() {
        let (_, page) = followed([
            r#"{"type":"assistant","uuid":"1","message":{"content":[{"type":"text","text":"a"}]}}"#,
            r#"{"type":"assistant","uuid":"2","message":{"content":[{"type":"tool_use","id":"3","name":"Read","input":{"file_path":"/b"}}]}}"#,
            r#"{"type":"user","uuid":"4","isSynthetic":true,"retracted_message_uuids":["1","2"],"message":{"content":"x"}}"#,
            r#"{"type":"assistant","uuid":"5","supersedes":["1"],"message":{"content":[{"type":"text","text":"c"}]}}"#,
        ]);
        assert_eq!(words(&page), ["c"]);
    }

    #[test]
    fn says_what_a_command_printed_once_and_after_its_name() {
        let printed = r##"{"type":"assistant","uuid":"1","local_command_run":{},"message":{"model":"<synthetic>","content":[{"type":"text","text":"# a"}]}}"##;
        let name = |name| format!(r#""<command-name>/{name}</command-name>""#);
        let (_, page) = followed([
            printed,
            &say("2", AT, &name("context")),
            // Claude Code says it again after it compacted.
            printed,
            &say("3", AT, &name("compact")),
        ]);
        assert_eq!(
            words(&page),
            ["> [/context]", "printed # a", "> [/compact]"]
        );
    }

    #[test]
    fn an_empty_text_is_no_answer() {
        let piece = PIECE.replace("きょう", "\\n\\n");
        let (conversation, page) = followed([
            piece.as_str(),
            r#"{"type":"assistant","uuid":"1","message":{"content":[{"type":"text","text":"\n\n"}]}}"#,
            &piece,
            r#"{"type":"assistant","uuid":"2","message":{"content":[{"type":"tool_use","id":"3","name":"Read","input":{"file_path":"/b"}}]}}"#,
        ]);
        assert_eq!((conversation.writing(), page.len()), ("", 1));
    }

    #[test]
    fn texts_that_waited_are_apart_across_files_and_after_the_same_ones() {
        let noted = |text: &str| {
            format!(r#"{{"type":"queue-operation","operation":"enqueue","content":{text:?}}}"#)
        };
        let merged = format!(r#""mergedSendUuids":["3"],{AT}"#);
        let data = Folder::new();
        let files = [data.join("1"), data.join("2")];
        let first = [
            noted("a"),
            say("1", AT, r#""a""#),
            noted("b\nc"),
            say("2", AT, r#""b\nc""#),
            noted("a\nb"),
            noted("c"),
        ];
        std::fs::write(&files[0], first.join("\n")).unwrap();
        std::fs::write(&files[1], say("4", &merged, r#""a\nb\nc""#)).unwrap();
        assert_eq!(
            words(
                &Conversation::kept(&files.map(Some), Some(Path::new("/bot")))
                    .unwrap()
                    .items
            ),
            ["> a", "> b|c", "> a|b", "> c"]
        );
    }

    #[test]
    fn an_output_can_have_the_tags_of_claude_code() {
        let output = |error: bool, text: &str| {
            let (conversation, _) = followed([
                r#"{"type":"assistant","uuid":"1","message":{"content":[{"type":"tool_use","id":"2","name":"Grep","input":{"pattern":"a"}}]}}"#,
                &format!(
                    r#"{{"type":"user","uuid":"3","message":{{"content":[{{"type":"tool_result","tool_use_id":"2","is_error":{error},"content":{text}}}]}}}}"#
                ),
            ]);
            conversation.output("2").cloned()
        };
        let tag = "<tool_use_error>a</tool_use_error>";
        for (error, text, shown) in [
            (true, format!("{tag:?}"), "a"),
            (false, format!("{tag:?}"), tag),
            (
                false,
                r#"[{"type":"text","text":"a"},{"type":"text","text":"b"}]"#.into(),
                "a\nb",
            ),
        ] {
            assert_eq!(output(error, &text), Some(Output::Text(shown.into())));
        }
    }

    #[test]
    fn shows_what_a_command_printed_when_it_failed() {
        let failed = r#"{"type":"system","subtype":"local_command","uuid":"1","commandRun":{"command":"context"},"commandOutcome":{"kind":"failed"},"content":"<local-command-stderr>a</local-command-stderr>"}"#;
        let result = r#"{"type":"result","uuid":"2","local_command":"context","result":"b"}"#;
        let (_, page) = followed([failed, result]);
        assert_eq!(words(&page), ["printed a"]);
    }

    /// One of the user, one that comes with Claude Code, one with the name of a command that
    /// Claude Code has too, and one whose agent is not there. Each answer is there once, and so
    /// is what a command printed between them.
    #[test]
    fn shows_what_skills_with_an_agent_of_their_own_answered() {
        let shown = [
            "> [/look] 1",
            "2件です。||- `",
            "> [/code-review]",
            "fine",
            "> [/context]",
            "printed ## Context Usage",
            "> [/usage]",
            "printed Estimated cost:        $0.0000",
            "> [/bg] 2",
            "2件です。||- `",
            "> [/config]",
            "printed Usage: /config key=value [key=value ...]",
            "> [/plain] b",
            "fine",
            "> [/nobody]",
            "NOTE: the ",
            "> 次",
            "fine",
        ];
        for page in [said("skill.live").1, kept(&["skill.kept"]).items] {
            assert_eq!(words(&page), shown);
            let text = "2件です。\n\n- `<system-reminder>` & `<b>`\n- b".into();
            assert_eq!(page[1].what, What::Answer { text, cut: false });
        }
    }

    /// The user stopped the first skill. What starts with a slash and runs nothing is a text,
    /// and the other skill is one of the user that is called as a command that clears.
    #[test]
    fn has_the_name_of_a_skill_with_an_agent_of_its_own_apart_from_a_text() {
        let shown = [
            "> [/slow] 1",
            "> /Users を見て",
            "fine",
            "> /tmp/a を見て",
            "fine",
            "> [/clear] 1",
            "fine",
            "> 次",
            "fine",
        ];
        for page in [said("stopped.live").1, kept(&["stopped.kept"]).items] {
            assert_eq!(words(&page), shown);
        }
    }

    #[test]
    fn shows_what_a_skill_answered_after_a_command_of_claude_code() {
        let reply = r#"{"type":"system","subtype":"local_command","uuid":"3","content":"<local-command-stdout>b</local-command-stdout>"}"#;
        let compact = say("1", AT, r#""<command-name>/compact</command-name>""#);
        let skill = say("2", AT, r#""/skill""#);
        let (_, page) = followed([compact.as_str(), reply]);
        assert_eq!(words(&page), ["> [/compact]"]);
        let (_, page) = followed([compact.as_str(), &skill, reply]);
        assert_eq!(words(&page), ["> [/compact]", "> /skill", "b"]);
    }

    #[test]
    fn shows_at_once_what_the_user_says_in_hako() {
        let mut talk = Conversation::default();
        let text = |id, text| say(id, AT, &format!("\"{text}\""));
        let printed = r#"{"type":"assistant","uuid":"p","local_command_run":{},"message":{"model":"<synthetic>","content":[{"type":"text","text":"a"}]}}"#;
        assert_eq!(talk.say("1", &["やあ".into()]).len(), 1);
        assert_eq!(talk.take(&text("1", "やあ")).len(), 1);
        assert_eq!(talk.items[0].at.as_deref(), Some("t"));
        assert_eq!(talk.take(&text("1", "やあ")), []);

        // It prints before Claude Code says its name.
        talk.say("2", &["/context".into()]);
        talk.take(printed);
        talk.take(&text("2", "<command-name>/context</command-name>"));
        // Neither of these is one after all.
        talk.say("3", &["/fork 1".into()]);
        talk.take(&text("3", "/fork 1"));
        talk.say("4", &["/Users/a を見て".into()]);
        talk.say("5", &["/clear".into()]);
        talk.take(&text("5", "<command-name>/clear</command-name>"));
        assert_eq!(
            words(&talk.items),
            [
                "> やあ",
                "> [/context]",
                "printed a",
                "> /fork 1",
                "> /Users/a を見て",
                "> [/clear]",
                "---"
            ]
        );

        let mut talk = Conversation::default();
        talk.say("1", &["/clear".into()]);
        talk.take(&text("1", "<command-name>/clear</command-name>"));
        assert_eq!(words(&talk.items), ["> [/clear]"]);
    }

    #[test]
    fn a_text_that_never_got_to_claude_does_no_harm_to_the_next_one() {
        let (_, page) = followed([
            say("1", "", r#""a""#).as_str(),
            r#"{"type":"result","uuid":"2","result":""}"#,
            &say("3", AT, r#"[{"type":"text","text":"b"}]"#),
        ]);
        assert_eq!(words(&page), ["> a", "> b"]);
    }

    #[test]
    fn clear_with_a_name_clears_too() {
        let clear = r#""<command-name>/clear</command-name><command-args>a</command-args>""#;
        let (_, page) = followed([say("1", AT, r#""a""#).as_str(), &say("2", AT, clear)]);
        assert_eq!(words(&page), ["> a", "> [/clear] a", "---"]);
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
    fn says_whether_there_is_something_to_show_of_a_step() {
        let ends = |name: &str, result: &str, more: &str| {
            let (_, page) = followed([
                format!(
                    r#"{{"type":"assistant","uuid":"1","message":{{"content":[{{"type":"tool_use","id":"2","name":"{name}","input":{{"file_path":"/a","command":"b"}}}}]}}}}"#
                )
                .as_str(),
                format!(
                    r#"{{"type":"user","uuid":"3","message":{{"content":[{{"type":"tool_result","tool_use_id":"2","content":{result}}}]}},"tool_use_result":{more}}}"#
                )
                .as_str(),
            ]);
            match &page[0].what {
                What::Step { end: Some(end), .. } => (end.created, end.output),
                _ => panic!("it has not ended"),
            }
        };
        let picture = r#"[{"type":"image","source":{}}]"#;
        let edit = |kind, patch| {
            format!(r#"{{"type":"{kind}","content":"","structuredPatch":[{patch}]}}"#)
        };
        let hunk = r#"{"oldStart":1,"newStart":1,"lines":["+a"]}"#;
        assert_eq!(ends("Bash", r#""a""#, "null"), (false, true));
        assert_eq!(ends("Bash", r#""""#, "null"), (false, true));
        assert_eq!(ends("Bash", picture, "null"), (false, false));
        assert_eq!(ends("Read", r#""a""#, "null"), (false, false));
        assert_eq!(ends("Edit", r#""a""#, "null"), (false, false));
        assert_eq!(ends("Edit", r#""a""#, &edit("update", hunk)), (false, true));
        assert_eq!(ends("Write", r#""a""#, &edit("create", "")), (true, false));
    }

    #[test]
    fn says_nothing_of_the_workers_and_the_plans() {
        let plan = std::env::home_dir().unwrap().join(".claude/plans/b.md");
        let plan = plan.display().to_string();
        let call = |name: &str, path: &str| {
            format!(
                r#"{{"type":"assistant","uuid":"{name}","message":{{"content":[{{"type":"tool_use","id":"{name} {path}","name":"{name}","input":{{"file_path":"{path}"}}}}]}}}}"#
            )
        };
        let lines = [
            call("mcp__hako__start_worker", ""),
            call("mcp__hako__stop_worker", ""),
            call("Write", &plan),
            call("Edit", &plan),
            call("Edit", "~/.claude/plans/b.md"),
            call("Write", "/a/.claude/plans/b.md"),
            call("mcp__other__start_worker", ""),
        ];
        let (_, page) = followed(lines.iter().map(String::as_str));
        let ids: Vec<_> = page.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(
            ids,
            ["Write /a/.claude/plans/b.md", "mcp__other__start_worker "]
        );
    }

    #[test]
    fn tells_what_is_written_to_a_memory_from_other_files() {
        let home = std::env::home_dir().unwrap().display().to_string();
        let tool = |name: &str, path: &str| {
            let line = format!(
                r#"{{"type":"assistant","uuid":"1","message":{{"content":[{{"type":"tool_use","id":"1","name":"{name}","input":{{"file_path":"{path}"}}}}]}}}}"#
            );
            let (_, page) = followed([line.as_str()]);
            match &page[0].what {
                What::Step { tool, .. } => tool.clone(),
                what => panic!("{what:?}"),
            }
        };
        let memories = [
            format!("{home}/.claude/projects/-a-b/memory/rule.md"),
            format!("{home}/.claude/projects/-a/memory/deep/rule.md"),
            "~/.claude/projects/-a/memory/MEMORY.md".into(),
        ];
        for path in memories {
            for name in ["Write", "Edit"] {
                assert_eq!(tool(name, &path), Tool::Memory { path: path.clone() });
            }
            assert_eq!(tool("Read", &path), Tool::Read { path });
        }
        for path in [
            format!("{home}/.claude/projects/-a/memory"),
            format!("{home}/.claude/projects/memory/rule.md"),
            format!("{home}/memory/rule.md"),
            "/a/.claude/projects/-a/memory/rule.md".into(),
        ] {
            assert_eq!(tool("Edit", &path), Tool::Edit { path });
        }
    }

    /// The Bot writes the path from its folder too.
    #[test]
    fn tells_what_a_bot_notes_down_from_what_a_worker_writes() {
        let used = |folder: Option<&str>, name: &str, path: &str| {
            let mut conversation = Conversation {
                of_worker: folder.is_none(),
                folder: folder.map(PathBuf::from),
                ..Conversation::default()
            };
            let input = serde_json::json!({ "file_path": path });
            let call = serde_json::json!({"type": "assistant", "uuid": "1", "message": {"content":
                [{"type": "tool_use", "id": "2", "name": name, "input": input}]}});
            conversation.take(&call.to_string());
            match &conversation.items(None, 9)[0].what {
                What::Step { tool, .. } => tool.clone(),
                what => panic!("{what:?}"),
            }
        };
        let bot = Some("/data/bots/a b");
        for path in [
            "/data/bots/a b/knowledge/a.md",
            "/data/bots/a b/knowledge/x/y/a.md",
            "knowledge/a.md",
            "./knowledge/x/a.md",
        ] {
            let path = path.to_string();
            for name in ["Write", "Edit"] {
                assert_eq!(used(bot, name, &path), Tool::Note { path: path.clone() });
            }
            assert_eq!(used(None, "Edit", &path), Tool::Edit { path: path.clone() });
            assert_eq!(used(bot, "Read", &path), Tool::Read { path });
        }
        let home = std::env::home_dir().unwrap().join("bots/a b");
        let path = "~/bots/a b/knowledge/a.md".to_string();
        let is = Tool::Note { path: path.clone() };
        assert_eq!(used(home.to_str(), "Write", &path), is);
        for path in [
            "/data/bots/b/knowledge/a.md",
            "/repository/knowledge/a.md",
            "x/knowledge/a.md",
            "knowledge/../CLAUDE.md",
            "knowledge/a.txt",
            "knowledge.md",
            "CLAUDE.md",
        ] {
            let path = path.to_string();
            assert_eq!(used(bot, "Edit", &path), Tool::Edit { path });
        }
    }

    /// As Claude Code 2.1.352 says it.
    #[test]
    fn shows_what_was_written_to_a_note_or_a_memory() {
        for path in [
            "~/.claude/projects/-a/memory/rule.md",
            "/bot/knowledge/rule.md",
        ] {
            let mut conversation = Conversation {
                folder: Some("/bot".into()),
                ..Conversation::default()
            };
            for line in [
                &*format!(
                    r#"{{"type":"assistant","uuid":"1","message":{{"content":[{{"type":"tool_use","id":"2","name":"Write","input":{{"file_path":"{path}","content":"a"}}}}]}}}}"#
                ),
                r#"{"type":"user","uuid":"3","message":{"content":[{"type":"tool_result","tool_use_id":"2","content":"File created successfully"}]},"tool_use_result":{"type":"create","filePath":"/a/rule.md","content":"---\nname: a\n---\n","structuredPatch":[],"originalFile":null,"userModified":false,"memdirStamped":true}}"#,
            ] {
                conversation.take(line);
            }
            let What::Step { end: Some(end), .. } = &conversation.items(None, 9)[0].what else {
                panic!();
            };
            assert_eq!((end.created, end.added, end.output), (true, 3, true));
        }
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
