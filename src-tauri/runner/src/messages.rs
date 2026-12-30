//! All that goes between Hako Bots and Hako, each as a line of JSON.
//!
//! After an update, Hako talks to the Hako Bots of an older one, and never the other way
//! around. So what there is stays as it is, and is only added to: Hako reads all that an
//! older Hako Bots says, where a new field needs a default, and Hako Bots says so when it
//! is asked for what it does not know ([`What::Unknown`]). The samples in `samples/`
//! hold this.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::ops::ControlFlow;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The ID of the question that a conversation begins with (`initialize`), which
/// the runner asks. The answer is an [`Event::Output`] after each
/// [`Event::Started`]: a `control_response` with the models and the commands
/// there are. It also has the account of the user, which no record is to have.
pub const INITIALIZED: &str = "hako-runner-initialize";

/// The conversation of what is of none, or of nobody knows which.
pub const NO_CONVERSATION: &str = "";

/// How a reading of messages ended.
#[derive(Debug, PartialEq)]
pub enum Rest {
    Closed,
    /// In the middle of a line.
    CutOff,
}

/// Something that is not known. What it says stays out of it, as it can be what the user
/// works with, which no record is to have.
#[derive(Debug, PartialEq)]
pub struct Unknown;

/// Reads what Hako Bots says, up to the first message that is not known.
pub fn read_messages(from: impl Read, mut each: impl FnMut(Message)) -> Result<Rest, Unknown> {
    let mut from = BufReader::new(from);
    read_some(&mut from, |message| {
        each(message);
        ControlFlow::Continue(())
    })
    .map(|rest| rest.expect("nothing breaks it off"))
}

/// The same until `each` breaks it off, and there is no rest then.
pub fn read_some(
    from: &mut impl BufRead,
    mut each: impl FnMut(Message) -> ControlFlow<()>,
) -> Result<Option<Rest>, Unknown> {
    let mut line = Vec::new();
    loop {
        if let Some(rest) = next_line(from, &mut line) {
            return Ok(Some(rest));
        }
        if each(serde_json::from_slice(&line).map_err(|_| Unknown)?).is_break() {
            return Ok(None);
        }
    }
}

/// Reads what Hako Bots is asked for. Of what is not known, `each` gets the conversation.
pub fn read_requests(from: impl Read, mut each: impl FnMut(Result<Request, String>)) -> Rest {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    loop {
        if let Some(rest) = next_line(&mut from, &mut line) {
            return rest;
        }
        each(serde_json::from_slice(&line).map_err(|_| conversation_of(&line)));
    }
}

/// Has the next line in `line`, unless there is none.
fn next_line(from: &mut impl BufRead, line: &mut Vec<u8>) -> Option<Rest> {
    line.clear();
    match from.read_until(b'\n', line) {
        Ok(0) => Some(Rest::Closed),
        Ok(_) if line.ends_with(b"\n") => None,
        _ => Some(Rest::CutOff),
    }
}

fn conversation_of(line: &[u8]) -> String {
    #[derive(Deserialize)]
    struct Of {
        conversation: String,
    }
    serde_json::from_slice(line).map_or(NO_CONVERSATION.into(), |of: Of| of.conversation)
}

pub fn write(mut to: impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()
}

/// Something Hako Bots is asked to do. A new one has the same two fields, or an older Hako
/// Bots cannot say which conversation it was for.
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
    /// What came of [`OfBots::Message`] with this question: the names of both Bots, or why
    /// it cannot get there, which the model is told.
    MayMessage {
        question: String,
        names: Result<Names, String>,
    },
    /// What came due for this Bot at set times and it has not read, all of it, the first to
    /// begin with first. It is asked for again whenever that changes. The Bot gets each once,
    /// when it is done with all else, and is told to be started for that as for what the others
    /// have for it ([`Event::WithBots`]).
    Due(Vec<Due>),
    /// This Bot cannot be started for what it is to hear ([`Event::WithBots`]). Who asked
    /// something of it is told so, and what else there is waits until it is started.
    NotReached,
    /// All that came after this number once more, and what comes from now on.
    CatchUp { after: u64 },
    /// What came up to this number is not asked for again.
    Forget { through: u64 },
    /// With a Bot, its workers stop too, whether the Bot itself runs or not.
    Stop,
    /// Only this one: the workers of a Bot go on.
    StopOne,
    /// Of [`NO_CONVERSATION`]. It says [`What::Paused`] after all that it said until then,
    /// and keeps back what it has to say after that, while every Claude Code goes on. It
    /// also does what else it is asked for. Only the answer to [`Ask::CatchUp`] still comes
    /// at once, which is [`What::NotRunning`] for a conversation that never ran.
    ///
    /// So another Hako can take over in the middle of everything:
    ///
    /// 1. The one there was is asked for nothing any more, writes all it still has to write,
    ///    each line to its end, and has the answer to each [`Ask::CatchUp`] of its own. Then
    ///    it pauses it, and reads up to the `Paused` with this number: nothing comes after
    ///    that by itself, so none of it is lost with what this one read. All of it is its
    ///    own, and it hands on what is not done yet, as no [`What::Asks`] in it comes again,
    ///    and the last number of each conversation.
    /// 2. The next one asks once to catch up with each conversation that it builds anew,
    ///    after no higher number than that. What is in the answer with a higher one is new:
    ///    not only its lines count, but that it ended, or what its workers do now.
    /// 3. It has it go on ([`Ask::GoOn`]), and leaves out of what comes then each
    ///    [`What::Happened`] with a number up to the `newest` of that conversation. All of
    ///    these are in the answer, but for the pieces whose whole is in it. The first one
    ///    that is left has the number after `newest`.
    ///
    /// What waited for an answer when `newest` came is in `unanswered`, and what comes after
    /// it can take that back. An [`What::Asks`] that was kept back is in no answer, and is
    /// never left out. A conversation that nobody caught up with goes on after the last
    /// number that came before `Paused`. Only once all that was kept back came does what is
    /// known of one conversation fit what is known of the others.
    ///
    /// When there is no next one after all, the one there was has it go on itself. It leaves
    /// out nothing then, as it did not catch up.
    Pause {
        /// Whoever asks chooses it, another one each time, to tell a late answer from this
        /// one's.
        number: u64,
    },
    /// Of [`NO_CONVERSATION`]. All that was kept back comes now, once and in order, and then
    /// what comes from now on. Does nothing when it was not paused.
    GoOn,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Due {
    /// The UUID that it is said with.
    pub id: String,
    /// What the Bot is told: that of a schedule ([`crate::reports::of_schedule`]), or what it
    /// had its own timer for.
    pub text: String,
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
    /// The answer to the [`Ask::Pause`] with this number.
    Paused {
        number: u64,
    },
    /// It does not know what it was asked for in this conversation, and did nothing. It says
    /// so at once, also while it is paused. A field that it does not know is left out
    /// without a word.
    Unknown,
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
    /// Only whether it may. Hako Bots gets it there itself, after [`Ask::MayMessage`].
    Message(ToBot),
    ListSchedules,
    CreateSchedule(NewSchedule),
    UpdateSchedule(ChangedSchedule),
    DeleteSchedule(OneSchedule),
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
pub struct ToBot {
    /// The ID of the one that is to get it.
    pub bot: String,
    /// Whether it replies to something that this one asked for.
    pub reply: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewSchedule {
    pub name: String,
    pub prompt: String,
    pub when: When,
}

/// What is left out stays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChangedSchedule {
    /// Its ID.
    pub schedule: String,
    pub name: Option<String>,
    pub prompt: Option<String>,
    pub when: Option<When>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OneSchedule {
    /// Its ID.
    pub schedule: String,
}

/// When something is to be done, on the clock of the user, wherever they are then. A time is
/// as in `09:00`, and a date as in `2026-12-30`. Hako keeps it in the file of the Bot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "repeat", rename_all = "lowercase")]
pub enum When {
    Daily {
        time: String,
    },
    Weekly {
        days: Vec<Day>,
        time: String,
    },
    /// The last day of a month that does not have this one.
    Monthly {
        day: i8,
        time: String,
    },
    Interval {
        minutes: u32,
    },
    Once {
        date: String,
        time: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Day {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

/// Of the Bot that has a message and of the one that is to get it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Names {
    pub from: String,
    pub to: String,
}

/// Something that a Bot asked of another, and waits for a reply to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Awaited {
    /// As in [`crate::Sent::request`].
    pub request: String,
    /// In milliseconds since 1970.
    pub since: u64,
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
    /// In the conversation of a Bot, whether it runs or not: what there is between it and
    /// the others, whenever something of that changes.
    WithBots {
        /// What it waits for replies to, the oldest first.
        awaits: Vec<Awaited>,
        /// Whether there is something that it is to begin with once it is done with what it
        /// is at. When it does not run, it is to be started for that, or
        /// [`Ask::NotReached`].
        next: bool,
    },
    /// What no person said: to a worker by its Bot, and to a Bot of its workers or by
    /// another Bot. It can come from Claude Code too, with the same ID.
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

/// `samples/` has each request and each message there is, as the Hako Bots and the Hako of
/// some release write it, all made up. A sample is never edited or removed, or this would no
/// longer say whether an update goes well: what is new gets a new line.
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fmt::Debug;

    use serde::de::DeserializeOwned;

    use super::*;

    const REQUESTS: &str = include_str!("../samples/requests.jsonl");
    const MESSAGES: &str = include_str!("../samples/messages.jsonl");

    /// Whether all that is in `old` is in `new` too, which can have more fields.
    fn has(new: &Value, old: &Value) -> bool {
        match (new, old) {
            (Value::Object(new), Value::Object(old)) => old
                .iter()
                .all(|(name, old)| new.get(name).is_some_and(|new| has(new, old))),
            (Value::Array(new), Value::Array(old)) => {
                new.len() == old.len() && new.iter().zip(old).all(|(new, old)| has(new, old))
            }
            _ => new == old,
        }
    }

    /// The names that an enum has in JSON, which serde says when it gets another one.
    fn variants<T: DeserializeOwned + Debug>() -> BTreeSet<String> {
        let error = serde_json::from_str::<T>("\"\"").unwrap_err().to_string();
        let names = error.split('`').skip(3).step_by(2);
        names.map(String::from).collect()
    }

    /// The names that the samples have at this place.
    fn sampled(samples: &str, place: &str) -> BTreeSet<String> {
        let lines = samples.lines().map(serde_json::from_str::<Value>);
        lines
            .filter_map(|line| match line.unwrap().pointer(place)? {
                Value::String(name) => Some(name.clone()),
                Value::Object(variant) => variant.keys().next().cloned(),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn reads_all_that_is_in_the_samples() {
        for line in REQUESTS.lines() {
            let request: Request = serde_json::from_str(line).expect(line);
            let sample = serde_json::from_str(line).unwrap();
            assert!(
                has(&serde_json::to_value(request).unwrap(), &sample),
                "{line}"
            );
        }
        for line in MESSAGES.lines() {
            let message: Message = serde_json::from_str(line).expect(line);
            let sample = serde_json::from_str(line).unwrap();
            assert!(
                has(&serde_json::to_value(message).unwrap(), &sample),
                "{line}"
            );
        }
    }

    #[test]
    fn has_a_sample_of_each_there_is() {
        let event = "/what/Happened/event";
        for (all, samples, place) in [
            (variants::<Ask>(), REQUESTS, "/ask"),
            (variants::<Session>(), REQUESTS, "/ask/Start/session"),
            (variants::<What>(), MESSAGES, "/what"),
            (variants::<OfBots>(), MESSAGES, "/what/Asks/what"),
            (variants::<Event>(), MESSAGES, event),
            (
                variants::<NotStarted>(),
                MESSAGES,
                &format!("{event}/NotStarted"),
            ),
        ] {
            assert!(all.len() > 1, "{place}");
            assert_eq!(sampled(samples, place), all, "{place}");
        }
    }
}
