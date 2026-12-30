//! What the window is told of the Bots and their workers, as it gets it.

use hako_runner::claude::Model;
use hako_runner::messages::{Awaited, Choice};
use serde::{Deserialize, Serialize};

use super::super::conversation::question::Question;
use super::super::conversation::{Change, Item};
use super::super::holdup::Holdup;
use super::super::said::Part;
use super::super::trouble::Trouble;
use super::super::waiting::Text;
use super::schedules::ScheduleRow;
use super::workers::WorkerRow;

/// What there is to tell of a Bot or a worker, in order. All but what is of the list is
/// only of the one whose conversation is open.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
#[expect(
    clippy::large_enum_variant,
    reason = "it goes to the window at once, and none is kept"
)]
pub enum Told {
    /// What the list shows of it is now this. It can be one that was gone.
    Row(Row),
    /// It is done with an answer that the user does not see. Comes after the [`Told::Row`]
    /// that says so too.
    Answered,
    /// It is not in the list any more.
    Gone,
    /// All that there is to show at first, in the place of what was there.
    Opened {
        /// The title of a worker, and nothing for a Bot.
        title: Option<String>,
        /// The last ones.
        items: Vec<Item>,
        /// What came so far of the answer that is on its way.
        writing: String,
        /// Since when Claude Code makes the conversation shorter, if it does.
        compacting: Option<String>,
        state: State,
        queue: Vec<Text>,
        held: Option<Vec<String>>,
        runs: Box<Runs>,
        asking: Vec<WorkerAsks>,
        known: Vec<Known>,
        awaits: Vec<Awaited>,
    },
    Changed(Vec<Change>),
    Now(State),
    /// All that is in the queue now.
    Queue(Vec<Text>),
    /// Why hooks of the user held back what is in the box to write in again, or that nothing
    /// was, any more.
    Held(Option<Vec<String>>),
    Runs(Runs),
    /// What there is to offer after a `/` is not the same any more ([`super::Talks::commands`]).
    Commands,
    /// The user gets this back in the box to write in. It is of any of them, and comes
    /// until the page took it ([`super::Talks::write_draft`]).
    Returned(Returned),
    /// What its workers wait for answers to is now this, the newest first.
    Asking(Vec<WorkerAsks>),
    /// The page is to open this one ([`super::Talks::go_to`]).
    GoTo,
    /// What it waits for other Bots to reply to is now this.
    Awaits(Vec<Awaited>),
    /// The workers that it ever had are now these.
    Known(Vec<Known>),
    /// What any of the Bots is to do is now this.
    Task(String),
    /// What any of the Bots does at set times is now this.
    Schedules(Vec<ScheduleRow>),
    /// The page is to show what this Bot is.
    Setup,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Returned {
    /// Higher than the one before of the same Bot.
    pub number: u64,
    pub parts: Vec<Part>,
}

/// The model of a Bot and how much effort it makes.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Runs {
    pub chosen: Choice,
    /// What it runs with, as far as it is known.
    pub now: Option<Now>,
    /// What there is to choose. Nothing until Claude Code ran.
    pub models: Vec<Model>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Now {
    /// The `id` of a model.
    pub model: String,
    pub effort: Option<String>,
}

/// A worker that waits for an answer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WorkerAsks {
    /// The ID of its conversation, which takes the answer.
    pub worker: String,
    pub title: String,
    /// What it wants, after its title.
    pub wish: String,
    pub question: Question,
}

/// A worker, for what the conversation of its Bot says of it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Known {
    pub number: u64,
    /// The ID of its conversation.
    pub worker: String,
    pub title: String,
    /// How long it was at work, in milliseconds. That grows until the last of it ended.
    pub worked: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum State {
    /// It waits for the user to say something.
    Idle,
    /// Hako gets Claude Code, which the first time is a download.
    Preparing,
    Working,
    /// It waits for something other than the user, and goes on by itself.
    HeldUp(Holdup),
    /// It waits for the answer to this.
    Asks(Box<Question>),
    /// It is tried again with the next thing the user says.
    Failed(Trouble),
    /// Nobody is there to say something to: its Bot is done with it, or it never began.
    Stopped,
}

/// What the list of the Bots shows of one.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub name: String,
    pub mark: usize,
    /// What it asks, or what keeps it from going on, or else the last thing it said, in
    /// one line. Empty when it said nothing yet.
    pub says: String,
    /// Whether it waits for an answer itself. A worker of it has that on its own row.
    #[serde(default)]
    pub asks: bool,
    /// Whether there is something else that the user has not seen.
    pub unread: bool,
    /// Not while it waits for an answer.
    pub at_work: bool,
    /// Whether it waits for another Bot to reply.
    #[serde(default)]
    pub awaits: bool,
    /// The ones it is not done with, the oldest first.
    pub workers: Vec<WorkerRow>,
    /// Whether they are shown.
    pub expanded: bool,
}
