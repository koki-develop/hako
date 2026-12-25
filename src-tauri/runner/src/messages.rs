//! All that goes between Hako Bots and Hako, each as a line of JSON.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The ID of the question that a conversation begins with (`initialize`), which
/// the runner asks. The answer is an [`Event::Output`] after each
/// [`Event::Started`]: a `control_response` with the models and the commands
/// there are. It also has the account of the user, which no record is to have.
pub const INITIALIZED: &str = "hako-runner-initialize";

/// How a reading of messages ended.
#[derive(Debug, PartialEq)]
pub enum Rest {
    Closed,
    /// In the middle of a line.
    CutOff,
    /// One is not known. What it says stays out of it, as it can be what the
    /// user works with, which no record is to have.
    Unknown,
}

pub fn read_each<T: DeserializeOwned>(from: impl Read, mut each: impl FnMut(T)) -> Rest {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    loop {
        line.clear();
        match from.read_until(b'\n', &mut line) {
            Ok(0) => return Rest::Closed,
            Ok(_) if line.ends_with(b"\n") => {}
            _ => return Rest::CutOff,
        }
        match serde_json::from_slice(&line) {
            Ok(message) => each(message),
            Err(_) => return Rest::Unknown,
        }
    }
}

pub fn write(mut to: impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()
}

/// Something Hako Bots is asked to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// The name of the conversation. Whoever asks chooses it, and it stays the
    /// same, unlike the ID that Claude Code has for the conversation: that is a
    /// new one after `/clear`.
    pub conversation: String,
    pub ask: Ask,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ask {
    /// Does nothing when the conversation runs already, also while it stops: two
    /// Claude Codes in one conversation would mix up what is kept of it, and
    /// Claude Code does not prevent that itself.
    Start(Start),
    /// A line of JSON for Claude Code, as it is. What is said has a `uuid`, or
    /// the runner cannot tell whether Claude Code got to it. Something said to a
    /// worker that does not run has it go on, if it ever began and was not ended, and
    /// what else is sent to it goes there too, in order, from then on.
    Send { line: String },
    /// What it runs with from now on, as in [`Start::runs`]. Whoever asks has it in
    /// the next `Start` too. A worker takes it also while it does not run, and has it
    /// in [`Worker::chosen`].
    Choose(Choice),
    /// What came of [`What::Asks`] with this question. The model is told what was done, or
    /// why it was not, and `meta` is kept with that for Hako alone.
    Answer {
        question: String,
        done: Result<String, String>,
        meta: Option<Value>,
    },
    /// All that came after this number once more, and what comes from now on.
    CatchUp { after: u64 },
    /// What came up to this number is not asked for again.
    Forget { through: u64 },
    /// With a Bot, its workers stop too, whether the Bot itself runs or not.
    Stop,
    /// Only this one: the workers of a Bot go on.
    StopOne,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    /// The Claude Code to run.
    pub program: PathBuf,
    /// The folder to work in.
    pub folder: PathBuf,
    /// The `PATH` that Claude Code and its commands get. An app gets a short one
    /// from macOS, without the tools the user installed.
    pub path: String,
    pub session: Session,
    pub runs: Choice,
    /// More arguments. The model and the effort are not among them.
    pub arguments: Vec<String>,
    /// What a Bot needs to have workers. A conversation without it gets no tools
    /// of Hako.
    pub workers: Option<Box<Workers>>,
    /// Else Claude Code deletes it when nobody goes on with it for a month.
    pub keep: Option<Keep>,
}

/// The model of a conversation and how much effort it makes, as Claude Code calls
/// them. What was not chosen is what the settings of the user say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// The workers of a Bot. The conversation of the third one is `<Bot>/w3`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workers {
    /// More arguments for each of them, as in [`Start`].
    pub arguments: Vec<String>,
    /// The folder where Claude Code keeps its conversations (`projects`), for the
    /// Bot to look up how a worker went about its work.
    pub logs: PathBuf,
    /// The folder where each of them gets its worktree.
    pub worktrees: PathBuf,
    /// What Hako kept of [`Event::Workers`]. It is looked at only when the runner
    /// does not know the Bot yet, as it knows better.
    pub known: Vec<Worker>,
}

/// What there is to know of a worker, also once nothing of it runs. Hako keeps it
/// in the file of the Bot, so a new field needs a default: without one, the Bots
/// that an older Hako kept cannot be read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Worker {
    pub number: u64,
    pub title: String,
    /// What the Bot had it do.
    pub prompt: String,
    /// Where it was started, and where it works, which is a worktree of its own
    /// or the same.
    pub folder: PathBuf,
    pub works_in: PathBuf,
    /// The IDs of its conversation, the current one last. `/clear` makes one.
    pub sessions: Vec<String>,
    /// How long it was at work, in milliseconds, without the time it waited.
    pub worked: u64,
    /// Whether it got to its first task. Else there is nothing to go on with.
    pub begun: bool,
    /// Also while only a command that it left running still runs, or it waits for
    /// an answer of the user.
    pub working: bool,
    /// It ended in the middle of its work, or it said something, and the Bot does
    /// not know yet.
    pub cut_off: bool,
    pub unread: bool,
    /// The Bot is done with it.
    pub stopped: bool,
    /// What the user chose for it, as in [`Start::runs`].
    #[serde(default)]
    pub chosen: Choice,
    /// What it ran with last, as in [`Event::Runs`].
    #[serde(default)]
    pub ran_with: Choice,
}

/// A conversation that Claude Code is not to delete.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keep {
    /// The folder where Claude Code keeps its conversations (`projects`).
    pub logs: PathBuf,
    /// The ones before it, which `/clear` ended, by their IDs in Claude Code.
    pub earlier: Vec<String>,
}

/// The conversation as Claude Code knows it, by the ID it has there, a UUID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Session {
    New(String),
    Resume(String),
}

/// Something Hako Bots says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub conversation: String,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum What {
    Happened(Numbered),
    /// A Bot waits for Hako to do this, which keeps the Bots, and for an [`Ask::Answer`].
    /// It has no number, as it is not to be done again when what happened is told once
    /// more.
    Asks {
        question: String,
        what: OfBots,
    },
    /// The answer to [`Ask::CatchUp`]. What happens after it comes by itself,
    /// from the number after `newest`.
    CaughtUp {
        running: bool,
        /// The newest number there is. One that was asked for and is higher is
        /// of another runner.
        newest: u64,
        /// The highest number that was forgotten. Below it, something is missing.
        forgotten: u64,
        kept: Vec<Numbered>,
        /// The questions of Claude Code that wait for an answer, also those that
        /// are in `kept` or were forgotten.
        unanswered: Vec<Numbered>,
    },
    /// What was asked for needs a conversation that runs and is not to stop, or,
    /// to catch up, one that ran.
    NotRunning,
}

/// What happens in a conversation is numbered from 1, with no number left out. Only
/// the pieces of an answer (`stream_event`) before its whole are not told again.
/// The numbers go on when the conversation is started again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Numbered {
    pub number: u64,
    pub event: Event,
}

/// What a Bot has done with the Bots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum OfBots {
    List,
    Create(NewBot),
    Update(ChangedBot),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewBot {
    pub name: String,
    pub instructions: Option<String>,
}

/// What is left out stays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChangedBot {
    /// Its ID.
    pub bot: String,
    pub name: Option<String>,
    pub instructions: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    /// Claude Code read its settings, and gets what was sent to it.
    Started,
    /// What was sent to it is lost.
    NotStarted(NotStarted),
    /// A line of Claude Code, as it is. It is text, as some are not JSON to
    /// everyone: cut inside an emoji, a line has half of it, and `serde_json`
    /// does not read that.
    Output {
        line: String,
    },
    /// What it runs with now, chosen or not, once it is known and whenever it
    /// changed. The model is a `resolvedModel` of the answer to [`INITIALIZED`]. One
    /// can have no effort.
    Runs {
        model: String,
        effort: Option<String>,
    },
    /// In the conversation of a Bot: its workers, whenever something of them
    /// changes.
    Workers(Vec<Worker>),
    /// What no person said: to a worker by its Bot, and to a Bot of its workers. It
    /// can come from Claude Code too, with the same ID.
    Said {
        id: String,
        text: String,
    },
    Ended(Ended),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NotStarted {
    /// Claude Code leaves out the whole file when it cannot read one setting in
    /// it, and with it what the user does not allow.
    Settings(Vec<Unread>),
    /// The folder that a worker works in is gone, in the words of macOS.
    NoFolder(String),
    /// Why, in the words of macOS or of Claude Code.
    Other(String),
}

/// A setting that Claude Code cannot read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unread {
    pub file: String,
    /// Which setting, as in `permissions.defaultMode`. Empty when the file as a
    /// whole cannot be read.
    pub path: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ended {
    /// By [`Ask::Stop`] or [`Ask::StopOne`].
    pub asked: bool,
    /// It was cut off: Claude Code was at work on an answer, waited for one, or
    /// had not begun with something that was said.
    pub cut_off: bool,
    /// A command that Claude Code left running went with it.
    pub background: bool,
    /// How the process ended, in words, and the last of what it wrote to
    /// standard error.
    pub status: String,
    pub error: String,
}
