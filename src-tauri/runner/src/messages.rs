//! All that goes between Hako Bots and Hako, each as a line of JSON.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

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
    /// the runner cannot tell whether Claude Code got to it.
    Send {
        line: String,
    },
    /// All that came after this number once more, and what comes from now on.
    CatchUp {
        after: u64,
    },
    /// What came up to this number is not asked for again.
    Forget {
        through: u64,
    },
    Stop,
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
    /// More arguments, such as the model.
    pub arguments: Vec<String>,
    /// Whether it gets the tools of Hako.
    pub tools: bool,
    /// Else Claude Code deletes it when nobody goes on with it for a month.
    pub keep: Option<Keep>,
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

/// What happens in a conversation is numbered from 1, with no number left out.
/// The numbers go on when the conversation is started again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Numbered {
    pub number: u64,
    pub event: Event,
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
    Ended(Ended),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NotStarted {
    /// Claude Code leaves out the whole file when it cannot read one setting in
    /// it, and with it what the user does not allow.
    Settings(Vec<Unread>),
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
    /// By [`Ask::Stop`].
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
