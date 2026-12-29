//! What goes on between the user and the Bots. It has Hako Bots run a Claude Code
//! for each Bot that is talked to, gives it what the user says, and tells the
//! window what there is to show. No Tauri types.
//!
//! A Claude Code runs from when the conversation is first opened until Hako
//! quits, also while the window is closed, and goes on while Hako restarts (`handover.rs`). All that it says is taken in here as
//! it comes, so that a window that is opened again gets all of it.
//!
//! What Hako cuts off as it ends, however that happens, goes on once it is opened again
//! and the user says so ([`Bot::unfinished`], `drafts.rs`).

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use hako_runner::app::Why;
use hako_runner::claude::{self, Answered, Model, Says, State as Doing, session};
use hako_runner::hooks::{self, Hooks};
use hako_runner::keep::{self, KEEPS_ALL};
use hako_runner::messages::{
    Ask, Choice, Event, INITIALIZED, Keep, Message, NotStarted, Numbered, Request, Session, Start,
    What, Workers,
};
use hako_runner::{HakoBots, Over, Said};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::asked::{self, Asked, Became, OfServer};
use super::attach::Found;
use super::bot::{self, Bot, Bots};
use super::commands::Commands;
use super::conversation::form;
use super::conversation::question::{Answer, Question, SoFar, Unasked};
use super::conversation::{Change, Conversation, Held, Item, Output, said_at};
use super::drafts::Drafts;
use super::holdup::Holdup;
use super::news::{self, Came, News};
use super::notes::{self, Note};
use super::notices::{self, Notice};
use super::picture::{About as Size, Pictures};
use super::said::{self, Image, Part};
use super::trouble::Trouble;
use super::waiting::{self, Back, Text, Waiting};
use super::{hako_bots, instructions, login_shell, words};
use crate::base::ai::{Got, No};
use crate::support::trash::trash;
use bots::Look;
use workers::{Hand, Heard, WorkerRow};

pub use handover::Taken;
pub use workers::bot_of;

mod bots;
mod deleting;
mod handover;
mod workers;

/// What the user says to a Bot that broke off.
const GO_ON: &str = "続けて";

/// A user who signs in is done by then. The others closed the page, which nobody tells.
const SIGN_IN_TIME: Duration = Duration::from_secs(10 * 60);

/// How long to wait for something to stop. Hako Bots kills what does not within some
/// seconds.
const PATIENCE: Duration = Duration::from_secs(30);

/// How many items the window gets at once.
const PAGE: usize = 100;

/// The name of the Bot there is from the start.
const FIRST: &str = "Hako";

/// The name of the folder of what the user attached: of the images in the data folder, and
/// of files in the folder of each Bot.
const ATTACHED: &str = "attached";

/// The name of the folder of what the user wrote and is not done with, in the data folder.
const DRAFTS: &str = "drafts";

/// What there is to tell of a Bot or a worker, in order. All but what is of the list is
/// only of the one whose conversation is open.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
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
    },
    Changed(Vec<Change>),
    Now(State),
    /// All that is in the queue now.
    Queue(Vec<Text>),
    /// Why hooks of the user held back what is in the box to write in again, or that nothing
    /// was, any more.
    Held(Option<Vec<String>>),
    Runs(Runs),
    /// What there is to offer after a `/` is not the same any more ([`Talks::commands`]).
    Commands,
    /// The user gets this back in the box to write in. It is of any of them, and comes
    /// until the page took it ([`Talks::write_draft`]).
    Returned(Returned),
    /// What its workers wait for answers to is now this, the newest first.
    Asking(Vec<WorkerAsks>),
    /// The page is to open this one ([`Talks::go_to`]).
    GoTo,
    /// The workers that it ever had are now these.
    Known(Vec<Known>),
    /// What any of the Bots is to do is now this.
    Task(String),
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
    /// The ones it is not done with, the oldest first.
    pub workers: Vec<WorkerRow>,
    /// Whether they are shown.
    pub expanded: bool,
}

type Tell = Box<dyn Fn(&str, Told) + Send + Sync>;
type Notify = Box<dyn Fn(notices::Told) + Send + Sync>;
/// Is told how much of a download is there, and how much there will be.
type ClaudeCode = dyn Fn(&dyn Fn(u64, u64)) -> Result<Got, No> + Send + Sync;
type Hear = Box<dyn Fn(Said) + Send>;

/// Who takes what Hako Bots is asked for.
enum Asks {
    HakoBots(HakoBots),
    /// It is asked later, if at all: it is handed on just now.
    Later(RefCell<Vec<Request>>),
    /// It is to end.
    Nobody,
    #[cfg(test)]
    Test(Box<dyn Fn(Request) + Send>),
}

impl Asks {
    fn ask(&self, request: Request) {
        match self {
            Asks::HakoBots(hako_bots) => hako_bots.ask(request),
            Asks::Later(requests) => requests.borrow_mut().push(request),
            Asks::Nobody => {}
            #[cfg(test)]
            Asks::Test(ask) => ask(request),
        }
    }
}

/// Opens the page to sign in with this Claude Code. It waits in the second one, which
/// answers with whether the user is signed in, and gives up when the first is dropped.
type SignsIn = dyn Fn(&Got) -> Result<(Box<dyn Send>, Box<dyn FnOnce() -> bool>), No> + Send + Sync;
type Trash = Box<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;

/// What it takes to run a Claude Code.
struct Means {
    claude_code: Box<ClaudeCode>,
    path: Box<dyn Fn() -> Result<String, String> + Send + Sync>,
    hako_bots: Box<dyn Fn(Hear) -> Result<Asks, String> + Send + Sync>,
    /// Moves a folder to the Trash.
    trash: Trash,
    sign_in: Box<SignsIn>,
    /// The one of the user.
    home: PathBuf,
    /// The folder where Claude Code keeps its conversations.
    logs: PathBuf,
    /// The folder where the workers get their worktrees.
    worktrees: PathBuf,
}

/// All of the Bots. What is in here waits for its turn, and that can take a
/// moment, so nothing of it is for the main thread.
#[derive(Clone)]
pub struct Talks(Arc<Inner>);

struct Inner {
    bots: Bots,
    means: Means,
    tell: Tell,
    notify: Notify,
    pictures: Pictures,
    drafts: Drafts,
    /// Nothing else waits for it, unlike for `all`.
    preparing_notes: Mutex<()>,
    all: Mutex<All>,
    /// Something of a Bot stopped that is being deleted, or all of them did.
    stopped: Condvar,
}

#[derive(Default)]
struct All {
    /// With its number, as the one before can still have something to say.
    hako_bots: Option<(u64, Asks)>,
    started: u64,
    /// Whether the user had all of them end, and Hako Bots still runs.
    is_ending: bool,
    /// Whether Hako Bots is of an older Hako, which handed it on ([`Talks::renew`]).
    is_old: bool,
    /// How often the user had all of them end.
    ends: u64,
    /// Those with the Bots that were read, and with all of their workers, by the names
    /// that Hako Bots has for them: the ID of the Bot, or `<Bot>/w3`.
    talks: HashMap<String, Talk>,
    /// The Bots that were read, by their IDs.
    list: HashMap<String, Listed>,
    deleting: HashMap<String, deleting::Going>,
    view: View,
    /// What the Bots said before another Hako handed them on, until their conversations are
    /// read here.
    said: HashMap<String, handover::Words>,
    /// The same with what the user did with the questions, by the names of the talks.
    so_far: HashMap<String, Vec<SoFar>>,
    /// Those that are to start once the conversations are read.
    to_start: Vec<String>,
    /// How often Hako Bots was asked to pause.
    pauses: u64,
    signing_in: Option<SignIn>,
    /// How often the user was to sign in.
    sign_ins: u64,
}

/// The user signs in to Claude in their browser.
struct SignIn {
    number: u64,
    since: Instant,
    /// The Bots that go on after it.
    bots: Vec<String>,
    /// None until the page opens. When this is dropped, it is given up.
    _going: Option<Box<dyn Send>>,
}

/// What the user looks at.
#[derive(Default)]
struct View {
    /// The Bot or worker whose conversation the window shows.
    open: Option<String>,
    /// Whether the window is in front.
    in_front: bool,
}

impl View {
    fn shows(&self, id: &str) -> bool {
        self.open.as_deref() == Some(id)
    }
}

/// A Bot in the list, with what the user has to know of its workers too. The next Hako
/// takes it over, as it does a [`Talk`].
#[derive(Deserialize, Serialize)]
struct Listed {
    row: Row,
    news: News,
    /// Whether its file says that it has something new.
    is_kept: bool,
    /// What its workers wait for answers to, the newest first.
    #[serde(skip)]
    asking: Vec<WorkerAsks>,
    known: Vec<Known>,
}

/// The conversation with a Bot or a worker. The next Hako takes over all of it but what it
/// can get elsewhere, and a new field needs a default for one from before (`handover.rs`).
#[derive(Deserialize, Serialize)]
struct Talk {
    /// The name that Hako Bots has for it.
    id: String,
    /// What is different with a worker.
    worker: Option<Hand>,
    /// The conversations of a Bot in Claude Code, by their IDs there.
    sessions: Vec<String>,
    /// The one of a worker is only here while it is open: there can be many workers,
    /// and Claude Code keeps it.
    #[serde(skip)]
    conversation: Option<Conversation>,
    /// What Claude Code keeps, while Hako Bots is asked for the rest.
    #[serde(skip)]
    loading: Option<Conversation>,
    /// The number of what happened last in it ([`Numbered`]).
    last: u64,
    stage: Stage,
    failure: Option<Trouble>,
    /// Whether it was in the middle of something when the failure came, which it is to go
    /// on with after that.
    cut_off: bool,
    /// Whether Hako stopped a worker in the middle of something, and it did not get to go
    /// on since.
    is_left: bool,
    /// Why such workers of a Bot do not go on.
    of_workers: Option<Trouble>,
    busy: bool,
    held_up: Option<Holdup>,
    /// Whether commands that it left running still do.
    background: bool,
    /// When it goes on by itself, if its Claude Code still runs then.
    #[serde(alias = "later", deserialize_with = "handover::wakes_at")]
    wakes_at: Option<u64>,
    /// Whether it did something at set times before a `/clear`. Its Claude Code still does,
    /// and the next one would not.
    #[serde(default)]
    left_schedules: bool,
    /// The workers of a Bot that said something, or broke off, which it did not hear of yet.
    unheard: Vec<u64>,
    /// What Hako Bots said to it and Claude Code may not have kept yet. What it never gets
    /// to is not in here.
    heard: Vec<Heard>,
    /// Whether a Bot is to run again, as there is something that it did not get.
    is_needed: bool,
    /// Whether the user signed in to Claude since it was last at work.
    is_signed_in: bool,
    /// What the Claude Code of a Bot goes by, as it reads that only when it starts. None
    /// when it does not run, or that could not be read.
    goes_by: Option<Look>,
    /// What each Bot was to do when this one last got to see that, by their IDs.
    seen: HashMap<String, String>,
    /// Whether its Claude Code was asked to stop, so that the next one gets what waits.
    makes_way: bool,
    /// What it waits for an answer to, the oldest first. Another agent that Claude
    /// started can ask while Claude does.
    #[serde(skip)]
    asks: Vec<Question>,
    /// What became of what MCP servers asked, the oldest first.
    asked: Vec<Asked>,
    /// What hooks of the user kept from it that is not theirs, as long as Hako Bots runs.
    kept_from: Vec<Held>,
    /// The IDs of what they kept and went back to the user, which the lines that Hako Bots
    /// keeps still have.
    went_back: Vec<String>,
    /// Whether another Hako handed it on, and Hako Bots is yet to tell what `asks` is.
    #[serde(skip)]
    is_taken: bool,
    /// What the ones before got no answer to, by the IDs of the items.
    unanswered: Vec<String>,
    /// Whether the user stopped it since it was last at work.
    stopped: bool,
    /// What the user said and Claude Code did not get to. It is said again to the
    /// next one, when this one ends before it does.
    waiting: Waiting,
    /// What the page did not take back yet.
    returned: Vec<Returned>,
    /// How often something was returned.
    returns: u64,
    hooks: Hooks,
    /// Why hooks of the user held back what they said last, which went back to them, until
    /// they say something else or the box to write in is empty.
    held: Option<Whys>,
    runs: Runs,
    commands: Arc<Commands>,
}

/// Why hooks held something back, each once.
#[derive(Deserialize, Serialize)]
struct Whys {
    /// The number of what went back then ([`Returned`]).
    number: u64,
    whys: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
enum Stage {
    Off,
    Preparing,
    /// Hako Bots was asked to run it, and keeps what is said until it does. A worker
    /// is so once its Bot was, and stays so without it.
    On,
}

/// What there is to change about a Bot, besides what its row shows.
#[derive(Debug, PartialEq, Serialize)]
pub struct Setup {
    /// What the user has it do.
    task: String,
    /// What it noted down, the newest first.
    notes: Vec<Note>,
}

/// What the user changed about a Bot. The rest can have changed since they saw it.
#[derive(Default, Deserialize)]
pub struct Changes {
    name: Option<String>,
    mark: Option<usize>,
    task: Option<String>,
}

impl Talks {
    /// `data` is Hako's data folder, and `home` the one of the user. `claude_code` gets
    /// the one to work in. `tell` gets what there is to tell of the Bot with an ID, and
    /// `notify` what is new where the user does not look. They may not ask for anything in
    /// here.
    pub fn new(
        data: &Path,
        home: &Path,
        claude_code: impl Fn(&dyn Fn(u64, u64)) -> Result<Got, No> + Send + Sync + 'static,
        tell: impl Fn(&str, Told) + Send + Sync + 'static,
        notify: impl Fn(notices::Told) + Send + Sync + 'static,
    ) -> Talks {
        let bots_in = data.to_path_buf();
        let means = Means {
            claude_code: Box::new(claude_code),
            path: Box::new(login_shell::path),
            hako_bots: Box::new(move |hear| hako_bots::start(&bots_in, hear).map(Asks::HakoBots)),
            trash: Box::new(trash),
            sign_in: Box::new(Got::sign_in),
            home: home.to_path_buf(),
            logs: home.join(".claude/projects"),
            worktrees: home.join(".hako/worktrees"),
        };
        Talks::with(data, means, Box::new(tell), Box::new(notify))
    }

    fn with(data: &Path, means: Means, tell: Tell, notify: Notify) -> Talks {
        let drafts = Drafts::new(data.join(DRAFTS));
        Talks(Arc::new(Inner {
            bots: Bots::new(data),
            means,
            tell,
            notify,
            pictures: Pictures::new(data.join(ATTACHED), &drafts.pictures()),
            drafts,
            preparing_notes: Mutex::default(),
            all: Mutex::default(),
            stopped: Condvar::new(),
        }))
    }

    /// What the list shows of each Bot. The last thing one said comes later, as
    /// [`Told::Row`], when its conversation is yet to be read ([`Talks::read_all`]).
    pub fn rows(&self) -> io::Result<Vec<Row>> {
        let bots = match self.0.bots.all()? {
            Some(bots) => bots,
            None => vec![self.0.bots.make(FIRST, 0, "")?],
        };
        let all = self.lock();
        let row = |bot: Bot| match all.list.get(&bot.id) {
            Some(listed) => listed.row.clone(),
            None => row(&bot),
        };
        let is_there = |bot: &Bot| !all.deleting.contains_key(&bot.id);
        Ok(bots.into_iter().filter(is_there).map(row).collect())
    }

    /// The mark that the next Bot gets, when the user chooses no other.
    pub fn free_mark(&self) -> io::Result<usize> {
        let taken: Vec<_> = self.rows()?.iter().map(|row| row.mark).collect();
        Ok(bot::free_mark(&taken))
    }

    /// Makes a Bot with this name, which is to do the `task`. None when there is
    /// nothing to see in the name.
    pub fn make(&self, name: &str, mark: usize, task: &str) -> io::Result<Option<Row>> {
        if bot::name(name).is_empty() {
            return Ok(None);
        }
        Ok(Some(row(&self.0.bots.make(name, mark, task)?)))
    }

    /// What there is to change about a Bot, besides what its row shows.
    pub fn setup(&self, id: &str) -> io::Result<Setup> {
        self.is_there(id)?;
        self.prepare_notes(id);
        Ok(Setup {
            task: self.0.bots.task(id)?,
            notes: notes::all(&self.notes_of(id))?,
        })
    }

    /// Makes the folder for the notes of a Bot, or its first search in it fails. The first
    /// time, what Claude Code remembered for the Bot goes in there. It can take a moment, so
    /// nothing else is to wait for it.
    fn prepare_notes(&self, id: &str) {
        // The settings can be opened as it starts.
        let preparing = &self.0.preparing_notes;
        let _one = preparing.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = self.notes_of(id);
        let prepare = || {
            match fs::create_dir(&folder) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
                _ => {}
            }
            if self.bot(id)?.carried_over {
                return Ok(());
            }
            notes::carry_over(&self.kept_of(id).join("memory"), &folder)?;
            self.0.bots.change(id, |bot| bot.carried_over = true)
        };
        // The Bot does without, and the next time it is tried again.
        if let Err(error) = prepare() {
            log::error!("failed to prepare the notes of a Bot: {error}");
        }
    }

    fn notes_of(&self, id: &str) -> PathBuf {
        self.0.bots.folder(id).join(notes::FOLDER)
    }

    /// What the Claude Code of a Bot would go by if it started now.
    fn look(&self, id: &str) -> Option<Look> {
        let look = || Ok::<_, io::Error>(Look::new(&self.bot(id)?, &self.0.bots.task(id)?));
        look()
            .inspect_err(|error| log::error!("failed to read what a Bot is to do: {error}"))
            .ok()
    }

    /// Fails for a Bot that nothing can be asked of any more.
    fn is_there(&self, id: &str) -> io::Result<()> {
        if self.lock().deleting.contains_key(id) {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.bot(id).map(|_| ())
    }

    /// Changes what the user changed about a Bot. A name with nothing to see in it stays
    /// what it was. The row is told either way, as the name can be another one than the
    /// user wrote.
    pub fn set_up(&self, id: &str, changes: Changes) -> io::Result<Row> {
        self.is_there(id)?;
        let name = changes.name.map(|name| bot::name(&name));
        let name = name.filter(|name| !name.is_empty());
        let put = self.put(id, |bot, task| {
            bot.name = name.unwrap_or_else(|| bot.name.clone());
            bot.mark = changes.mark.unwrap_or(bot.mark);
            *task = changes.task.unwrap_or_else(|| task.clone());
        });
        put.map(|put| put.row)
    }

    /// Has Claude Code not delete the conversations of the Bots that nobody talked to
    /// for long. Besides, they are kept only while the Bot runs ([`keep`]).
    pub fn keep_all(&self) -> io::Result<()> {
        for bot in self.0.bots.all()?.unwrap_or_default() {
            for session in &bot.sessions {
                if let Err(error) = keep::keep(&self.0.means.logs, session) {
                    log::error!("failed to keep the conversation {session}: {error}");
                }
            }
        }
        Ok(())
    }

    /// Tells the user of what broke off when Hako ended the last time, without them opening
    /// the window for it. Nothing goes on by itself.
    pub fn tell_of_unfinished(&self) -> io::Result<()> {
        for bot in self.0.bots.all()?.unwrap_or_default() {
            if bot.unfinished.values().any(|knows| !knows)
                && let Err(error) = self.read(&bot.id)
            {
                log::error!("failed to read the conversation of a Bot: {error}");
            }
        }
        Ok(())
    }

    /// Reads the conversations that are not read yet, for what each Bot said last.
    pub fn read_all(&self) -> io::Result<()> {
        for bot in self.0.bots.all()?.unwrap_or_default() {
            if let Err(error) = self.read(&bot.id) {
                log::error!("failed to read the conversation of a Bot: {error}");
            }
        }
        Ok(())
    }

    /// Tells all of the conversation with a Bot or a worker and what comes of it from now
    /// on, and has it ready to be talked to.
    pub fn open(&self, id: &str) -> io::Result<()> {
        let bot = bot_of(id);
        if let Err(error) = self.read(bot) {
            if error.kind() == io::ErrorKind::NotFound {
                return Err(error);
            }
            let title = self.bot(bot).ok();
            let title = title.and_then(|bot| workers::title(&bot, id));
            let mut all = self.lock();
            let left = all.view.open.replace(id.into());
            self.leave(&mut all, left);
            self.cannot_read(id, title, &error);
            return Ok(());
        }
        let mut all = self.lock();
        // It can be gone by now.
        let talk = all.talks.get(id).ok_or(io::ErrorKind::NotFound)?;
        let is_here = talk.conversation.is_some();
        let bots = all.talks.get(bot).into_iter();
        let has_failed = bots
            .chain([talk])
            .any(|talk| talk.failure.is_some() || matches!(talk.state(), State::Failed(_)));
        let left = all.view.open.replace(id.into());
        if is_here {
            self.show(&all, id);
        }
        if left.as_deref() != Some(id) {
            self.leave(&mut all, left);
        }
        self.list(&mut all, bot);
        drop(all);
        if !is_here {
            // What there is to do with it needs no conversation.
            if let Err(error) = self.load(id) {
                let mut all = self.lock();
                let hand = all.talks.get_mut(id).and_then(|talk| talk.worker.as_mut());
                let title = hand.map(|hand| {
                    hand.is_unread = true;
                    hand.is.title.clone()
                });
                self.cannot_read(id, title, &error);
            }
        }
        // The user is to see what went wrong, and says when it goes on.
        if !has_failed {
            self.start(id);
        }
        Ok(())
    }

    /// There is why in the place of the conversation.
    fn cannot_read(&self, id: &str, title: Option<String>, error: &io::Error) {
        log::error!("failed to read a conversation: {error}");
        let opened = Told::Opened {
            title,
            items: Vec::new(),
            writing: String::new(),
            state: State::Failed(Trouble::no_conversation(error.to_string())),
            queue: Vec::new(),
            held: None,
            runs: Box::default(),
            asking: Vec::new(),
            known: Vec::new(),
            compacting: None,
        };
        (self.0.tell)(id, opened);
    }

    /// Tells all that there is to show of the conversation that is open.
    fn show(&self, all: &All, id: &str) {
        let talk = &all.talks[id];
        let Some(conversation) = &talk.conversation else {
            return;
        };
        let listed = all.list.get(id);
        let of_workers = listed.map(|listed| (listed.asking.clone(), listed.known.clone()));
        let (asking, known) = of_workers.unwrap_or_default();
        let opened = Told::Opened {
            title: talk.worker.as_ref().map(|hand| hand.is.title.clone()),
            items: conversation.items(None, PAGE).to_vec(),
            writing: conversation.writing().into(),
            compacting: conversation.compacting().map(String::from),
            state: talk.state(),
            queue: talk.waiting.queue().to_vec(),
            held: talk.whys(),
            runs: Box::new(talk.runs.clone()),
            asking,
            known,
        };
        (self.0.tell)(id, opened);
    }

    /// The user wants a Bot or a worker to go on that something kept from it. Where it
    /// broke off, it has to be told so, unless there is something else that it is to read.
    /// The workers that stopped with Hako go on with their Bot.
    pub fn go_on(&self, id: &str) -> io::Result<()> {
        let failed = {
            let all = self.lock();
            let left = workers::left(id, &all.talks);
            let left = left
                .into_iter()
                .filter(|(_, trouble)| trouble.goes_on.is_some());
            let mut failed: Vec<_> = left.map(|(id, _)| id.to_string()).collect();
            let talk = all.talks.get(id);
            let talk = talk
                .filter(|talk| talk.failure.is_some() || matches!(talk.state(), State::Failed(_)));
            talk.map(|talk| {
                // The Bot hears that they go on before it does.
                failed.extend(talk.failure.is_some().then(|| id.to_string()));
                failed
            })
        };
        if let Some(failed) = failed {
            for id in &failed {
                self.have_go_on(id)?;
            }
            self.start_for(bot_of(id), &failed);
            return Ok(());
        }
        let signs_in = {
            let all = self.lock();
            match all.talks.get(id) {
                Some(talk) if talk.is_signed_out(talk.conversation.as_ref()) => !talk.is_signed_in,
                _ => {
                    drop(all);
                    return self.open(id);
                }
            }
        };
        if signs_in {
            self.sign_in(id);
        } else {
            // For another one.
            self.say_again(id);
        }
        Ok(())
    }

    fn have_go_on(&self, id: &str) -> io::Result<()> {
        let said = new_uuid()?;
        self.act(id, |talk, ask| {
            talk.waiting.go_on();
            let failure = talk.failure.as_ref();
            let broke_off =
                talk.cut_off || talk.is_left || failure.is_some_and(Trouble::is_in_the_middle);
            let changes = if broke_off && !talk.waiting.is_any_next() {
                talk.waiting.say(&said, vec![GO_ON.into()], false);
                talk.says(&said, &[GO_ON.into()])
            } else {
                Vec::new()
            };
            talk.try_again();
            talk.give(&self.0.pictures, ask);
            changes
        });
        Ok(())
    }

    /// The user goes to the conversation with a Bot, but not in the page. It is the one
    /// they look at from here on, before the page shows it.
    pub fn go_to(&self, id: &str) -> io::Result<()> {
        self.open(id)?;
        (self.0.tell)(id, Told::GoTo);
        Ok(())
    }

    /// Has the user sign in to Claude in their browser. Nobody tells when they close the
    /// page there, so asked again it opens another one, and the one before is given up.
    fn sign_in(&self, id: &str) {
        let mut all = self.lock();
        all.sign_ins += 1;
        let number = all.sign_ins;
        let mut bots = all.signing_in.take().map_or(Vec::new(), |last| last.bots);
        if !bots.iter().any(|bot| bot == id) {
            bots.push(id.into());
        }
        all.signing_in = Some(SignIn {
            number,
            since: Instant::now(),
            bots,
            _going: None,
        });
        drop(all);
        let talks = self.clone();
        thread::spawn(move || {
            let means = &talks.0.means;
            let claude_code = (means.claude_code)(&|_, _| {});
            let is_this = |last: &mut SignIn| last.number == number;
            // It can take long to get it, and be given up meanwhile.
            if talks
                .lock()
                .signing_in
                .as_mut()
                .is_none_or(|last| !is_this(last))
            {
                return;
            }
            let started = claude_code.and_then(|claude_code| (means.sign_in)(&claude_code));
            let (going, is_signed_in) = match started {
                Ok(started) => started,
                Err(no) => {
                    if let No::Failed(error) = no {
                        log::error!("failed to have the user sign in to Claude: {error}");
                    }
                    talks.lock().signing_in.take_if(is_this);
                    return;
                }
            };
            match talks
                .lock()
                .signing_in
                .as_mut()
                .filter(|last| last.number == number)
            {
                Some(this) => this._going = Some(going),
                // Asked again meanwhile.
                None => drop(going),
            }
            let is_signed_in = is_signed_in();
            let done = talks.lock().signing_in.take_if(is_this);
            let Some(done) = done else { return };
            log::info!("the user signed in to Claude: {is_signed_in}");
            if !is_signed_in {
                return;
            }
            // Not one that nobody opened since Hako started. A worker is for its Bot to
            // see to, unless the user wanted it to go on.
            let mut bots = done.bots;
            for (id, talk) in &mut talks.lock().talks {
                talk.is_signed_in = true;
                if talk.stage == Stage::On && talk.worker.is_none() && !bots.contains(id) {
                    bots.push(id.clone());
                }
            }
            for bot in bots {
                talks.say_again(&bot);
            }
        });
    }

    /// Says to a Bot or a worker what it did not get, as the user was not signed in.
    fn say_again(&self, id: &str) {
        // The user can have left the one with a worker meanwhile.
        let left = {
            let all = self.lock();
            let talk = all.talks.get(id).filter(|talk| talk.conversation.is_none());
            let hand = talk.and_then(|talk| talk.worker.as_ref());
            hand.map(|hand| hand.is.sessions.clone())
        };
        let left = left.and_then(|sessions| {
            let kept = self.kept(&sessions, None);
            kept.inspect_err(|error| log::error!("failed to read a conversation: {error}"))
                .ok()
        });
        let said = match new_uuid() {
            Ok(said) => said,
            Err(error) => {
                log::error!("failed to make a UUID: {error}");
                return;
            }
        };
        self.act(id, |talk, ask| {
            let conversation = talk.conversation.as_ref().or(left.as_ref());
            if !talk.is_signed_out(conversation) {
                return Vec::new();
            }
            // Else it was in the middle of something.
            let parts = conversation.and_then(Conversation::unread);
            let parts = parts.unwrap_or_else(|| vec![GO_ON.into()]);
            let changes = if talk.waiting.say(&said, parts.clone(), false) {
                talk.says(&said, &parts)
            } else {
                Vec::new()
            };
            talk.make_way(ask);
            talk.give(&self.0.pictures, ask);
            changes
        });
        self.start(id);
    }

    /// The first file with settings that keep a Bot from going on.
    pub fn unread_settings(&self, id: &str) -> Option<PathBuf> {
        let all = self.lock();
        let trouble = all.talks.get(id)?.failure.as_ref()?;
        Some(trouble.files.first()?.path.clone())
    }

    /// The Bot or worker whose conversation the window shows.
    pub fn shown(&self) -> Option<String> {
        self.lock().view.open.clone()
    }

    /// Whether there is a conversation with this Bot or worker, among those that were read
    /// or handed on.
    pub fn has(&self, id: &str) -> bool {
        self.lock().talks.contains_key(id)
    }

    /// The window came to the front, or another one did.
    pub fn in_front(&self, in_front: bool) {
        let mut all = self.lock();
        all.view.in_front = in_front;
        if let Some(id) = all.view.open.clone() {
            self.list(&mut all, bot_of(&id));
        }
    }

    /// The window closed. The Bots go on.
    pub fn close(&self) {
        let mut all = self.lock();
        let left = mem::take(&mut all.view).open;
        self.leave(&mut all, left);
    }

    /// Hako quits, and Claude Code with it. Nobody can answer any more, and nothing else
    /// says that there was a question of an MCP server.
    pub fn end(&self) {
        let mut all = self.lock();
        let asks = |(_, talk): &(&String, &Talk)| talk.asks.iter().any(Question::is_of_server);
        let ids: Vec<_> = all
            .talks
            .iter()
            .filter(asks)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            self.change(&mut all, &id, |talk, _| {
                talk.take_back(Question::is_of_server)
            });
        }
    }

    /// The user went elsewhere from the conversation that was open, and is to come back
    /// when something in it still waits for an answer.
    fn leave(&self, all: &mut All, left: Option<String>) {
        let Some(id) = left else {
            return;
        };
        if let Some(talk) = all.talks.get_mut(&id) {
            talk.close();
        }
        let bot = bot_of(&id);
        if let Some(listed) = all.list.get_mut(bot) {
            listed.news.leave();
        }
        self.list(all, bot);
    }

    /// Whether the list shows the workers of a Bot, from now on.
    pub fn expand(&self, bot: &str, expanded: bool) {
        // First, as it can be read just now ([`Talks::read`]).
        self.write(bot, |bot| bot.expanded = expanded);
        if let Some(listed) = self.lock().list.get_mut(bot) {
            listed.row.expanded = expanded;
            // The page can have been told something else of it since.
            (self.0.tell)(bot, Told::Row(listed.row.clone()));
        }
    }

    /// The user says something, which is in the queue while the Bot is at work. When it
    /// `answers` what the Bot waits for, it is read at once. False when it is not said, as
    /// the Bot was not opened.
    pub fn say(&self, id: &str, parts: &[Part], answers: bool) -> io::Result<bool> {
        let said = new_uuid()?;
        // Claude Code reads a command only once the answer it works on is over.
        let answers = answers && !said::text(parts).starts_with('/');
        self.renew();
        let mut is_said = false;
        let look = (id == bot_of(id)).then(|| self.look(id)).flatten();
        self.act(id, |talk, ask| {
            if talk.is_over() || talk.worker.as_ref().is_some_and(|hand| hand.is_unread) {
                return Vec::new();
            }
            is_said = true;
            self.0.drafts.sent(id, parts);
            talk.held = None;
            let answered = if answers {
                mem::take(&mut talk.asks)
            } else {
                Vec::new()
            };
            // What is said in the middle of something is for the one that is at it.
            let goes_by_another = look.is_some() && talk.goes_by.is_some() && talk.goes_by != look;
            let is_outdated = goes_by_another && !talk.has_next() && answered.is_empty();
            if is_outdated || talk.is_signed_out(talk.conversation.as_ref()) {
                talk.make_way(ask);
            }
            let waits = talk.is_at_work() && answered.is_empty();
            let mut changes = if talk.waiting.say(&said, parts.to_vec(), waits) {
                talk.says(&said, parts)
            } else {
                Vec::new()
            };
            talk.try_again();
            talk.give(&self.0.pictures, ask);
            // After it, as Claude goes on with what it has once these are answered.
            for question in answered {
                let line = question.answer(&Answer::Reply);
                ask(Ask::Send { line });
                changes.extend(talk.is_over_with(&question, question.answered(&Answer::Reply)));
            }
            changes
        });
        if is_said {
            self.give_up(id);
            self.start(id);
        }
        Ok(is_said)
    }

    /// The user goes on with the Bot, so that it no longer has to show what no worker can
    /// go on with.
    fn give_up(&self, id: &str) {
        let mut all = self.lock();
        let left = workers::left(id, &all.talks).into_iter();
        let over = left.filter(|(_, trouble)| trouble.goes_on.is_none());
        let over: Vec<_> = over.map(|(id, _)| id.to_string()).collect();
        for id in over {
            self.change(&mut all, &id, |talk, _| {
                talk.is_left = false;
                Vec::new()
            });
        }
    }

    /// Where Claude Code has the conversations of a Bot, and what it remembered
    /// before a Bot had notes.
    fn kept_of(&self, id: &str) -> PathBuf {
        let folder = self.0.bots.folder(id);
        self.0.means.logs.join(keep::project_of(&folder))
    }

    /// Has the Bot read all of the queue at once, and leave what it does for that.
    pub fn read_now(&self, id: &str) -> io::Result<()> {
        let asked = new_uuid()?;
        self.act(id, |talk, ask| {
            talk.waiting.go_on();
            talk.try_again();
            talk.give(&self.0.pictures, ask);
            if !talk.waiting.is_any_next() {
                return Vec::new();
            }
            // Before it, as a command would count as failed after it.
            let mut changes = Vec::new();
            for question in mem::take(&mut talk.asks) {
                let line = question.answer(&Answer::Reply);
                ask(Ask::Send { line });
                changes.extend(talk.is_over_with(&question, question.answered(&Answer::Reply)));
            }
            if talk.busy {
                let line = waiting::read_now(&asked);
                ask(Ask::Send { line });
            }
            changes
        });
        self.start(id);
        Ok(())
    }

    /// Stops the Bot. What it did not read goes back to the user.
    pub fn stop(&self, id: &str) -> io::Result<()> {
        let asked = new_uuid()?;
        self.act(id, |talk, ask| match talk.stage {
            Stage::On if talk.is_at_work() => {
                talk.stopped = true;
                // Claude Code could go on with the queue once it has an answer. The last
                // one goes back first, as each comes above what is in the box.
                let mut changes = Vec::new();
                if !talk.asks.is_empty() {
                    for (at, text) in talk.waiting.queue().to_vec().iter().enumerate().rev() {
                        let request = format!("{asked}-{at}");
                        let (line, back) = talk.waiting.take_one(&text.id, true, request);
                        if let Some(line) = line {
                            ask(Ask::Send { line });
                        }
                        changes.extend(talk.get_back(back));
                    }
                }
                // Before it stops, as a command would not count as refused after that.
                for question in mem::take(&mut talk.asks) {
                    let line = question.stop();
                    ask(Ask::Send { line });
                    changes.extend(talk.is_over_with(&question, question.became(Became::Skipped)));
                }
                let (line, back) = talk.waiting.stop(asked);
                ask(Ask::Send { line });
                changes.extend(talk.get_back(back));
                changes
            }
            Stage::Preparing => {
                let back = talk.waiting.take_all();
                talk.get_back(back)
            }
            _ => Vec::new(),
        });
        Ok(())
    }

    /// Takes the text with the ID `said` out of the queue, unless the Bot reads it
    /// before. The user gets it `back`, or does not want it any more.
    pub fn take_out(&self, id: &str, said: &str, back: bool) -> io::Result<()> {
        let asked = new_uuid()?;
        self.act(id, |talk, ask| {
            let (line, back) = talk.waiting.take_one(said, back, asked);
            if let Some(line) = line {
                ask(Ask::Send { line });
            }
            talk.get_back(back)
        });
        Ok(())
    }

    /// What the user has written to each Bot and not sent, and what goes back there. No
    /// change of either is between the two.
    pub fn written(&self) -> (HashMap<String, Vec<Part>>, HashMap<String, Vec<Returned>>) {
        let all = self.lock();
        (self.0.drafts.all(), returned(&all))
    }

    /// Keeps what the user has written and not sent. The page took back all up to the one
    /// with the number `took`, which is in it now.
    pub fn write_draft(&self, id: &str, draft: Vec<Part>, took: Option<u64>) {
        let mut all = self.lock();
        // It can be gone by now, and would leave a file.
        let bot = bot_of(id);
        if all.deleting.contains_key(bot) || !self.0.bots.has(bot) {
            return;
        }
        self.0.drafts.write(id, draft);
        if let (Some(number), Some(talk)) = (took, all.talks.get_mut(id)) {
            talk.returned.retain(|returned| returned.number > number);
            self.keep(id, talk);
        }
    }

    /// Hako quits.
    pub fn write_drafts(&self) {
        self.0.drafts.write_all();
    }

    /// Has the file hold what is lost otherwise when Hako ends now.
    fn keep(&self, id: &str, talk: &Talk) {
        let (said, back) = talk.waiting.if_it_ended();
        let returned = talk.returned.iter().map(|returned| returned.parts.clone());
        self.0.drafts.keep(id, said, returned.chain(back).collect());
    }

    /// There is nothing in the box to write in to a Bot or a worker. What is on its way there
    /// comes after that.
    pub fn is_empty(&self, id: &str) {
        self.act(id, |talk, _| {
            if talk.returned.is_empty() {
                talk.held = None;
            }
            Vec::new()
        });
    }

    /// The user chooses what a Bot or a worker runs with, from now on.
    pub fn choose(&self, id: &str, choice: Choice) {
        self.act(id, |talk, ask| {
            let chosen = talk.runs.choose(choice, talk.is_running()).clone();
            self.write(bot_of(id), |bot| match &talk.worker {
                Some(hand) => hand.chose(bot, &chosen),
                None => bot.runs = chosen.clone(),
            });
            if talk.stage == Stage::On {
                ask(Ask::Choose(chosen));
            }
            Vec::new()
        });
    }

    /// Changes something of a Bot or a worker that was read, and says whether it was. What
    /// its Claude Code is asked for meanwhile gets there only when it runs.
    fn act(&self, id: &str, change: impl FnOnce(&mut Talk, &dyn Fn(Ask)) -> Vec<Change>) -> bool {
        self.change(&mut self.lock(), id, change)
    }

    /// The user answers the question with the ID `question` in the conversation of a Bot
    /// or a worker, unless it was taken back.
    pub fn answer(&self, id: &str, question: &str, answer: &Answer) {
        self.act(id, |talk, ask| {
            if let Some(at) = talk.asks.iter().position(|asks| asks.id == question) {
                let asked = talk.asks.remove(at);
                let line = asked.answer(answer);
                ask(Ask::Send { line });
                talk.stopped |= asked.is_stopped_by(answer);
                return talk.is_over_with(&asked, asked.answered(answer));
            }
            Vec::new()
        });
    }

    /// Keeps what the user filled in so far, for when they come back to it.
    pub fn fill(&self, id: &str, question: &str, filled: &serde_json::Value) {
        let mut all = self.lock();
        let All { talks, list, .. } = &mut *all;
        let own = talks.get_mut(id).map(|talk| talk.asks.iter_mut());
        // The one of a worker is also in the conversation of its Bot.
        let of_worker = list.get_mut(bot_of(id)).map(|listed| {
            let asking = listed.asking.iter_mut();
            let is_it = asking.filter(|asking| asking.worker == id);
            is_it.map(|asking| &mut asking.question)
        });
        let all = own
            .into_iter()
            .flatten()
            .chain(of_worker.into_iter().flatten());
        for asks in all.filter(|asks| asks.id == question) {
            asks.filled = Some(filled.clone());
        }
    }

    /// The page that the question with this ID wants the user to open, while it is asked.
    pub fn page(&self, id: &str, question: &str) -> Option<String> {
        let all = self.lock();
        let mut asks = all.talks.get(id)?.asks.iter();
        let (page, _) = asks.find(|asks| asks.id == question)?.page()?;
        Some(page.url.clone())
    }

    /// The user had it opened.
    pub fn opened(&self, id: &str, question: &str) {
        self.act(id, |talk, _| {
            let mut asks = talk.asks.iter_mut();
            if let Some(asks) = asks.find(|asks| asks.id == question) {
                asks.was_opened();
            }
            Vec::new()
        });
    }

    /// The items before the one with the ID `before`.
    pub fn earlier(&self, id: &str, before: &str) -> Vec<Item> {
        let all = self.lock();
        let talk = all.talks.get(id);
        let conversation = talk.and_then(|talk| talk.conversation.as_ref());
        conversation.map_or(Vec::new(), |conversation| {
            conversation.items(Some(before), PAGE).to_vec()
        })
    }

    /// What to offer after a `/`, none until its Claude Code ran.
    pub fn commands(&self, id: &str) -> Arc<Commands> {
        let all = self.lock();
        let talk = all.talks.get(id);
        talk.map_or_else(Arc::default, |talk| talk.commands.clone())
    }

    /// What came out of the step with the ID `step`.
    pub fn output(&self, id: &str, step: &str) -> Option<Output> {
        self.lock()
            .talks
            .get(id)?
            .conversation
            .as_ref()?
            .output(step)
            .cloned()
    }

    /// What was found of something that the user attaches, as a part of what they say. None
    /// when it is no image and has no file.
    pub fn attach(&self, Found { path, image }: Found) -> io::Result<Option<Part>> {
        if let Some(image) = image {
            let id = new_uuid()?;
            if let Some(Size { width, height, .. }) = self.0.pictures.attach(&id, &image)? {
                return Ok(Some(Part::Image(Image {
                    id,
                    path,
                    width,
                    height,
                })));
            }
        }
        Ok(path.map(|path| Part::File(said::File { path })))
    }

    /// Keeps what is in a file that is nowhere for the Bot or the worker with this ID, for
    /// as long as the Bot is there: Claude Code only gets to know where the file is.
    pub fn keep_file(&self, id: &str, name: &str, data: &[u8]) -> io::Result<Part> {
        let bot = bot_of(id);
        let bots = self.0.bots.all()?.unwrap_or_default();
        // It can be gone by now, and its folder would be there again.
        if !bots.iter().any(|known| known.id == bot) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "the Bot is gone"));
        }
        let folder = self.0.bots.folder(bot).join(ATTACHED).join(new_uuid()?);
        fs::create_dir_all(&folder)?;
        let name = Path::new(name).file_name().unwrap_or(ATTACHED.as_ref());
        let file = folder.join(name);
        fs::write(&file, data)?;
        let path = file.to_string_lossy().into_owned();
        Ok(Part::File(said::File { path }))
    }

    /// The image with this ID and its form, which is attached or in a conversation.
    pub fn picture(&self, id: &str) -> Option<(&'static str, Vec<u8>)> {
        self.0.pictures.read(id)
    }

    /// The Bots that are at something for the user, or have a worker that is, also while it
    /// waits for an answer. In the order of the list.
    pub fn at_work(&self) -> Vec<Row> {
        let all = self.lock();
        let talks = all.talks.iter();
        let at_work = talks.filter(|(_, talk)| talk.runs_something() || talk.is_at_work());
        let bots: HashSet<_> = at_work.map(|(id, _)| bot_of(id)).collect();
        let listed = bots.into_iter().filter_map(|bot| all.list.get(bot));
        let mut rows: Vec<_> = listed.map(|listed| listed.row.clone()).collect();
        rows.sort_by(|one, other| one.id.cmp(&other.id));
        rows
    }

    pub fn is_any_at_work(&self) -> bool {
        !self.at_work().is_empty()
    }

    /// Whether something is on its way that the next Hako would have to begin anew, or could
    /// not show any more. What a Bot is at goes on there ([`Talks::hand_on`]).
    pub fn is_any_busy(&self) -> bool {
        let all = self.lock();
        let is_preparing = |talk: &Talk| talk.stage == Stage::Preparing;
        let signs_in = |signing_in: &SignIn| signing_in.since.elapsed() < SIGN_IN_TIME;
        !all.deleting.is_empty()
            || all.signing_in.as_ref().is_some_and(signs_in)
            || all.talks.values().any(is_preparing)
    }

    fn lock(&self) -> MutexGuard<'_, All> {
        self.0.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the conversation with a Bot, unless it was. It takes a moment when it
    /// is long, and nothing waits for it.
    fn read(&self, id: &str) -> io::Result<()> {
        if self.lock().list.contains_key(id) {
            return Ok(());
        }
        let bot = self.bot(id)?;
        let folder = self.folder_of(id);
        let mut conversation = self.kept(&bot.sessions, Some(&folder))?;
        // Only what was said to a worker has to be looked for in its conversation.
        let of_workers: HashMap<_, _> = (bot.workers.iter())
            .map(|worker| (workers::name(id, worker), worker))
            .filter(|(id, _)| !self.0.drafts.said(id).is_empty())
            .filter_map(|(id, worker)| Some((id, self.kept(&worker.sessions, None).ok()?)))
            .collect();
        conversation.end_all(&bot.unanswered);
        let mut asked = self.0.bots.asked(id)?;
        let own: Vec<_> = asked.extract_if(.., |asked| asked.of == id).collect();
        conversation.put_in(&own);
        self.0.pictures.add(conversation.take_pictures());
        let words = conversation.words();
        let talk = Talk {
            sessions: bot.sessions,
            conversation: Some(conversation),
            unanswered: bot.unanswered.clone(),
            asked: own,
            ..Talk::new(id, bot.runs)
        };
        // It can have been read here and there at once, and be at work already.
        let mut all = self.lock();
        if all.deleting.contains_key(id) {
            return Ok(());
        }
        if let Entry::Vacant(place) = all.list.entry(id.into()) {
            // As it is now: that took a moment.
            let now = self.bot(id)?;
            let knows = now.unfinished.get(id) == Some(&true);
            place.insert(Listed {
                row: row(&now),
                news: News::new(words, bot.unread, knows),
                is_kept: bot.unread,
                asking: Vec::new(),
                known: Vec::new(),
            });
            all.talks.insert(id.into(), talk);
            for worker in bot.workers {
                let (id, mut talk) = Talk::of_worker(id, worker, &bot.unanswered);
                talk.asked = asked.extract_if(.., |asked| asked.of == id).collect();
                all.talks.insert(id, talk);
            }
            self.pick_up(&mut all, &now, &of_workers);
            self.list(&mut all, id);
        }
        Ok(())
    }

    /// Has the Bot, which was just read, and its workers as they were when Hako ended. What
    /// was in the middle of something broke off, and what nobody read is in the queue, but
    /// nothing goes on until the user says so.
    fn pick_up(&self, all: &mut All, bot: &Bot, of_workers: &HashMap<String, Conversation>) {
        let mut unfinished = BTreeMap::new();
        for id in workers::with(&bot.id, &all.talks) {
            let Some(talk) = all.talks.get_mut(&id) else {
                continue;
            };
            let conversation = talk.conversation.as_ref().or(of_workers.get(&id));
            let mut said = self.0.drafts.said(&id);
            said.retain(|text| conversation.is_none_or(|kept| !kept.has(&text.id)));
            talk.waiting = Waiting::left_over(said);
            if bot.unfinished.contains_key(&id) && !talk.is_over() {
                talk.failure = Some(Trouble::stopped());
                talk.cut_off = true;
                talk.is_left = talk.worker.is_some();
            } else {
                // The user stopped it, or nobody is there to read that any more.
                let back = talk.waiting.take_all();
                talk.get_back(back);
                for returned in &talk.returned {
                    (self.0.tell)(&id, Told::Returned(returned.clone()));
                }
            }
            self.keep(&id, talk);
            unfinished.extend(talk.unfinished().map(|knows| (id, knows)));
        }
        if unfinished != bot.unfinished {
            self.write(&bot.id, |bot| bot.unfinished.clone_from(&unfinished));
        }

        // The user hears of the Bot itself as of any that broke off, and else of a worker.
        let is_new =
            |id: &str| unfinished.contains_key(id) && bot.unfinished.get(id) != Some(&true);
        let workers = workers::of(&bot.id, &all.talks);
        let worker = workers.iter().find(|(id, ..)| is_new(id));
        if let Some((_, hand, _)) = worker
            && !is_new(&bot.id)
            && let Some(listed) = all.list.get_mut(&bot.id)
        {
            listed.news.broke_off();
            (self.0.notify)(notices::Told::New(Notice {
                id: notices::of_words(&bot.id),
                title: bot.name.clone(),
                body: words::notice_of_stopped_worker(&hand.is.title),
            }));
        }
    }

    /// The folder of a Bot as Claude Code has it, which goes to where a link leads.
    fn folder_of(&self, id: &str) -> PathBuf {
        let folder = self.0.bots.folder(id);
        folder.canonicalize().unwrap_or(folder)
    }

    /// What Claude Code keeps of these conversations, as one.
    /// `folder` is as in [`Conversation::kept`].
    fn kept(&self, sessions: &[String], folder: Option<&Path>) -> io::Result<Conversation> {
        let files: io::Result<Vec<_>> = sessions.iter().map(|id| self.log(id)).collect();
        Conversation::kept(&files?, folder)
    }

    fn bot(&self, id: &str) -> io::Result<Bot> {
        let bots = self.0.bots.all()?.unwrap_or_default();
        let bot = bots.into_iter().find(|bot| bot.id == id);
        Ok(bot.ok_or(io::ErrorKind::NotFound)?)
    }

    /// The file that Claude Code keeps a conversation in, by its ID there.
    fn log(&self, session: &str) -> io::Result<Option<PathBuf>> {
        keep::find(&self.0.means.logs, session)
    }

    /// Changes something of a Bot or a worker that was read, and tells what is different
    /// after it. Whether it was read.
    fn change(
        &self,
        all: &mut All,
        id: &str,
        change: impl FnOnce(&mut Talk, &dyn Fn(Ask)) -> Vec<Change>,
    ) -> bool {
        let All {
            hako_bots,
            talks,
            view,
            ..
        } = &mut *all;
        let Some(talk) = talks.get_mut(id) else {
            return false;
        };
        let bot = bot_of(id);
        let (state, returns) = (talk.state(), talk.returns);
        let (queue, runs) = (talk.waiting.queue().to_vec(), talk.runs.clone());
        let (commands, held) = (talk.commands.clone(), talk.whys());
        let (unanswered, unfinished) = (talk.unanswered(), talk.unfinished());
        let asked = talk.asked.len();
        let changes = change(talk, &|what| {
            if let Some((_, ask)) = &hako_bots {
                ask.ask(request(id, what));
            }
        });
        let only_writes = !changes.is_empty()
            && changes
                .iter()
                .all(|change| matches!(change, Change::Writes(_)));
        // Not before all of it was told.
        let shows = view.shows(id) && talk.conversation.is_some();
        if shows && !changes.is_empty() {
            (self.0.tell)(id, Told::Changed(changes));
        }
        // They come in a great many, and change nothing of the rest.
        if only_writes {
            return true;
        }
        if talk.asked.len() > asked
            && let Err(error) = self.0.bots.keep_asked(bot, &talk.asked[asked..])
        {
            log::error!("failed to keep what an MCP server asked: {error}");
        }
        let now = talk.unanswered();
        if now != unanswered {
            // Those of the Bot and all of its workers are in there.
            self.write(bot, |bot| {
                bot.unanswered.retain(|id| !unanswered.contains(id));
                bot.unanswered.extend(now);
            });
        }
        let now = talk.unfinished();
        if now != unfinished {
            self.write(bot, |bot| match now {
                Some(knows) => drop(bot.unfinished.insert(id.into(), knows)),
                None => drop(bot.unfinished.remove(id)),
            });
        }
        self.keep(id, talk);
        let now = talk.state();
        if shows {
            if talk.waiting.queue() != queue {
                (self.0.tell)(id, Told::Queue(talk.waiting.queue().to_vec()));
            }
            if talk.whys() != held {
                (self.0.tell)(id, Told::Held(talk.whys()));
            }
            if talk.runs != runs {
                (self.0.tell)(id, Told::Runs(talk.runs.clone()));
            }
            if !Arc::ptr_eq(&talk.commands, &commands) {
                (self.0.tell)(id, Told::Commands);
            }
            if now != state {
                (self.0.tell)(id, Told::Now(now));
            }
        }
        for returned in &talk.returned {
            if returned.number > returns {
                (self.0.tell)(id, Told::Returned(returned.clone()));
            }
        }
        self.list(all, bot);
        true
    }

    /// Tells what is different in the list, now that something of a Bot or one of its
    /// workers is, or the user looks at something else.
    fn list(&self, all: &mut All, bot: &str) {
        let All {
            talks, list, view, ..
        } = all;
        let left = workers::left(bot, talks);
        let trouble = workers::why_left(&left).cloned();
        let (Some(talk), Some(listed)) = (talks.get_mut(bot), list.get_mut(bot)) else {
            return;
        };
        // What another Hako had it show stays so until its conversation is read.
        if talk.conversation.is_none() {
            return;
        }
        let state = talk.state();
        talk.of_workers = trouble;
        let now = talk.state();
        if now != state && view.shows(bot) && talk.conversation.is_some() {
            (self.0.tell)(bot, Told::Now(now.clone()));
        }

        let talk = &talks[bot];
        let workers = workers::of(bot, talks);
        if workers::ask(&workers, &mut listed.asking) && view.shows(bot) {
            (self.0.tell)(bot, Told::Asking(listed.asking.clone()));
        }
        let known = workers::known(&workers);
        if listed.known != known {
            listed.known = known;
            if view.shows(bot) {
                (self.0.tell)(bot, Told::Known(listed.known.clone()));
            }
        }

        let row = listed.row.clone();
        let conversation = talk.conversation.as_ref();
        let trouble = conversation.and_then(Conversation::trouble);
        let trouble = talk.failure.as_ref().or(trouble);
        let held_up = talk.held_up.as_ref().map(|holdup| &holdup.short);
        let shown = match &now {
            State::Failed(shown) if !shown.short.is_empty() => Some(shown),
            _ => trouble,
        };
        let short = held_up.or(shown.map(|trouble| &trouble.short));
        listed.row.says = match (talk.asks.first(), short) {
            (Some(asks), _) => asks.sentence.clone(),
            (None, Some(short)) => short.to_string(),
            (None, None) => conversation.map_or(String::new(), Conversation::last_words),
        };
        // As its conversation has it, so that the question is there wherever the list says so.
        listed.row.asks = matches!(now, State::Asks(_));
        listed.row.at_work = talk.is_at_work() && talk.asks.is_empty();
        listed.row.workers = workers::rows(&workers);
        let sees = |id: &str| view.in_front && view.shows(id);
        let asks = talk.asks.iter().map(|asks| (asks.id.clone(), sees(bot)));
        // The user answers them in either conversation.
        let of_workers = listed.asking.iter().map(|asking| {
            let id = format!("{}/{}", asking.worker, asking.question.id);
            (id, sees(bot) || sees(&asking.worker))
        });
        let held = talk.held.iter().map(|held| (held.id(bot), sees(bot)));
        // It goes back to the conversation with the worker.
        let of_each = workers.iter().filter_map(|(id, _, talk)| {
            // One that is stopped is not in the list any more.
            if talk.is_over() {
                return None;
            }
            let held = talk.held.as_ref()?;
            Some((held.id(id), sees(id)))
        });
        let at_work = talk.is_at_work();
        let came = listed.news.look(news::Now {
            seen: sees(bot),
            at_work,
            failed: talk.failure.is_some(),
            stopped: talk.stopped || all.is_ending,
            words: conversation.map_or(0, Conversation::words),
            asks: asks.chain(of_workers).collect(),
            held: held.chain(of_each).collect(),
        });
        let held = listed.held(talk);
        listed.row.says = match (talk.asks.first(), held.or(short.map(|short| &**short))) {
            (Some(asks), _) => asks.sentence.clone(),
            (None, Some(short)) => short.into(),
            (None, None) => conversation.map_or(String::new(), Conversation::last_words),
        };
        listed.row.unread = listed.news.is_any_but_asks();
        // What keeps it from going on comes as words too.
        let answered = came.said > 0 && !came.broke_off && trouble.is_none();
        for told in listed.notices(&came, talk) {
            (self.0.notify)(told);
        }
        for id in workers::with(bot, talks) {
            if let Some(talk) = talks.get_mut(&id) {
                talk.stopped &= talk.is_at_work();
            }
        }
        let is_kept = listed.news.is_kept();
        if mem::replace(&mut listed.is_kept, is_kept) != is_kept {
            self.write(bot, |bot| bot.unread = is_kept);
        }
        if listed.row != row {
            (self.0.tell)(bot, Told::Row(listed.row.clone()));
        }
        if answered {
            (self.0.tell)(bot, Told::Answered);
        }
    }

    fn write(&self, id: &str, change: impl FnOnce(&mut Bot)) {
        if let Err(error) = self.0.bots.change(id, change) {
            log::error!("failed to keep what is known of a Bot: {error}");
        }
    }

    /// Runs the Claude Code of a Bot, unless it runs. With a worker, that of its Bot, as
    /// Hako Bots knows of the worker from then on, and the Bot is to hear of it.
    fn start(&self, id: &str) {
        self.start_for(bot_of(id), &[id.into()]);
    }

    /// Does so for these of the Bot at once.
    fn start_for(&self, bot: &str, ids: &[String]) {
        let mut all = self.lock();
        let talk = all.talks.get(bot);
        if all.is_ending || !talk.is_some_and(|talk| talk.stage == Stage::Off) {
            return;
        }
        let ends = all.ends;
        for each in workers::with(bot, &all.talks) {
            self.change(&mut all, &each, |talk, _| {
                if talk.stage == Stage::Off {
                    talk.stage = Stage::Preparing;
                    // One that broke off goes on only when the user wants that one to.
                    let is_other = !ids.contains(&each);
                    let kept = |trouble: &Trouble| is_other && trouble.is_in_the_middle();
                    if talk.failure.take_if(|trouble| !kept(trouble)).is_some()
                        && is_other
                        && talk.cut_off
                        && !talk.waiting.is_any_next()
                    {
                        // What kept it from starting took the place of that.
                        talk.failure = Some(Trouble::stopped());
                    }
                }
                Vec::new()
            });
        }
        let (talks, id) = (self.clone(), bot.to_string());
        thread::spawn(move || {
            let means = &talks.0.means;
            let (program, path) = thread::scope(|scope| {
                let path = scope.spawn(|| (means.path)());
                let program = (means.claude_code)(&|got, whole| talks.downloads(got, whole));
                (
                    program,
                    path.join().unwrap_or_else(|_| Err("it panicked".into())),
                )
            });
            talks.prepare_notes(&id);
            // Without the tools that the user installed, there is still the rest.
            let path = path.unwrap_or_else(|error| {
                log::error!("failed to get the PATH of the user: {error}");
                std::env::var("PATH").unwrap_or_default()
            });
            let mut all = talks.lock();
            // They were all ended meanwhile, and this one can be on its way anew.
            if all.ends != ends {
                return;
            }
            let is_there = program.is_ok();
            let ran = program.and_then(|program| {
                program.start(|program| talks.run(&mut all, &id, program, path))
            });
            let trouble = match ran {
                Ok(()) => return,
                Err(No::Off) => None,
                Err(No::Failed(error)) => {
                    log::error!("a Bot cannot work: {error}");
                    Some(if is_there {
                        Trouble::not_started(error)
                    } else {
                        Trouble::no_claude_code()
                    })
                }
            };
            for id in workers::with(&id, &all.talks) {
                talks.change(&mut all, &id, |talk, _| match talk.stage {
                    Stage::Preparing if let Some(trouble) = &trouble => {
                        let trouble = talk.failure.clone().unwrap_or(trouble.clone());
                        talk.off(Some(trouble))
                    }
                    Stage::Preparing => talk.end_for_now(),
                    _ => Vec::new(),
                });
            }
        });
    }

    /// Every Bot that is to start waits for the same download.
    fn downloads(&self, got: u64, whole: u64) {
        let holdup = Some(Holdup::download(got, whole));
        let mut all = self.lock();
        let is_new = |talk: &Talk| talk.stage == Stage::Preparing && talk.held_up != holdup;
        let waits = all.talks.iter().filter(|(_, talk)| is_new(talk));
        let ids: Vec<_> = waits.map(|(id, _)| id.clone()).collect();
        for id in ids {
            self.change(&mut all, &id, |talk, _| {
                talk.held_up.clone_from(&holdup);
                Vec::new()
            });
        }
    }

    /// The number of the next Hako Bots, and who hears what that says.
    fn hears(&self, all: &mut All) -> (u64, impl Fn(Said) + Send + 'static) {
        all.started += 1;
        let number = all.started;
        let talks = Arc::downgrade(&self.0);
        let hear = move |said| {
            if let Some(inner) = Weak::upgrade(&talks) {
                Talks(inner).hear(number, said);
            }
        };
        (number, hear)
    }

    fn run(&self, all: &mut All, id: &str, program: &Path, path: String) -> Result<(), String> {
        if all.hako_bots.is_none() {
            let (number, hear) = self.hears(all);
            all.hako_bots = Some((number, (self.0.means.hako_bots)(Box::new(hear))?));
            all.is_old = false;
            // It counts anew.
            all.talks.values_mut().for_each(|talk| talk.last = 0);
        }
        let All {
            hako_bots: Some((_, ask)),
            talks,
            ..
        } = all
        else {
            return Ok(());
        };
        let Some(talk) = talks.get_mut(id) else {
            return Ok(());
        };

        // Claude Code cannot go on with one that nothing is said in: it ended before
        // it wrote that, or it deleted the file.
        let sessions = &mut talk.sessions;
        while let Some(last) = sessions.last() {
            // Not when it cannot tell, or the conversation is lost to the user.
            let file = self.log(last).map_err(|error| error.to_string())?;
            let is_said = file.map_or(Ok(false), |file| keep::is_anything_said(&file));
            if is_said.map_err(|error| error.to_string())? {
                break;
            }
            sessions.pop();
        }
        let (session, earlier) = match sessions.split_last() {
            Some((last, earlier)) => (Session::Resume(last.clone()), earlier.to_vec()),
            None => {
                let new = new_uuid().map_err(|error| error.to_string())?;
                (Session::New(new), Vec::new())
            }
        };
        // As it is now: the user can have given it another name.
        let bot = self.bot(id).map_err(|error| error.to_string())?;
        // Before Claude Code reads it, so that no change is missed.
        let goes_by = self.look(id);
        let logs = &self.0.means.logs;
        ask.ask(request(
            id,
            Ask::Start(Start {
                program: program.to_path_buf(),
                folder: self.0.bots.folder(id),
                path,
                session,
                arguments: [
                    vec![
                        "--settings".into(),
                        // It has notes in the place of what Claude Code remembers. The
                        // variable wins over the setting `autoMemoryEnabled`, and the user can
                        // have it at 0.
                        json!({
                            "env": {"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1"},
                            KEEPS_ALL.0: KEEPS_ALL.1,
                        })
                        .to_string(),
                    ],
                    arguments(instructions::of_bot(&bot.name)),
                ]
                .concat(),
                workers: Some(Box::new(Workers {
                    arguments: arguments(instructions::of_worker(&bot.name)),
                    logs: logs.clone(),
                    worktrees: self.0.means.worktrees.clone(),
                    known: bot.workers,
                })),
                keep: Some(Keep {
                    logs: logs.clone(),
                    earlier,
                }),
                runs: bot.runs,
            }),
        ));
        if let Some(talk) = talks.get_mut(id) {
            talk.goes_by = goes_by;
        }
        // What the Bot is told of its workers comes before what it gets.
        let mut ids = workers::with(id, &all.talks);
        ids.sort_by_key(|each| each == id);
        for id in ids {
            self.change(all, &id, |talk, ask| {
                if talk.stage != Stage::On {
                    talk.stage = Stage::On;
                    talk.held_up = None;
                    talk.give(&self.0.pictures, ask);
                }
                Vec::new()
            });
        }
        Ok(())
    }

    /// Takes in what the Hako Bots with this number says.
    fn hear(&self, number: u64, said: Said) {
        let mut all = self.lock();
        let is_it = |(is, _): &(u64, Asks)| *is == number;
        if !all.hako_bots.as_ref().is_some_and(is_it) {
            return;
        }
        match said {
            Said::Over(over) => {
                all.hako_bots = None;
                let deleting = all.deleting.values_mut();
                deleting.for_each(deleting::Going::is_over);
                if all.is_ending {
                    self.ended(&mut all);
                    all.is_ending = false;
                } else {
                    self.broke_off(&mut all, &over);
                }
                self.0.stopped.notify_all();
            }
            Said::Message(Message { conversation, what })
                if let Some(going) = all.deleting.get_mut(bot_of(&conversation)) =>
            {
                going.hear(&conversation, what);
                self.0.stopped.notify_all();
            }
            Said::Message(Message {
                conversation: id,
                what: What::Happened(happened),
            }) => {
                if let Event::Workers(workers) = &happened.event {
                    self.have(&mut all, &id, workers);
                }
                if self.happened(&mut all, &id, happened) {
                    drop(all);
                    self.start(&id);
                }
            }
            Said::Message(Message {
                conversation: id,
                what: What::CaughtUp {
                    kept, unanswered, ..
                },
            }) => self.caught_up(&mut all, &id, kept, unanswered),
            Said::Message(Message {
                conversation: id,
                what: What::Asks { question, what },
            }) => {
                drop(all);
                let (done, did) = self.do_for(&id, what);
                let meta = did.map(|did| json!(did));
                let all = self.lock();
                if let Some((_, ask)) = all.hako_bots.as_ref().filter(|bots| is_it(bots)) {
                    let answer = Ask::Answer {
                        question,
                        done,
                        meta,
                    };
                    ask.ask(request(&id, answer));
                }
            }
            // What there is of it is what Claude Code keeps.
            Said::Message(Message {
                conversation: id,
                what: What::NotRunning,
            }) => self.caught_up(&mut all, &id, Vec::new(), Vec::new()),
            // The one who paused it reads that itself. What it does not know is in the record
            // (`hako_bots.rs`), and is a mistake of Hako's own, as one that is older is asked
            // for nothing new.
            Said::Message(Message {
                what: What::Paused { .. } | What::Unknown,
                ..
            }) => {}
        }
    }

    /// Hako Bots ended, and nobody asked it to.
    fn broke_off(&self, all: &mut All, over: &Over) {
        // It did nothing yet, as the one of the Hako before still runs.
        let is_late = *over == Over::Itself(Why::NotAlone);
        // A Bot before its workers, as it broke off when one of them did.
        for id in in_order(all) {
            let of_bot = workers::of(&id, &all.talks);
            let any_worker = of_bot.iter().any(|(_, hand, _)| hand.is.working);
            self.change(all, &id, |talk, _| {
                talk.unheard.clear();
                let was_at_work = talk.is_at_work();
                talk.forget();
                let of_worker = talk.worker.as_mut().is_some_and(Hand::over);
                let is_new = any_worker && talk.failure.is_none();
                if is_late {
                    return match talk.stage {
                        Stage::On => {
                            let trouble = || Trouble::not_started(over.to_string());
                            talk.off(Some(talk.failure.clone().unwrap_or_else(trouble)))
                        }
                        _ => Vec::new(),
                    };
                }
                if talk.stage == Stage::On || talk.stage == Stage::Off && is_new {
                    // Else the next one starts once there is something to do.
                    let broke_off = was_at_work || any_worker || of_worker;
                    talk.off(broke_off.then(|| Trouble::broke_off(over.to_string())))
                } else {
                    Vec::new()
                }
            });
            // There will be no answer to that any more.
            self.caught_up(all, &id, Vec::new(), Vec::new());
        }
    }

    /// Ends all that runs, and comes back once nothing does. That takes some seconds when
    /// something is at work. It is not told as something that went wrong, and what was not
    /// read goes back to the user.
    pub fn end_all(&self) {
        let mut all = self.lock();
        // Nobody gets to use what is on its way.
        all.ends += 1;
        all.signing_in = None;
        let Some((_, asks)) = &mut all.hako_bots else {
            self.ended(&mut all);
            return;
        };
        // It ends once nobody can ask it for anything, and is heard until then.
        *asks = Asks::Nobody;
        all.is_ending = true;
        let runs = |all: &mut All| all.is_ending;
        let waited = self.0.stopped.wait_timeout_while(all, PATIENCE, runs);
        let waited = waited.unwrap_or_else(PoisonError::into_inner);
        if waited.1.timed_out() {
            log::error!("Hako Bots did not end in time");
        }
    }

    /// The user had all of them end, and nothing runs any more.
    fn ended(&self, all: &mut All) {
        for id in in_order(all) {
            self.change(all, &id, |talk, _| {
                talk.unheard.clear();
                talk.forget();
                if let Some(hand) = &mut talk.worker {
                    hand.over();
                }
                talk.end_for_now()
            });
            self.caught_up(all, &id, Vec::new(), Vec::new());
        }
        // Nor do the ones that were not read yet go on with anything.
        let bots = self.0.bots.all();
        let bots = bots.inspect_err(|error| log::error!("failed to read the Bots: {error}"));
        for bot in bots.ok().flatten().unwrap_or_default() {
            if !all.list.contains_key(&bot.id) {
                self.0.drafts.take_back(&bot.id);
                if !bot.unfinished.is_empty() {
                    self.write(&bot.id, |bot| bot.unfinished.clear());
                }
            }
        }
    }

    /// Whether it is a Bot that is to run again.
    fn happened(&self, all: &mut All, id: &str, happened: Numbered) -> bool {
        let through = happened.number;
        let is_open = all.view.shows(id);
        if let Some(talk) = all.talks.get_mut(id) {
            talk.last = through;
        }
        // They come in a great many.
        let is_closed = |talk: &Talk| talk.conversation.is_none();
        if all.talks.get(id).is_some_and(is_closed)
            && matches!(&happened.event, Event::Output { line }
                if matches!(Says::read(line), Some(Says::Writes(_))))
        {
            return false;
        }
        let is_not_started = matches!(happened.event, Event::NotStarted(_));
        let mut has_models = false;
        self.change(all, id, |talk, ask| {
            let is_kept = Talk::is_kept_after(&happened.event);
            let had_models = !talk.runs.models.is_empty();
            let changes = self.take(id, talk, happened.event, ask);
            has_models = !had_models && !talk.runs.models.is_empty();
            let is_loading = is_open && talk.conversation.is_none();
            if is_kept && !is_loading {
                talk.forget();
            }
            let is_here = match &talk.worker {
                Some(_) if is_kept && !is_loading => true,
                Some(_) => false,
                // Not after each line, as an answer comes in a great many.
                None => !talk.busy,
            };
            if is_here {
                ask(Ask::Forget { through });
            }
            changes
        });
        if has_models && bot_of(id) == id {
            self.offer_models(all, id);
        }
        if is_not_started && bot_of(id) == id {
            self.start_with_bot(all, id);
        }
        let talk = all.talks.get_mut(id);
        talk.is_some_and(|talk| mem::take(&mut talk.is_needed))
    }

    /// Takes in what happened to a Bot or a worker.
    fn take(&self, id: &str, talk: &mut Talk, event: Event, ask: &dyn Fn(Ask)) -> Vec<Change> {
        match event {
            Event::Started => {
                if let Some(hand) = &mut talk.worker {
                    hand.running = true;
                    talk.stage = Stage::On;
                    talk.failure = None;
                    // The one before can have ended without having read it.
                    talk.give(&self.0.pictures, ask);
                }
                Vec::new()
            }
            Event::NotStarted(why) => {
                log::error!("a Claude Code did not start");
                let trouble = match why {
                    NotStarted::Settings(unread) => Trouble::settings(unread, &self.0.means.home),
                    NotStarted::NoFolder(_) => Trouble::no_folder(),
                    NotStarted::Other(_) if self.is_log_gone(talk) => Trouble::no_log(),
                    NotStarted::Other(why) => Trouble::not_started(why),
                };
                talk.did_not_start(trouble)
            }
            Event::Ended(ended) => {
                log::info!("a Claude Code ended: {}", ended.status);
                // Else nobody waits for it, and the next one starts once there is
                // something to do.
                let broke_off = ended.cut_off && !ended.asked && !talk.is_over();
                let why = format!("{}\n{}", ended.status, ended.error);
                let trouble = broke_off.then(|| Trouble::broke_off(why));
                let changes = match talk.worker {
                    Some(_) => talk.ended(trouble),
                    None => talk.off(trouble),
                };
                // The user said it as this one ended.
                if talk.is_at_work() {
                    talk.is_needed = talk.worker.is_none();
                    talk.give(&self.0.pictures, ask);
                }
                changes
            }
            Event::Output { line } => {
                let mut changes = Vec::new();
                if let Some(holdup) = Holdup::read(&line) {
                    talk.held_up = Some(holdup);
                } else if talk.held_up.is_some() && Holdup::is_over(&line) {
                    talk.held_up = None;
                }
                if let Some(commands) = claude::commands(&line) {
                    talk.commands = Arc::new(Commands::new(commands));
                }
                let says = Says::read(&line);
                if let Some(held) = says.as_ref().and_then(|says| talk.hooks.take(says)) {
                    changes = talk.hold(held);
                }
                match says {
                    Some(Says::Is(doing)) => {
                        let idle = doing == Doing::Idle;
                        talk.is_left &= idle;
                        if mem::replace(&mut talk.busy, !idle) && idle {
                            talk.waiting.rests();
                        }
                        if talk.worker.is_none()
                            && let Some(session) = session(&line)
                        {
                            self.is_in(id, talk, session, idle);
                        }
                    }
                    Some(Says::Background(runs)) => talk.background = runs,
                    // It goes on, also for something else than what it broke off at.
                    Some(Says::Writes(_)) => talk.failure = None,
                    Some(Says::Wrote(..)) => talk.failure = None,
                    Some(Says::Wakes(at)) => talk.wakes_at = at,
                    Some(Says::Began(said)) => {
                        talk.stopped = false;
                        talk.is_signed_in = false;
                        changes.extend(match talk.waiting.began(&said) {
                            Some(text) => talk.says(&text.id, &text.parts),
                            None => talk.began(&said, said_at(&line)),
                        });
                    }
                    Some(Says::Dropped(said)) => changes.extend(talk.never_began(Some(&said))),
                    Some(Says::Answered(Answered::Halted)) => {
                        changes.extend(self.halted(id, talk, &line));
                    }
                    Some(Says::Asks(id, _)) => {
                        match Question::read(id, &line, &|id| self.look_of(id)) {
                            Ok(question) => talk.asks.push(question),
                            Err(unasked) => {
                                let Unasked { line, what } = *unasked;
                                ask(Ask::Send { line });
                                if let Some((id, what)) = what {
                                    changes = talk.became(&id, what);
                                }
                            }
                        }
                    }
                    Some(Says::TakesBack(id)) => {
                        if let Some(at) = talk.asks.iter().position(|asks| asks.id == id) {
                            let question = talk.asks.remove(at);
                            let became = question.became(Became::TakenBack);
                            changes = talk.is_over_with(&question, became);
                        }
                    }
                    // The server says that the user is done with a page, so that they do not
                    // have to.
                    None if let Some(at) = talk.done_with(&line) => {
                        let question = talk.asks.remove(at);
                        let line = question.answer(&Answer::Yes);
                        ask(Ask::Send { line });
                        let became = question.answered(&Answer::Yes);
                        changes = talk.is_over_with(&question, became);
                    }
                    None => match claude::answered(&line) {
                        Some(asked) if asked == INITIALIZED => {
                            talk.runs.models = claude::models(&line);
                        }
                        Some(asked) => {
                            let back = talk.waiting.answered(&asked, &line);
                            changes.extend(talk.get_back(back));
                        }
                        None => {}
                    },
                    _ => {}
                }
                let back = talk.waiting.ended_one(&line);
                changes.extend(talk.get_back(back));
                if let Some(conversation) = &mut talk.conversation {
                    let schedules = conversation.schedules();
                    changes.extend(conversation.take(&line));
                    talk.left_schedules |= schedules && !conversation.schedules();
                }
                if changes.iter().any(Change::is_shorter) {
                    talk.seen.clear();
                }
                changes
            }
            // The rest is of all of them ([`Talks::have`]).
            Event::Workers(workers) => {
                let unheard = workers.iter().filter(|is| is.unread || is.cut_off);
                let unheard: Vec<_> = unheard.map(|worker| worker.number).collect();
                let any_new = unheard.iter().any(|worker| !talk.unheard.contains(worker));
                talk.is_needed = any_new && talk.stage == Stage::Off && talk.failure.is_none();
                talk.unheard = unheard;
                Vec::new()
            }
            Event::Runs { model, effort } => {
                talk.runs.now = Some(Now { model, effort });
                Vec::new()
            }
            Event::Said { id, text } => talk.told(id, text),
        }
    }

    /// A hook of the user stopped it in the middle of an answer. Claude Code has kept why by
    /// now, and does not say it. A conversation that is not here is read with that in it.
    fn halted(&self, id: &str, talk: &mut Talk, line: &str) -> Vec<Change> {
        let Some(conversation) = &mut talk.conversation else {
            return Vec::new();
        };
        let folder = talk.worker.is_none().then(|| self.0.bots.folder(id));
        let kept = session(line).map_or(Ok(None), |session| {
            let kept = self.kept(&[session], folder.as_deref())?;
            Ok::<_, io::Error>(kept.last_halt(conversation))
        });
        let kept = kept.unwrap_or_else(|error| {
            log::error!("failed to read why a hook stopped a Bot: {error}");
            None
        });
        match (kept, new_uuid()) {
            (Some(halt), _) => conversation.have(halt),
            (None, Ok(id)) => conversation.halt(id, said_at(line), &[]),
            (None, Err(_)) => Vec::new(),
        }
    }

    /// The name of the Bot with this ID, and what it is to do.
    fn look_of(&self, id: &str) -> Option<(String, String)> {
        Some((self.bot(id).ok()?.name, self.0.bots.task(id).ok()?))
    }

    /// Whether a worker has a conversation, and Claude Code did not keep it.
    fn is_log_gone(&self, talk: &Talk) -> bool {
        let hand = talk.worker.as_ref().filter(|hand| hand.is.begun);
        let session = hand.and_then(|hand| hand.is.sessions.last());
        session.is_some_and(|session| matches!(self.log(session), Ok(None)))
    }

    /// Notes the conversation down that Claude Code has now, which is another one
    /// after `/clear`. It says one also before anything is said in it, and then
    /// there is nothing to go on with.
    fn is_in(&self, id: &str, talk: &mut Talk, session: String, idle: bool) {
        let is_empty = || matches!(self.log(&session), Ok(None));
        if talk.sessions.last() == Some(&session) || idle && is_empty() {
            return;
        }
        talk.sessions.push(session);
        talk.seen.clear();
        let sessions = talk.sessions.clone();
        self.write(id, |bot| bot.sessions = sessions);
    }
}

/// What the user gets back and the page did not take yet, by the IDs of the Bots.
fn returned(all: &All) -> HashMap<String, Vec<Returned>> {
    let talks = all.talks.iter();
    let talks = talks.filter(|(_, talk)| !talk.returned.is_empty());
    talks
        .map(|(id, talk)| (id.clone(), talk.returned.clone()))
        .collect()
}

impl Whys {
    /// Another one each time, also among the workers of a Bot.
    fn id(&self, of: &str) -> String {
        format!("{of}/held/{}", self.number)
    }
}

/// What the list and the notices say of what a hook held back.
const NOT_SENT: &str = "送信できませんでした。";
const NOT_SENT_TO_WORKER: &str = "ワーカーに送信できませんでした。";

impl Listed {
    /// What the list says of what a hook held back. The Bot itself is the `talk`. Once the
    /// user saw it, it is not said of one that is at work, which looks as if that failed,
    /// nor of a worker, which has it in its own conversation.
    fn held(&self, talk: &Talk) -> Option<&'static str> {
        let own = talk.held.as_ref().map(|held| held.id(&self.row.id));
        let mut unseen = self.news.held();
        match own {
            Some(own) if !talk.is_at_work() || unseen.any(|id| id == own) => Some(NOT_SENT),
            _ => self.news.held().next().map(|_| NOT_SENT_TO_WORKER),
        }
    }

    /// What the notices say of what came. The Bot itself is the `talk`.
    fn notices(&self, came: &Came, talk: &Talk) -> Vec<notices::Told> {
        let bot = &self.row.id;
        let question = |id: &String| notices::of_question(bot, id);
        let words = came.seen.then(|| notices::of_words(bot));
        let over: Vec<_> = words
            .into_iter()
            .chain(came.over.iter().map(question))
            .collect();
        let mut told = Vec::new();
        if !over.is_empty() {
            told.push(notices::Told::Over(over));
        }
        let mut say = |id, body: String| {
            if !body.is_empty() {
                let title = self.row.name.clone();
                told.push(notices::Told::New(Notice { id, title, body }));
            }
        };
        // When it broke off, what it said was not the end of it.
        let last = match (&talk.failure, &talk.conversation) {
            (Some(trouble), _) if came.broke_off => trouble.short.to_string(),
            (_, Some(conversation)) if came.said > 0 => conversation.last_line(came.said),
            _ => String::new(),
        };
        say(notices::of_words(bot), last);
        let own = talk.asks.iter();
        let own = own.map(|asks| (asks.id.clone(), words::notice(&asks.about)));
        let of_workers = self.asking.iter().map(|asking| {
            let id = format!("{}/{}", asking.worker, asking.question.id);
            let notice = words::notice_of_worker(&asking.title, &asking.question.about);
            (id, notice)
        });
        for (id, notice) in own.chain(of_workers) {
            if came.asks.contains(&id) {
                say(question(&id), notice);
            }
        }
        for id in &came.held {
            let own = talk.held.as_ref().map(|held| held.id(bot));
            let is_own = own.as_ref() == Some(id);
            let body = if is_own { NOT_SENT } else { NOT_SENT_TO_WORKER };
            say(question(id), body.into());
        }
        told
    }
}

impl Talk {
    /// That was not at work yet.
    fn new(id: &str, chosen: Choice) -> Talk {
        Talk {
            id: id.into(),
            asked: Vec::new(),
            kept_from: Vec::new(),
            went_back: Vec::new(),
            worker: None,
            sessions: Vec::new(),
            conversation: None,
            loading: None,
            last: 0,
            stage: Stage::Off,
            failure: None,
            cut_off: false,
            is_left: false,
            of_workers: None,
            busy: false,
            held_up: None,
            background: false,
            wakes_at: None,
            left_schedules: false,
            asks: Vec::new(),
            is_taken: false,
            unanswered: Vec::new(),
            unheard: Vec::new(),
            heard: Vec::new(),
            is_needed: false,
            is_signed_in: false,
            goes_by: None,
            seen: HashMap::new(),
            makes_way: false,
            stopped: false,
            waiting: Waiting::default(),
            returned: Vec::new(),
            returns: 0,
            hooks: Hooks::default(),
            held: None,
            runs: Runs {
                chosen,
                ..Runs::default()
            },
            commands: Arc::default(),
        }
    }

    fn state(&self) -> State {
        match (&self.failure, self.stage) {
            _ if self.is_over() => State::Stopped,
            (Some(failure), _) => State::Failed(failure.clone()),
            (None, _) if let Some(question) = self.asks.first() => {
                State::Asks(Box::new(question.clone()))
            }
            (None, _) if let Some(holdup) = &self.held_up => State::HeldUp(holdup.clone()),
            (None, Stage::Preparing) => State::Preparing,
            (None, _) if self.is_at_work() => State::Working,
            // They cannot go on before the user signs in.
            (None, _) if self.is_signed_out(self.conversation.as_ref()) => State::Idle,
            (None, _) if let Some(trouble) = &self.of_workers => State::Failed(trouble.clone()),
            (None, _) => State::Idle,
        }
    }

    /// Whether it is in the middle of something that is to go on, if all ended now. Not
    /// when the user stopped it, nor when only a command that it left running still runs:
    /// there is nothing to go on with then.
    fn is_in_the_middle(&self) -> bool {
        let is_cut_off = self.cut_off && self.failure.is_some();
        let is_at_it = self.busy || self.waiting.is_any_begun() || self.is_told();
        !self.is_over() && (is_cut_off || is_at_it && !self.stopped || self.waiting.is_any_left())
    }

    /// What the file of the Bot has of that ([`Bot::unfinished`]).
    fn unfinished(&self) -> Option<bool> {
        let knows = self.cut_off && self.failure.is_some();
        self.is_in_the_middle().then_some(knows)
    }

    /// Whether it answers, or is about to. It is idle for a moment before it gets
    /// to what was said.
    fn is_at_work(&self) -> bool {
        !self.is_over() && self.failure.is_none() && (self.has_next() || self.is_told())
    }

    /// Whether something runs in its Claude Code, or in one that it was started for.
    fn runs_something(&self) -> bool {
        let of_worker = self.worker.as_ref();
        of_worker.is_some_and(|hand| hand.is.working)
            || self.stage == Stage::On && (self.busy || self.background)
    }

    /// Whether it is at something, or gets to what the user said.
    fn has_next(&self) -> bool {
        self.busy || self.waiting.is_any_next()
    }

    /// Whether a Claude Code runs for it.
    fn is_running(&self) -> bool {
        let of_worker = self.worker.as_ref();
        of_worker.map_or(self.stage == Stage::On, |hand| hand.running)
    }

    /// The user goes on with it, whatever went wrong. A Bot is started for that.
    fn try_again(&mut self) {
        if self.stage != Stage::Off {
            self.failure = None;
        }
    }

    /// The user says something in the conversation.
    fn says(&mut self, id: &str, parts: &[Part]) -> Vec<Change> {
        let conversation = self.conversation.as_mut();
        conversation.map_or(Vec::new(), |conversation| conversation.say(id, parts))
    }

    /// Whether it waits for the user to sign in to Claude, when this is its conversation.
    fn is_signed_out(&self, conversation: Option<&Conversation>) -> bool {
        let trouble = conversation.and_then(Conversation::trouble);
        !self.is_at_work() && trouble.is_some_and(Trouble::is_signed_out)
    }

    /// Has the Claude Code of one that does nothing stop, for the next one to get what
    /// waits: the user signed in, or changed what it reads when it starts. On macOS, one
    /// that runs goes on for half a minute with what it read of the Keychain last. A
    /// command that it left running would stop with it.
    fn make_way(&mut self, ask: &dyn Fn(Ask)) {
        if self.is_running() && !self.background {
            ask(Ask::StopOne);
            self.makes_way = true;
        }
    }

    /// Gives Claude Code what it does not have yet, when there is one.
    fn give(&mut self, pictures: &Pictures, ask: &dyn Fn(Ask)) {
        if self.stage == Stage::On && !self.makes_way {
            let content = |parts: &[Part]| said::content(parts, |id| pictures.in_base64(id));
            for line in self.waiting.give(content) {
                ask(Ask::Send { line });
            }
        }
    }

    fn get_back(&mut self, back: Back) -> Vec<Change> {
        if let Some(parts) = back.parts {
            self.returns += 1;
            let number = self.returns;
            self.returned.push(Returned { number, parts });
        }
        let conversation = self.conversation.as_mut();
        conversation.map_or(Vec::new(), |conversation| conversation.unsay(&back.shown))
    }

    /// Why hooks held back what is in the box to write in again.
    fn whys(&self) -> Option<Vec<String>> {
        self.held.as_ref().map(|held| held.whys.clone())
    }

    /// A hook of the user held something back. They get back what they said, and the
    /// conversation says so of the rest.
    fn hold(&mut self, held: hooks::Held) -> Vec<Change> {
        let hooks::Held {
            id,
            at,
            kept,
            whys,
            texts,
        } = held;
        if kept {
            // Claude Code keeps it, and what was said.
            let conversation = self.conversation.as_mut();
            return conversation.map_or(Vec::new(), |here| here.halt(id, at, &whys));
        }
        let back = self.waiting.held(&texts);
        let is_own = back.parts.is_some();
        let mut changes = self.get_back(back);
        if is_own {
            let mut all = self.whys().unwrap_or_default();
            for why in &whys {
                if !all.contains(why) {
                    all.push(why.clone());
                }
            }
            self.held = Some(Whys {
                number: self.returns,
                whys: all,
            });
        }
        let is_it = |heard: &&Heard| texts.contains(&heard.id);
        let heard = self.heard.iter().filter(is_it);
        // What a Bot heard of its workers has lines of its own.
        let told: Vec<_> = heard
            .map(|heard| (heard.id.clone(), heard.text.clone()))
            .collect();
        if is_own {
            let is_own = |id: &String| !told.iter().any(|(told, _)| told == id);
            self.went_back.extend(texts.into_iter().filter(is_own));
        }
        if is_own && told.is_empty() {
            return changes;
        }
        let mut held = Held { id, at, whys, told };
        if self.worker.is_none() {
            held.told.clear();
        }
        self.kept_from.push(held.clone());
        if let Some(conversation) = &mut self.conversation {
            changes.extend(conversation.hold(&held));
        }
        changes
    }

    /// Nothing of it runs any more, and it is started again first.
    fn off(&mut self, failure: Option<Trouble>) -> Vec<Change> {
        self.stage = Stage::Off;
        self.waiting.over();
        self.ended(failure)
    }

    /// The user had it end. They get back what was not read, for when they go on.
    fn end_for_now(&mut self) -> Vec<Change> {
        if mem::take(&mut self.cut_off) {
            self.failure = None;
        }
        self.is_left = false;
        let back = self.waiting.take_all();
        let mut changes = self.get_back(back);
        if self.stage != Stage::Off {
            changes.extend(self.off(None));
        }
        changes
    }

    /// Its Claude Code ended.
    fn ended(&mut self, failure: Option<Trouble>) -> Vec<Change> {
        if let Some(hand) = &mut self.worker {
            hand.running = false;
        }
        let is_in_the_middle = self.is_in_the_middle();
        // What broke off before is still to go on.
        let before = self.failure.take().filter(|_| self.cut_off);
        self.failure = failure.or(before);
        self.cut_off = is_in_the_middle;
        self.busy = false;
        self.held_up = None;
        self.background = false;
        self.wakes_at = None;
        self.left_schedules = false;
        self.goes_by = None;
        let held = self.hooks.end();
        let held = held.map_or(Vec::new(), |held| self.hold(held));
        self.unanswered = self.unanswered();
        let taken_back = self.take_back(|_| true);
        let back = self.waiting.ended();
        if mem::take(&mut self.makes_way) {
            self.waiting.go_on();
        }
        let mut unread = self.never_began(None);
        if self.is_over() {
            unread.extend(self.end());
        }
        let conversation = self.conversation.as_mut();
        let ended = conversation.map(|conversation| conversation.end_all(&self.unanswered));
        let ended = ended.unwrap_or_default();
        [held, taken_back, self.get_back(back), unread, ended].concat()
    }

    /// There is no Claude Code. What the user said to a worker is given to the next one
    /// when trying again can help, and goes back to the box otherwise.
    fn did_not_start(&mut self, trouble: Trouble) -> Vec<Change> {
        if self.worker.is_none() {
            return self.off(Some(trouble));
        }
        // What was taken back or dropped before counts.
        let back = self.waiting.ended();
        let mut changes = self.get_back(back);
        let begun = self.worker.as_ref().is_some_and(|hand| hand.is.begun);
        let is_again = trouble.goes_on.is_some() && begun && self.waiting.is_any();
        if !is_again {
            let back = self.waiting.take_all();
            changes.extend(self.get_back(back));
        }
        // There is nothing to try again, unless the user does something about the files.
        let goes_on = trouble
            .goes_on
            .filter(|_| is_again || !trouble.files.is_empty());
        let trouble = Trouble { goes_on, ..trouble };
        changes.extend(self.ended(Some(trouble)));
        changes
    }

    /// Which of the questions has the page that this line says the user is done with. One
    /// that they did not open from here is still for them to say.
    fn done_with(&self, line: &str) -> Option<usize> {
        let is_open = |asks: &Question| asks.page().is_some_and(|(_, opened)| opened);
        if !self.asks.iter().any(is_open) {
            return None;
        }
        let done = form::done(line)?;
        let is_it = |asks: &Question| is_open(asks) && asks.is_done(&done);
        self.asks.iter().position(is_it)
    }

    /// Notes down what became of a question, when it was of an MCP server.
    fn is_over_with(&mut self, question: &Question, what: Option<OfServer>) -> Vec<Change> {
        what.map_or(Vec::new(), |what| self.became(&question.id, what))
    }

    fn became(&mut self, question: &str, what: OfServer) -> Vec<Change> {
        let asked = Asked {
            of: self.id.clone(),
            id: format!("asked/{question}"),
            at: asked::now(),
            what,
        };
        let conversation = self.conversation.as_mut();
        let changes = conversation.map(|conversation| conversation.asked(&asked));
        self.asked.push(asked);
        changes.unwrap_or_default()
    }

    /// Nobody waits for an answer any more.
    fn take_back(&mut self, which: impl Fn(&Question) -> bool) -> Vec<Change> {
        let mut changes = Vec::new();
        for question in self
            .asks
            .extract_if(.., |asks| which(asks))
            .collect::<Vec<_>>()
        {
            let became = question.became(Became::TakenBack);
            changes.extend(self.is_over_with(&question, became));
        }
        changes
    }

    /// What there is no answer to, as Claude Code can end at any time.
    fn unanswered(&self) -> Vec<String> {
        let now = self.asks.iter().filter_map(|asks| asks.item.clone());
        self.unanswered.iter().cloned().chain(now).collect()
    }
}

impl Runs {
    /// Says at once what it runs with, as far as that follows from the choice. The rest is
    /// as it was while `is_running`, as Claude Code says it a moment later, and is not
    /// known otherwise.
    fn choose(&mut self, choice: Choice, is_running: bool) -> &Choice {
        let before = std::mem::replace(&mut self.chosen, choice);
        let now = self.now.take();
        let mut models = self.models.iter();
        let model = models.find(|model| Some(&model.value) == self.chosen.model.as_ref());
        let is_made = |effort: &String| model.is_none_or(|model| model.efforts.contains(effort));
        self.chosen.effort.take_if(|effort| !is_made(effort));

        let is_same = self.chosen.model == before.model;
        let (now, effort) = now.map(|now| (now.model, now.effort)).unzip();
        let id = model.map(|model| model.id.clone());
        let effort = effort
            .flatten()
            .filter(|effort| is_running && is_made(effort));
        self.now = id
            .or(now.filter(|_| is_running || is_same))
            .map(|model| Now {
                model,
                effort: self.chosen.effort.clone().or(effort),
            });
        &self.chosen
    }
}

/// What there is to show of a Bot whose conversation is not read yet.
fn row(bot: &Bot) -> Row {
    Row {
        id: bot.id.clone(),
        name: bot.name.clone(),
        mark: bot.mark,
        says: String::new(),
        asks: false,
        unread: bot.unread,
        at_work: false,
        workers: workers::rows_before(&bot.id, &bot.workers),
        expanded: bot.expanded,
    }
}

/// What the Bots and their workers have in common. Claude Code asks the user only
/// about what it finds risky, and the answer comes as it is written.
fn arguments(instructions: String) -> Vec<String> {
    let mut arguments = [
        "--include-partial-messages",
        "--permission-mode",
        "auto",
        "--append-system-prompt",
    ]
    .map(String::from)
    .to_vec();
    arguments.push(instructions);
    arguments
}

/// The names of all, each Bot before its workers.
fn in_order(all: &All) -> Vec<String> {
    let mut ids: Vec<_> = all.talks.keys().cloned().collect();
    ids.sort();
    ids
}

fn request(id: &str, ask: Ask) -> Request {
    Request {
        conversation: id.into(),
        ask,
    }
}

/// A random UUID (version 4), which Claude Code takes for its conversations and
/// for what is said.
fn new_uuid() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let digits: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok([
        &digits[..8],
        &digits[8..12],
        &digits[12..16],
        &digits[16..20],
        &digits[20..],
    ]
    .join("-"))
}

#[cfg(test)]
mod real;

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::SystemTime;

    use hako_runner::messages::{Ended, Worker};

    use super::*;
    use crate::features::bots::conversation::{Outcome, What as Shown};
    use crate::testing::Folder;

    mod bots;
    mod hooks;
    mod unfinished;
    mod workers;

    const LIMIT: Duration = Duration::from_secs(30);

    /// Stands in for the window and for Hako Bots.
    struct Outside {
        talks: Talks,
        bots: Bots,
        bot: Bot,
        told: Receiver<Told>,
        notified: Receiver<notices::Told>,
        asked: Receiver<Request>,
        /// Where to say whether the user signed in, for each time they are to.
        sign_ins: Receiver<Sender<bool>>,
        /// Where each Hako Bots says something, the last one last.
        hears: Receiver<Hear>,
        logs: PathBuf,
        folder: Folder,
    }

    impl Talks {
        pub(super) fn returned(&self) -> HashMap<String, Vec<Returned>> {
            self.written().1
        }
    }

    struct GivenUp(Sender<bool>);

    impl Drop for GivenUp {
        fn drop(&mut self) {
            let _ = self.0.send(false);
        }
    }

    fn outside(sessions: &[&str], claude_code: Result<PathBuf, String>) -> Outside {
        outside_that(sessions, move |_| {
            claude_code.clone().map(Got::at).map_err(No::Failed)
        })
    }

    fn outside_that(
        sessions: &[&str],
        claude_code: impl Fn(&dyn Fn(u64, u64)) -> Result<Got, No> + Send + Sync + 'static,
    ) -> Outside {
        let folder = Folder::new();
        let bots = Bots::new(folder.path());
        let bot = bots.make("Hako", 0, "").unwrap();
        let sessions = sessions.iter().copied().map(String::from).collect();
        bots.change(&bot.id, |bot| bot.sessions = sessions).unwrap();
        fs::create_dir_all(folder.join("logs/-a")).unwrap();
        opened(folder, bot, claude_code)
    }

    /// Hako is opened with what there is in the folder.
    fn opened(
        folder: Folder,
        bot: Bot,
        claude_code: impl Fn(&dyn Fn(u64, u64)) -> Result<Got, No> + Send + Sync + 'static,
    ) -> Outside {
        let bots = Bots::new(folder.path());
        let logs = folder.join("logs");
        let (ask, asked) = channel();
        let (to_sign_in, sign_ins) = channel();
        let to_sign_in = Mutex::new(to_sign_in);
        let (add, hears): (Sender<Hear>, _) = channel();
        let add = Mutex::new(add);
        let means = Means {
            claude_code: Box::new(claude_code),
            path: Box::new(|| Ok("/opt/tools:/bin".into())),
            hako_bots: Box::new(move |hear| {
                add.lock().unwrap().send(hear).unwrap();
                let ask = ask.clone();
                Ok(Asks::Test(Box::new(move |request: Request| {
                    let _ = ask.send(request);
                })))
            }),
            trash: Box::new({
                let trash = folder.join("trash");
                move |folder| fs::rename(folder, &trash).map_err(|error| error.to_string())
            }),
            sign_in: Box::new(move |_| {
                let (done, wait) = channel();
                to_sign_in.lock().unwrap().send(done.clone()).unwrap();
                let going = Box::new(GivenUp(done));
                Ok((going, Box::new(move || wait.recv().unwrap())))
            }),
            home: folder.path().to_path_buf(),
            logs: logs.clone(),
            worktrees: folder.join("worktrees"),
        };
        let (tell, told) = channel();
        let tell = Mutex::new(tell);
        let (notify, notified) = channel();
        let notify = Mutex::new(notify);
        let talks = Talks::with(
            folder.path(),
            means,
            Box::new(move |_, what| {
                let _ = tell.lock().unwrap().send(what);
            }),
            Box::new(move |told| {
                let _ = notify.lock().unwrap().send(told);
            }),
        );
        Outside {
            talks,
            bots,
            bot,
            told,
            notified,
            asked,
            sign_ins,
            hears,
            logs,
            folder,
        }
    }

    /// One that is at work.
    fn worker(number: u64, title: &str) -> Worker {
        Worker {
            number,
            title: title.into(),
            prompt: String::new(),
            folder: PathBuf::new(),
            works_in: PathBuf::new(),
            sessions: Vec::new(),
            worked: 0,
            begun: true,
            working: true,
            cut_off: false,
            unread: false,
            stopped: false,
            chosen: Choice::default(),
            ran_with: Choice::default(),
        }
    }

    #[test]
    fn gives_claude_code_an_image_that_the_user_attached() {
        let (go, wait) = channel::<()>();
        let wait = Mutex::new(wait);
        let hako = outside_that(&[], move |_| {
            let _ = wait.lock().unwrap().recv();
            Ok(Got::at("/claude"))
        });
        hako.open();
        let png = crate::features::bots::picture::testing::png(30, 20);
        let found = |path: Option<&str>, image: &[u8]| Found {
            path: path.map(String::from),
            image: Some(image.to_owned()),
        };
        let attach = |found| hako.talks.attach(found).unwrap();
        assert_eq!(attach(Found::default()), None);
        let file = Part::File(said::File {
            path: "/a.png".into(),
        });
        assert_eq!(attach(found(Some("/a.png"), b"plain")), Some(file));
        let Some(Part::Image(image)) = attach(found(Some("/a.png"), &png)) else {
            panic!();
        };
        assert_eq!((image.width, image.height), (30, 20));
        assert_eq!(hako.talks.picture(&image.id), Some(("image/png", png)));

        let parts = ["これ ".into(), Part::Image(image)];
        assert!(hako.talks.say(&hako.bot.id, &parts, false).unwrap());
        // It goes back to the user, who says it again.
        hako.talks.stop(&hako.bot.id).unwrap();
        assert_eq!(hako.talks.returned()[&hako.bot.id][0].parts, parts);
        assert!(hako.talks.say(&hako.bot.id, &parts, false).unwrap());
        drop(go);
        hako.start();
        let Ask::Send { line } = hako.asked() else {
            panic!();
        };
        let line: serde_json::Value = serde_json::from_str(&line).unwrap();
        let content = &line["message"]["content"];
        assert_eq!(content[0]["text"], "これ [画像: \"/a.png\"]");
        assert_eq!(content[1]["source"]["media_type"], "image/png");
        let all = hako.talks.lock();
        let items = all.talks[&hako.bot.id].conversation.as_ref().unwrap();
        let said = &items.items(None, 1)[0].what;
        assert!(matches!(said, Shown::Said { parts: said } if *said == parts));
    }

    #[test]
    fn keeps_a_file_that_is_nowhere_with_the_bot() {
        let hako = ready(&[]);
        for (name, kept) in [
            ("見積.pdf", "見積.pdf"),
            ("../a b", "a b"),
            ("..", "attached"),
        ] {
            // A worker has no folder of its own.
            let worker = format!("{}/1", hako.bot.id);
            let part = hako.talks.keep_file(&worker, name, b"a").unwrap();
            let Part::File(said::File { path }) = part else {
                panic!();
            };
            assert_eq!(fs::read(&path).unwrap(), b"a");
            let path = Path::new(&path);
            let folder = hako.talks.0.bots.folder(&hako.bot.id);
            assert!(path.starts_with(folder.join(ATTACHED)));
            assert_eq!(path.file_name().unwrap(), kept);
        }
        for gone in ["gone", ".."] {
            assert!(hako.talks.keep_file(gone, "a", b"a").is_err());
        }
    }

    #[test]
    fn keeps_the_conversations_that_nobody_went_on_with() {
        let bot = ready(&["old", "new", "none"]);
        let other = bot.bots.make("ghasec", 1, "").unwrap();
        let sessions = vec!["other".into()];
        let change = |bot: &mut Bot| bot.sessions = sessions;
        bot.bots.change(&other.id, change).unwrap();
        let file = |session: &str| bot.logs.join(format!("-a/{session}.jsonl"));
        let before = SystemTime::now() - Duration::from_secs(29 * 86400);
        for session in ["old", "new", "other", "of the user"] {
            let file = fs::File::create(file(session)).unwrap();
            file.set_modified(before).unwrap();
        }
        bot.talks.keep_all().unwrap();

        let time = |session| file(session).metadata().unwrap().modified().unwrap();
        let later = SystemTime::now() + Duration::from_secs(360 * 86400);
        assert!(
            ["old", "new", "other"]
                .map(time)
                .iter()
                .all(|time| *time > later)
        );
        assert_eq!(time("of the user"), before);
    }

    #[test]
    fn makes_a_bot_and_gives_it_another_name() {
        let hako = ready(&[]);
        assert_eq!(hako.talks.make(" \n", 1, "a").unwrap(), None);
        let made = hako.talks.make("ghasec ", 1, "調べる").unwrap().unwrap();
        assert_eq!((made.name.as_str(), made.mark), ("ghasec", 1));
        // Two that are made within a millisecond can be in either order.
        let row = || {
            let mut rows = hako.talks.rows().unwrap();
            rows.retain(|row| row.id == made.id);
            rows.remove(0)
        };
        assert_eq!(row(), made);

        hako.rename(&made.id, "調べもの");
        assert_eq!(hako.row().name, "調べもの");
        hako.talks.open(&made.id).unwrap();
        for (name, is) in [("a\nb", "a b"), (" ", "a b")] {
            hako.rename(&made.id, name);
            while hako.row().name != is {}
            assert_eq!(row().name, is);
        }
    }

    #[test]
    fn changes_only_what_the_user_changed_about_a_bot() {
        let hako = ready(&[]);
        let id = &hako.bot.id;
        let setup = |task: &str| Setup {
            task: task.into(),
            notes: vec![],
        };
        assert_eq!(hako.talks.setup(id).unwrap(), setup(""));
        let set_up = |changes| {
            let row = hako.talks.set_up(id, changes).unwrap();
            assert_eq!(hako.row(), row);
            (row.name, row.mark)
        };
        let task = |task: &str| Changes {
            task: Some(task.into()),
            ..Changes::default()
        };
        assert_eq!(set_up(task("a\n")), ("Hako".into(), 0));
        assert_eq!(hako.talks.setup(id).unwrap(), setup("a\n"));

        hako.open();
        let changes = Changes {
            name: Some(" 箱 ".into()),
            mark: Some(3),
            task: None,
        };
        assert_eq!(set_up(changes), ("箱".into(), 3));
        assert_eq!(hako.talks.setup(id).unwrap(), setup("a\n"));
        // Nothing to see in the name.
        let changes = Changes {
            name: Some("\u{200b}".into()),
            mark: None,
            task: Some(String::new()),
        };
        assert_eq!(set_up(changes), ("箱".into(), 3));
        let bot = &hako.bots.all().unwrap().unwrap()[0];
        assert_eq!((bot.name.as_str(), bot.mark), ("箱", 3));
        assert_eq!(hako.talks.setup(id).unwrap(), setup(""));

        for id in ["none", "../bots"] {
            let is = |error: io::Error| error.kind() == io::ErrorKind::NotFound;
            assert!(hako.talks.setup(id).is_err_and(is));
            assert!(hako.talks.set_up(id, task("a")).is_err_and(is));
        }
    }

    #[test]
    fn deletes_a_bot_once_it_and_its_workers_stopped() {
        const ID: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
        const OWN: &str = "7b2f0c52-3c0f-4c51-9d0a-0f1d2c3b4a51";
        let hako = ready(&[OWN]);
        hako.log(OWN, "");
        hako.log(ID, "");
        hako.open();
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        hako.start();
        let first = Worker {
            sessions: vec![ID.into()],
            ..worker(1, "一つ目")
        };
        hako.happens(&hear, Event::Workers(vec![first.clone()]));
        while hako.row().workers.is_empty() {}

        let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
        let deleting = thread::spawn(move || talks.delete(&id));
        while hako.told() != Told::Gone {}
        assert_eq!(hako.asked(), Ask::Stop);
        assert!(hako.talks.rows().unwrap().is_empty());
        assert!(hako.talks.is_any_busy() && !hako.say("a"));
        for id in [hako.bot.id.clone(), worker_of(&hako)] {
            assert!(hako.talks.open(&id).is_err());
        }
        let changes = Changes {
            task: Some("a".into()),
            ..Changes::default()
        };
        assert!(hako.talks.set_up(&hako.bot.id, changes).is_err());
        assert_eq!(hako.bots.task(&hako.bot.id).unwrap(), "");
        // It started one just before.
        hako.happens(&hear, Event::Workers(vec![first, worker(2, "二つ目")]));
        hako.happens(&hear, ENDED);
        let mut stopped = [(); 2].map(|()| {
            let request = hako.asked.recv_timeout(LIMIT).unwrap();
            assert_eq!(request.ask, Ask::Stop);
            request.conversation
        });
        stopped.sort();
        let workers = [1, 2].map(|number| format!("{}/w{number}", hako.bot.id));
        assert_eq!(stopped, workers);
        hako.happens_in(&workers[0], &hear, ENDED);
        assert!(!hako.folder.join("trash").exists());
        hear(Said::Message(Message {
            conversation: workers[1].clone(),
            what: What::NotRunning,
        }));

        deleting.join().unwrap().unwrap();
        let id = &hako.bot.id;
        assert!(hako.folder.join("trash").is_dir() && !hako.bots.folder(id).exists());
        assert_eq!(hako.bots.all().unwrap(), Some(vec![]));
        assert!(hako.talks.log(ID).unwrap().is_none());
        assert!(!hako.talks.is_any_busy());
        assert!(hako.talks.open(id).is_err());
    }

    #[test]
    fn deletes_nothing_else_with_a_bot_that_nobody_talked_to() {
        let hako = ready(&[]);
        let logs = hako.folder.join("logs");
        assert_eq!(hako.talks.kept_of(&hako.bot.id).parent().unwrap(), logs);
        for folder in ["-Users-a", "-Users-a-memory"] {
            fs::create_dir_all(logs.join(folder)).unwrap();
        }
        hako.log("of-the-user", "");
        let left = || fs::read_dir(&logs).unwrap().count();
        let before = left();
        hako.talks.delete(&hako.bot.id).unwrap();
        assert_eq!((left(), hako.bots.all().unwrap()), (before, Some(vec![])));
        assert!(hako.talks.log("of-the-user").unwrap().is_some());
    }

    #[test]
    fn a_bot_that_cannot_be_deleted_is_there_again() {
        const ID: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
        let hako = ready(&[ID]);
        hako.log(ID, &answer("1", "a"));
        // Nothing can be moved over a folder with something in it.
        let trash = hako.folder.join("trash");
        fs::create_dir_all(trash.join("a")).unwrap();
        assert!(hako.talks.delete(&hako.bot.id).is_err());
        assert_eq!(hako.told(), Told::Gone);
        assert_eq!(hako.row().says, "a");
        assert_eq!(hako.talks.rows().unwrap().len(), 1);
        hako.open();
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        hako.start();

        fs::remove_dir_all(trash).unwrap();
        let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
        let deleting = thread::spawn(move || talks.delete(&id));
        while hako.asked() != Ask::Stop {}
        // Hako Bots ends, and nothing runs any more.
        hear(Said::Over(hako_runner::Over::UnknownMessage));
        deleting.join().unwrap().unwrap();
        assert_eq!(hako.talks.rows().unwrap(), []);
        assert!(hako.talks.log(ID).unwrap().is_none());
    }

    #[test]
    fn makes_nothing_for_a_user_without_bots() {
        let bot = ready(&[]);
        let bots = bot.folder.join("bots");
        fs::remove_dir_all(&bots).unwrap();
        bot.talks.keep_all().unwrap();
        assert!(!bots.exists());
    }

    fn ready(sessions: &[&str]) -> Outside {
        outside(sessions, Ok("/claude".into()))
    }

    impl Outside {
        fn open(&self) {
            self.talks.open(&self.bot.id).unwrap();
        }

        fn say(&self, text: &str) -> bool {
            self.talks.say(&self.bot.id, &[text.into()], false).unwrap()
        }

        /// The texts of the notices that are there after all of these.
        fn notices(&self) -> Vec<String> {
            let mut there: Vec<Notice> = Vec::new();
            for told in self.notified.try_iter() {
                let is_over = |id: &String| match &told {
                    notices::Told::New(notice) => notice.id == *id,
                    notices::Told::Over(ids) => ids.contains(id),
                };
                there.retain(|notice| !is_over(&notice.id));
                if let notices::Told::New(notice) = told {
                    assert_eq!(notice.title, self.bot.name);
                    assert_eq!(notices::bot_of(&notice.id), Some(self.bot.id.as_str()));
                    there.push(notice);
                }
            }
            there.into_iter().map(|notice| notice.body).collect()
        }

        /// The names of all that there is to offer after a `/`.
        fn offers(&self) -> Vec<String> {
            let commands = self.talks.commands(&self.bot.id);
            let names = commands.find("", true).into_iter();
            names.map(|offer| offer.name.clone()).collect()
        }

        fn rename(&self, id: &str, name: &str) {
            let name = Some(name.into());
            let changes = Changes {
                name,
                ..Changes::default()
            };
            self.talks.set_up(id, changes).unwrap();
        }

        /// In the place of an answer to what the Bot asks.
        fn reply(&self, text: &str) -> bool {
            self.talks.say(&self.bot.id, &[text.into()], true).unwrap()
        }

        /// The next one besides what is of the list alone.
        fn told(&self) -> Told {
            loop {
                match self.told.recv_timeout(LIMIT).unwrap() {
                    Told::Row(_) | Told::Answered => {}
                    told => return told,
                }
            }
        }

        /// The next one of the list.
        fn row(&self) -> Row {
            loop {
                if let Told::Row(row) = self.told.recv_timeout(LIMIT).unwrap() {
                    return row;
                }
            }
        }

        fn asks(&self) -> Ask {
            let request = self.asked.recv_timeout(LIMIT).unwrap();
            assert_eq!(request.conversation, self.bot.id);
            request.ask
        }

        /// The next one besides [`Ask::Forget`].
        fn asked(&self) -> Ask {
            loop {
                match self.asks() {
                    Ask::Forget { .. } => {}
                    ask => return ask,
                }
            }
        }

        fn start(&self) -> Start {
            match self.asked() {
                Ask::Start(start) => start,
                other => panic!("{other:?}"),
            }
        }

        /// Besides [`Ask::Forget`].
        fn asks_nothing(&self) {
            while let Ok(request) = self.asked.recv_timeout(Duration::from_millis(50)) {
                assert!(matches!(request.ask, Ask::Forget { .. }), "{request:?}");
            }
        }

        /// It is to run again, and has ended for that.
        fn make_way(&self, hear: &Hear, conversation: &str) {
            loop {
                let asked = self.asked.recv_timeout(LIMIT).unwrap();
                if !matches!(asked.ask, Ask::Forget { .. }) {
                    assert_eq!(asked, request(conversation, Ask::StopOne));
                    break;
                }
            }
            self.asks_nothing();
            self.happens_in(conversation, hear, ENDED);
        }

        /// What was said, by its ID, with the text.
        fn sent(&self) -> (String, String) {
            let Ask::Send { line } = self.asked() else {
                panic!();
            };
            let line: serde_json::Value = serde_json::from_str(&line).unwrap();
            let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
            (text(&line["uuid"]), text(&line["message"]["content"]))
        }

        fn happens(&self, hear: &Hear, event: Event) {
            self.happens_in(&self.bot.id, hear, event);
        }

        fn happens_in(&self, conversation: &str, hear: &Hear, event: Event) {
            hear(Said::Message(Message {
                conversation: conversation.into(),
                what: What::Happened(Numbered { number: 1, event }),
            }));
        }

        fn line(&self, hear: &Hear, line: &str) {
            self.happens(hear, Event::Output { line: line.into() });
        }

        fn state(&self, hear: &Hear, state: &str, session: &str) {
            self.line(
                hear,
                &format!(r#"{{"type":"system","subtype":"session_state_changed","state":"{state}","session_id":"{session}"}}"#),
            );
        }

        fn sessions(&self) -> Vec<String> {
            self.bots.all().unwrap().unwrap().remove(0).sessions
        }

        fn log(&self, session: &str, lines: &str) {
            fs::write(self.logs.join(format!("-a/{session}.jsonl")), lines).unwrap();
        }
    }

    fn answer(id: &str, text: &str) -> String {
        format!(
            r#"{{"type":"assistant","uuid":"{id}","timestamp":"2026-12-24T00:00:00Z","message":{{"content":[{{"type":"text","text":"{text}"}}]}}}}"#
        )
    }

    fn texts(items: &[Item]) -> Vec<&str> {
        items
            .iter()
            .map(|item| match &item.what {
                Shown::Said { parts } => match &parts[0] {
                    Part::Text(text) | Part::Command(text) => text.as_str(),
                    other => panic!("{other:?}"),
                },
                Shown::Answer { text, .. } => text,
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn says_what_the_user_says_and_shows_what_comes_of_it() {
        let hako = ready(&[]);
        hako.open();
        let empty = |state| Told::Opened {
            title: None,
            items: vec![],
            writing: String::new(),
            compacting: None,
            state,
            queue: vec![],
            held: None,
            runs: Box::default(),
            asking: vec![],
            known: vec![],
        };
        assert_eq!(hako.told(), empty(State::Idle));
        assert_eq!(hako.told(), Told::Now(State::Preparing));
        assert_eq!(hako.told(), Told::Now(State::Idle));
        let start = hako.start();
        let Session::New(session) = &start.session else {
            panic!("{start:?}");
        };
        assert_eq!(start.folder, hako.folder.join("bots").join(&hako.bot.id));
        assert_eq!(start.path, "/opt/tools:/bin");
        assert_eq!(start.keep.unwrap().logs, hako.logs);
        let hear = hako.hears.recv().unwrap();
        // Nothing was said in it yet.
        hako.state(&hear, "idle", session);
        assert!(matches!(hako.asks(), Ask::Forget { .. }));
        assert_eq!(hako.sessions(), [""; 0]);

        assert!(hako.say("やあ"));
        assert!(matches!(hako.told(), Told::Changed(changes) if changes.len() == 1));
        assert_eq!(hako.told(), Told::Now(State::Working));
        let (said, text) = hako.sent();
        assert_eq!(text, "やあ");
        // The next Hako goes on with it.
        assert!(hako.talks.is_any_at_work() && !hako.talks.is_any_busy());
        hako.state(&hear, "running", session);
        assert_eq!(&hako.sessions(), std::slice::from_ref(session));
        hako.line(
            &hear,
            &format!(r#"{{"type":"user","uuid":"{said}","isReplay":true,"timestamp":"2026-12-24T00:00:00Z","origin":{{"kind":"human"}},"message":{{"content":"やあ"}}}}"#),
        );
        assert!(matches!(hako.told(), Told::Changed(_)));
        hako.line(
            &hear,
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"こん"}}}"#,
        );
        assert_eq!(
            hako.told(),
            Told::Changed(vec![Change::Writes("こん".into())])
        );

        // The window was closed, and is opened again.
        hako.open();
        let Told::Opened {
            items,
            writing,
            state,
            ..
        } = hako.told()
        else {
            panic!();
        };
        assert_eq!((texts(&items), writing.as_str()), (vec!["やあ"], "こん"));
        assert_eq!(state, State::Working);

        hako.line(&hear, &answer("2", "こんにちは"));
        assert!(matches!(hako.told(), Told::Changed(changes) if changes.len() == 2));
        assert!(hako.asked.try_recv().is_err());
        hako.state(&hear, "idle", session);
        assert_eq!(hako.told(), Told::Now(State::Idle));
        assert!(!hako.talks.is_any_at_work());
        assert!(matches!(hako.asks(), Ask::Forget { .. }));
        assert_eq!(texts(&hako.talks.earlier(&hako.bot.id, "2")), ["やあ"]);
    }

    #[test]
    fn goes_on_with_what_claude_code_keeps_also_from_before_a_clear() {
        let hako = ready(&["a", "gone", "b", "c", "never"]);
        for session in ["a", "b", "c"] {
            hako.log(session, &(answer(session, session) + "\n"));
        }
        hako.open();
        let Told::Opened { items, .. } = hako.told() else {
            panic!();
        };
        assert_eq!(texts(&items), ["b", "c"]);

        let start = hako.start();
        assert_eq!(start.session, Session::Resume("c".into()));
        assert_eq!(start.keep.unwrap().earlier, ["a", "gone", "b"]);

        // The user clears it, after another name was given to the Bot.
        hako.bots
            .change(&hako.bot.id, |bot| bot.name = "新".into())
            .unwrap();
        let hear = hako.hears.recv().unwrap();
        hako.state(&hear, "running", "c");
        hako.log("d", "");
        hako.state(&hear, "idle", "d");
        assert_eq!(hako.sessions(), ["a", "gone", "b", "c", "d"]);
        assert_eq!(hako.bots.all().unwrap().unwrap()[0].name, "新");
    }

    #[test]
    fn tells_a_bot_who_it_is_and_has_its_workers_go_on() {
        let hako = ready(&[]);
        let named = |name: &str| {
            let change = |bot: &mut Bot| bot.name = name.into();
            hako.bots.change(&hako.bot.id, change).unwrap();
        };
        let has = |arguments: &[String], part: &str| {
            let at = arguments
                .iter()
                .position(|argument| argument == "--append-system-prompt");
            assert!(arguments[at.unwrap() + 1].contains(part), "{arguments:?}");
            for each in ["auto", "--include-partial-messages"] {
                assert!(arguments.contains(&each.into()), "{arguments:?}");
            }
        };
        hako.open();
        let start = hako.start();
        has(&start.arguments, "You are \"Hako\", a Bot in Hako");
        let workers = start.workers.unwrap();
        has(&workers.arguments, "You work for \"Hako\", another");
        assert_eq!(workers.logs, hako.logs);
        assert_eq!(workers.worktrees, hako.folder.join("worktrees"));
        assert_eq!(workers.known, []);

        let hear = hako.hears.recv().unwrap();
        let mut worker = Worker {
            number: 1,
            title: "題名".into(),
            prompt: "x".into(),
            folder: "/a".into(),
            works_in: "/b".into(),
            sessions: vec!["s".into()],
            worked: 0,
            begun: true,
            working: true,
            cut_off: false,
            unread: false,
            stopped: false,
            chosen: Choice::default(),
            ran_with: Choice::default(),
        };
        hako.happens(&hear, Event::Workers(vec![worker.clone()]));
        hako.happens(&hear, ENDED);
        named("新");
        hako.say("やあ");
        let start = hako.start();
        has(&start.arguments, "You are \"新\", a Bot in Hako");
        let workers = start.workers.unwrap();
        has(&workers.arguments, "You work for \"新\", another");
        assert_eq!(workers.known, std::slice::from_ref(&worker));

        hako.happens(&hear, cut_off());
        hear(Said::Over(hako_runner::Over::UnknownMessage));
        worker.working = false;
        hako.say("やあ");
        let hear = hako.hears.recv().unwrap();
        hako.happens(&hear, Event::Workers(vec![worker]));
        assert!(!hako.bots.all().unwrap().unwrap()[0].workers[0].working);
    }

    #[test]
    fn asks_the_user_for_a_worker_and_keeps_nothing_else_of_it() {
        let hako = ready(&[]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        while hako.told() != Told::Now(State::Idle) {}
        hako.happens(
            &hear,
            Event::Workers(vec![worker(1, "一つ目"), worker(2, "二つ目")]),
        );
        while !matches!(hako.told(), Told::Known(known) if known.len() == 2) {}
        let id = |number: u64| format!("{}/w{number}", hako.bot.id);
        let says = |number: u64, line: &str| {
            let line = line.into();
            hako.happens_in(&id(number), &hear, Event::Output { line });
        };
        let asks = |number: u64, question: &str, tool: &str, input: &str| {
            says(
                number,
                &format!(
                    r#"{{"type":"control_request","request_id":"{question}","request":{{"subtype":"can_use_tool","tool_name":"{tool}","input":{input}}}}}"#
                ),
            );
        };
        let asking = || {
            let Told::Asking(asking) = hako.told() else {
                panic!();
            };
            let of = |asking: WorkerAsks| format!("{} {}", asking.title, asking.question.id);
            asking.into_iter().map(of).collect::<Vec<_>>()
        };
        let next = |number: u64| {
            let asked = hako.asked.try_recv().ok()?;
            assert_eq!(asked.conversation, id(number));
            Some(asked.ask)
        };

        says(1, r#"{"type":"assistant","message":{"content":[]}}"#);
        asks(1, "q1", "Bash", r#"{"command":"ls"}"#);
        assert_eq!(asking(), ["一つ目 q1"]);
        // The Bot itself goes on.
        let row = hako.row();
        assert!(row.workers[0].asks && !row.asks && !row.unread);
        assert!(hako.say("やあ"));
        assert_eq!(hako.sent().1, "やあ");
        asks(2, "q2", "Edit", r#"{"file_path":"/a"}"#);
        while !matches!(hako.told(), Told::Changed(_)) {}
        while hako.told() != Told::Now(State::Working) {}
        assert_eq!(asking(), ["二つ目 q2", "一つ目 q1"]);

        hako.talks.answer(&id(1), "q1", &Answer::Yes);
        assert_eq!(asking(), ["二つ目 q2"]);
        assert!(matches!(next(1), Some(Ask::Send { line }) if line.contains("allow")));
        hako.talks.answer(&id(1), "q1", &Answer::No);
        says(2, r#"{"type":"control_cancel_request","request_id":"q2"}"#);
        assert!(asking().is_empty());
        asks(1, "q3", "Bash", r#"{"command":"ls"}"#);
        assert_eq!(asking(), ["一つ目 q3"]);
        hako.happens_in(&id(1), &hear, cut_off());
        assert!(asking().is_empty());
        assert_eq!(next(1), Some(Ask::Forget { through: 1 }));

        // Also to go ahead with a plan.
        asks(1, "q4", "ExitPlanMode", r##"{"plan":"# a"}"##);
        assert_eq!(asking(), ["一つ目 q4"]);
        hako.talks.answer(&id(1), "q4", &Answer::Yes);
        assert!(matches!(next(1), Some(Ask::Send { line }) if line.contains("allow")));
        assert!(asking().is_empty());
        says(
            1,
            r#"{"type":"system","subtype":"session_state_changed","state":"idle","session_id":"s"}"#,
        );
        assert_eq!(next(1), Some(Ask::Forget { through: 1 }));
        assert_eq!(next(1), None);
    }

    #[test]
    fn loses_no_conversation_when_it_cannot_look_for_it() {
        let hako = ready(&["a"]);
        hako.log("a", &(answer("a", "a") + "\n"));
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        hear(Said::Over(hako_runner::Over::UnknownMessage));

        let away = hako.folder.join("away");
        fs::rename(&hako.logs, &away).unwrap();
        fs::write(&hako.logs, "").unwrap();
        // It did nothing, so there is nothing to say.
        while hako.told() != Told::Now(State::Idle) {}
        hako.say("やあ");
        while !matches!(hako.told(), Told::Now(State::Failed(_))) {}
        fs::remove_file(&hako.logs).unwrap();
        fs::rename(&away, &hako.logs).unwrap();
        hako.say("やあ");
        assert_eq!(hako.start().session, Session::Resume("a".into()));
    }

    /// Claude Code has a file for it a moment before it has what was said.
    #[test]
    fn starts_a_new_conversation_when_it_ended_before_anything_was_said_in_one() {
        let hako = ready(&["a"]);
        hako.log("a", "{\"type\":\"api-request-route\"}\n{\"type\":\"us");
        hako.open();
        assert!(matches!(hako.start().session, Session::New(_)));
    }

    #[test]
    fn says_it_again_to_the_next_one_when_one_ends_before_it_gets_to_it() {
        let hako = ready(&[]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        hako.say("読んだ");
        let (read, _) = hako.sent();
        hako.line(
            &hear,
            &format!(r#"{{"type":"command_lifecycle","command_uuid":"{read}","state":"started"}}"#),
        );
        hako.happens(&hear, ENDED);
        assert!(!hako.talks.is_any_busy());

        hako.say("まだ");
        hako.start();
        assert_eq!(hako.sent().1, "まだ");
        hear(Said::Over(hako_runner::Over::UnknownMessage));
        while !matches!(hako.told(), Told::Now(State::Failed(why)) if why.is_in_the_middle()) {}

        // With a Hako Bots of its own. What the last one still says is nothing.
        hako.say("次");
        hako.start();
        assert_eq!([hako.sent().1, hako.sent().1], ["まだ", "次"]);
        let next = hako.hears.recv().unwrap();
        hako.happens(&hear, ENDED);
        while hako.told() != Told::Now(State::Working) {}
        let settings = vec![hako_runner::messages::Unread {
            file: "settings.json".into(),
            path: "a".into(),
            message: "b".into(),
        }];
        let why = NotStarted::Settings(settings.clone());
        hako.happens(&next, Event::NotStarted(why));
        let failed = State::Failed(Trouble::settings(settings, Path::new("/")));
        assert_eq!(hako.told(), Told::Now(failed));
    }

    const RUN: &str = "このコマンドの実行を許可しますか？";
    /// The notice of it.
    const ASKS: &str = "コマンドの実行の許可を求めています";

    const ENDED: Event = Event::Ended(Ended {
        asked: false,
        cut_off: false,
        background: false,
        status: String::new(),
        error: String::new(),
    });

    /// It was at work.
    fn cut_off() -> Event {
        Event::Ended(Ended {
            asked: false,
            cut_off: true,
            background: false,
            status: "signal: 9 (SIGKILL)".into(),
            error: String::new(),
        })
    }

    fn broke_off() -> State {
        State::Failed(Trouble::broke_off("signal: 9 (SIGKILL)".into()))
    }

    fn began(id: &str) -> String {
        format!(r#"{{"type":"command_lifecycle","command_uuid":"{id}","state":"started"}}"#)
    }

    /// The Bot reads the first one, and the others are in the queue. Gives the IDs.
    fn busy(hako: &Outside, texts: &[&str]) -> (Hear, Vec<String>) {
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        let ids = texts.iter().map(|text| {
            assert!(hako.say(text));
            let (id, said) = hako.sent();
            assert_eq!(said, *text);
            id
        });
        let ids: Vec<_> = ids.collect();
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(&ids[0]));
        while hako.told.try_recv().is_ok() {}
        (hear, ids)
    }

    fn in_queue(told: &Told) -> Vec<String> {
        let Told::Queue(queue) = told else {
            panic!("{told:?}");
        };
        queue.iter().map(|text| said::text(&text.parts)).collect()
    }

    impl Outside {
        /// What Claude Code is asked for, with the ID of that.
        fn control(&self) -> (String, serde_json::Value) {
            let Ask::Send { line } = self.asked() else {
                panic!();
            };
            let mut line: serde_json::Value = serde_json::from_str(&line).unwrap();
            let id = line["request_id"].as_str().unwrap().into();
            (id, line["request"].take())
        }

        fn answers(&self, hear: &Hear, request: &str, answer: &serde_json::Value) {
            let line = json!({"type": "control_response", "response": {
                "subtype": "success", "request_id": request, "response": answer,
            }});
            self.line(hear, &line.to_string());
        }

        fn queue(&self) -> Vec<String> {
            let all = self.talks.lock();
            let queue = all.talks[&self.bot.id].waiting.queue();
            queue.iter().map(|text| said::text(&text.parts)).collect()
        }
    }

    #[test]
    fn a_text_is_in_the_queue_until_the_bot_reads_it() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["やあ"]);
        assert!(hako.say("もう一つ"));
        assert_eq!(in_queue(&hako.told()), ["もう一つ"]);
        let (id, _) = hako.sent();
        hako.open();
        assert!(matches!(hako.told(), Told::Opened { queue, .. } if queue.len() == 1));

        // It is idle for a moment before it reads it, and that is not the end.
        hako.state(&hear, "idle", "s");
        assert!(
            hako.told
                .try_iter()
                .all(|told| matches!(told, Told::Row(row) if row.at_work))
        );
        hako.line(&hear, &began(&id));
        let Told::Changed(changes) = hako.told() else {
            panic!();
        };
        assert!(matches!(&changes[..], [Change::Add { item, .. }] if item.id == id));
        assert_eq!(in_queue(&hako.told()), [""; 0]);
        assert_eq!(hako.told(), Told::Now(State::Idle));
    }

    #[test]
    fn a_stop_gives_the_user_back_what_is_in_the_queue() {
        let hako = ready(&[]);
        let (hear, ids) = busy(&hako, &["やあ", "一", "二"]);
        hako.talks.close();
        hako.talks.stop(&hako.bot.id).unwrap();
        let (request, what) = hako.control();
        assert_eq!(what["subtype"], "interrupt");
        for id in &ids[1..] {
            hako.line(
                &hear,
                &format!(
                    r#"{{"type":"command_lifecycle","command_uuid":"{id}","state":"cancelled"}}"#
                ),
            );
        }
        assert_eq!(hako.queue(), ["一", "二"]);
        hako.answers(&hear, &request, &json!({"cancelled": ids[1..]}));
        assert_eq!(hako.queue(), [""; 0]);

        // Also when no window is there. It is kept until a page took it.
        let returned = Returned {
            number: 1,
            parts: vec!["一\n二".into()],
        };
        assert_eq!(hako.told(), Told::Returned(returned.clone()));
        assert_eq!(hako.talks.returned()[&hako.bot.id], [returned]);
        hako.talks.write_draft(&hako.bot.id, vec![], Some(1));
        assert!(hako.talks.returned().is_empty());
        hako.state(&hear, "idle", "s");
        assert!(!hako.talks.is_any_busy());

        // There is nothing to stop.
        hako.talks.stop(&hako.bot.id).unwrap();
        assert!(hako.say("次"));
        assert_eq!(hako.sent().1, "次");
    }

    #[test]
    fn a_window_that_comes_later_knows_since_when_the_conversation_is_made_shorter() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["やあ"]);
        let line = r#"{"type":"system","subtype":"status","status":"compacting","written_at":"t"}"#;
        hako.line(&hear, line);
        let since = Some("t".to_string());
        assert_eq!(
            hako.told(),
            Told::Changed(vec![Change::Compacts(since.clone())])
        );
        hako.open();
        assert!(matches!(hako.told(), Told::Opened { compacting, .. } if compacting == since));

        // Claude Code is gone in the middle of it.
        hako.happens(&hear, ENDED);
        assert_eq!(hako.told(), Told::Changed(vec![Change::Compacts(None)]));
    }

    #[test]
    fn what_the_bot_was_stopped_before_it_read_leaves_the_conversation() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["前"]);
        // It made way for the next one, which it began with then.
        hako.say("やあ");
        let ids = [hako.sent().0];
        hako.line(
            &hear,
            r#"{"type":"result","terminal_reason":"aborted_tools","num_turns":2,"queued_turn_count":1}"#,
        );
        hako.line(&hear, &began(&ids[0]));
        while hako.told.try_recv().is_ok() {}
        hako.talks.stop(&hako.bot.id).unwrap();
        let (request, _) = hako.control();
        hako.answers(&hear, &request, &json!({"cancelled": []}));
        hako.line(
            &hear,
            r#"{"type":"result","is_error":true,"terminal_reason":"aborted_streaming","num_turns":0}"#,
        );
        let gone = Change::Remove(ids[0].clone());
        assert_eq!(hako.told(), Told::Changed(vec![gone]));
        assert!(matches!(hako.told(), Told::Returned(back) if back.parts == ["やあ".into()]));
    }

    #[test]
    fn has_the_queue_read_now_and_gives_one_of_it_back() {
        let hako = ready(&[]);
        let (hear, ids) = busy(&hako, &["やあ", "一", "二"]);
        hako.talks.take_out(&hako.bot.id, &ids[1], true).unwrap();
        let (request, what) = hako.control();
        assert_eq!(what["message_uuid"], json!(ids[1]));
        hako.answers(&hear, &request, &json!({"cancelled": true}));
        assert_eq!(in_queue(&hako.told()), ["二"]);
        assert!(matches!(hako.told(), Told::Returned(back) if back.parts == ["一".into()]));

        hako.talks.read_now(&hako.bot.id).unwrap();
        let (_, what) = hako.control();
        assert_eq!(what, json!({"subtype": "interrupt", "send_now": true}));
        assert_eq!(hako.queue(), ["二"]);
    }

    /// Opening the Bot, or Hako Bots coming back, sends nothing by itself.
    #[test]
    fn the_queue_stays_when_claude_code_ends_and_is_sent_once_the_user_says_so() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["やあ", "一", "二"]);
        hako.happens(&hear, cut_off());
        assert_eq!(hako.told(), Told::Now(broke_off()));
        // It is there after an update too.
        assert!(!hako.talks.is_any_busy());
        hako.open();
        assert!(matches!(hako.told(), Told::Opened { state, .. } if state == broke_off()));
        assert_eq!(hako.queue(), ["一", "二"]);
        assert!(!hako.talks.rows().unwrap()[0].at_work);

        hako.talks.read_now(&hako.bot.id).unwrap();
        hako.start();
        assert_eq!([hako.sent().1, hako.sent().1], ["一", "二"]);
        while hako.told() != Told::Now(State::Working) {}

        hako.happens(&hear, ENDED);
        assert!(hako.say("三"));
        hako.start();
        let sent = [hako.sent().1, hako.sent().1, hako.sent().1];
        assert_eq!(sent, ["一", "二", "三"]);

        // Claude Code is not asked for what it does not have.
        hako.happens(&hear, cut_off());
        hako.open();
        let queue = hako.talks.lock().talks[&hako.bot.id]
            .waiting
            .queue()
            .to_vec();
        for (text, back) in [(&queue[0], true), (&queue[1], false)] {
            hako.talks.take_out(&hako.bot.id, &text.id, back).unwrap();
        }
        while hako.queue() != ["三"] {}
        let returned = hako.talks.returned().remove(&hako.bot.id).unwrap();
        assert!(matches!(&returned[..], [back] if back.parts == ["一".into()]));
        hako.asks_nothing();
    }

    #[test]
    fn a_stop_while_claude_code_is_on_its_way_gives_all_back() {
        let (go, wait) = channel::<()>();
        let wait = Mutex::new(wait);
        let hako = outside_that(&[], move |_| {
            let _ = wait.lock().unwrap().recv();
            Ok(Got::at("/claude"))
        });
        hako.open();
        assert!(hako.say("やあ") && hako.say("一"));
        hako.talks.stop(&hako.bot.id).unwrap();
        assert!(
            matches!(&hako.talks.returned()[&hako.bot.id][..], [back] if back.parts == ["やあ\n一".into()])
        );
        drop(go);
        hako.start();
        assert!(hako.say("次"));
        assert_eq!(hako.sent().1, "次");
    }

    #[test]
    fn has_what_there_is_to_offer_also_after_claude_code_ended() {
        let hako = ready(&[]);
        assert!(hako.offers().is_empty());
        let (hear, _) = busy(&hako, &["やあ"]);
        let command = |name: &str| json!({"name": name, "description": "x", "argumentHint": ""});
        hako.answers(&hear, INITIALIZED, &json!({"commands": [command("a")]}));
        assert_eq!(hako.told(), Told::Commands);
        assert_eq!(hako.offers(), ["a"]);

        let changed = json!({
            "type": "system",
            "subtype": "commands_changed",
            "commands": [command("a"), command("b")],
        });
        hako.line(&hear, &changed.to_string());
        assert_eq!(hako.told(), Told::Commands);
        hako.happens(&hear, ENDED);
        assert_eq!(hako.offers(), ["a", "b"]);
    }

    #[test]
    fn runs_with_what_the_user_chose_and_says_what_there_is_to_choose() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["やあ"]);
        let model = |value: &str, id: &str, efforts: &[&str]| json!({"value": value, "resolvedModel": id, "displayName": "x", "supportedEffortLevels": efforts});
        hako.answers(
            &hear,
            INITIALIZED,
            &json!({
                "account": {"email": "a@a.example"},
                "models": [model("opus", "claude-opus", &["low", "max"]), model("haiku", "claude-haiku", &[]), json!({"value": "own", "displayName": "x"})],
            }),
        );
        assert!(matches!(hako.told(), Told::Runs(runs) if runs.models[2].id == "own"));
        let now = |model: &str, effort: Option<&str>| {
            let (model, effort) = (model.into(), effort.map(String::from));
            Some(Now { model, effort })
        };
        let (model, effort) = ("claude-sonnet".into(), None);
        hako.happens(&hear, Event::Runs { model, effort });
        assert!(matches!(hako.told(), Told::Runs(runs) if runs.now == now("claude-sonnet", None)));

        let choice = |model: Option<&str>, effort: Option<&str>| Choice {
            model: model.map(String::from),
            effort: effort.map(String::from),
        };
        // What follows from the choice shows at once, and the rest once it is told. The last
        // model makes no effort.
        for (asked, chosen, runs_with) in [
            (
                choice(Some("opus"), Some("max")),
                choice(Some("opus"), Some("max")),
                now("claude-opus", Some("max")),
            ),
            (
                choice(None, None),
                choice(None, None),
                now("claude-opus", Some("max")),
            ),
            (
                choice(None, Some("low")),
                choice(None, Some("low")),
                now("claude-opus", Some("low")),
            ),
            (
                choice(Some("haiku"), Some("max")),
                choice(Some("haiku"), None),
                now("claude-haiku", None),
            ),
        ] {
            hako.talks.choose(&hako.bot.id, asked);
            let Told::Runs(runs) = hako.told() else {
                panic!();
            };
            assert_eq!((&runs.chosen, runs.now), (&chosen, runs_with));
            assert_eq!(hako.asked(), Ask::Choose(chosen.clone()));
            assert_eq!(hako.bots.all().unwrap().unwrap()[0].runs, chosen);
        }

        // Nothing says what the default is while it does not run.
        hako.happens(&hear, ENDED);
        hako.told();
        for (asked, runs_with) in [
            (
                choice(Some("opus"), Some("low")),
                now("claude-opus", Some("low")),
            ),
            (choice(Some("opus"), None), now("claude-opus", None)),
            (choice(None, None), None),
            (choice(Some("haiku"), None), now("claude-haiku", None)),
        ] {
            hako.talks.choose(&hako.bot.id, asked);
            assert!(matches!(hako.told(), Told::Runs(runs) if runs.now == runs_with));
        }
        assert!(hako.say("次"));
        assert_eq!(hako.start().runs, choice(Some("haiku"), None));
    }

    #[test]
    fn says_how_far_the_download_is_until_claude_code_is_there() {
        let (go_on, wait) = channel();
        let wait = Mutex::new(wait);
        let hako = outside_that(&[], move |got| {
            // Many come for the same megabyte.
            for so_far in [0, 1, 126_000_000, 126_000_001] {
                got(so_far, 332_000_000);
            }
            let _ = wait.lock().unwrap().recv();
            Ok(Got::at("/claude"))
        });
        hako.open();
        hako.told();
        let state = |so_far| Told::Now(State::HeldUp(Holdup::download(so_far, 332_000_000)));
        assert_eq!(hako.told(), Told::Now(State::Preparing));
        assert_eq!(hako.told(), state(0));
        assert_eq!(hako.told(), state(126_000_000));
        let rows = hako.talks.rows().unwrap();
        assert_eq!(rows[0].says, "ダウンロードしています");
        assert!(!rows[0].unread);
        go_on.send(()).unwrap();
        assert_eq!(hako.told(), Told::Now(State::Idle));
    }

    #[test]
    fn says_what_claude_code_waits_for_until_it_got_through() {
        let hako = ready(&[]);
        hako.open();
        let hear = hako.hears.recv().unwrap();
        hako.start();
        hako.say("a");
        hako.state(&hear, "running", "s");
        while hako.told() != Told::Now(State::Working) {}
        let retry = r#"{"type":"system","subtype":"api_retry","attempt":3,"error_status":null}"#;
        hako.line(&hear, retry);
        assert!(matches!(hako.told(), Told::Now(State::HeldUp(_))));
        assert!(hako.talks.rows().unwrap()[0].at_work);
        hako.line(&hear, &answer("a", "b"));
        while hako.told() != Told::Now(State::Working) {}
    }

    /// What Claude Code says to someone who is not signed in.
    const SIGNED_OUT: &str = r#"{"type":"assistant","uuid":"e","message":{"role":"assistant","model":"<synthetic>","content":[{"type":"text","text":"a"}]},"is_api_error_message":true,"error":"authentication_failed","api_error":"no_credential"}"#;

    #[test]
    fn says_the_same_again_once_the_user_signed_in() {
        let hako = ready(&[]);
        hako.open();
        let hear = hako.hears.recv().unwrap();
        hako.start();
        hako.say("a");
        let (said, _) = hako.sent();
        hako.line(&hear, &began(&said));
        hako.line(&hear, SIGNED_OUT);
        while hako.row().says != "サインインが必要です。" {}
        let go_on = || {
            hako.talks.go_on(&hako.bot.id).unwrap();
            hako.sign_ins.recv_timeout(LIMIT).unwrap()
        };

        // The user closed the page, or said no there.
        let first = go_on();
        let second = go_on();
        assert!(hako.talks.is_any_busy());
        let _ = first.send(true);
        second.send(false).unwrap();
        hako.asks_nothing();

        // The one that runs may not know of it for a while.
        go_on().send(true).unwrap();
        while !hako.row().at_work {}
        hako.say("b");
        hako.make_way(&hear, &hako.bot.id);
        hako.start();
        let (again, text) = hako.sent();
        assert_eq!((text.as_str(), again != said), ("a", true));
        assert_eq!(hako.sent().1, "b");
        let shown = hako.talks.lock().talks[&hako.bot.id]
            .conversation
            .as_ref()
            .unwrap()
            .items(None, PAGE)
            .to_vec();
        let ids: Vec<_> = shown.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, [again.as_str()]);
    }

    #[test]
    fn leaves_a_command_that_still_runs_alone_once_the_user_signed_in() {
        let hako = ready(&[]);
        hako.open();
        let hear = hako.hears.recv().unwrap();
        hako.start();
        hako.say("a");
        let (said, _) = hako.sent();
        hako.line(&hear, &began(&said));
        hako.line(&hear, r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_type":"local_bash"}]}"#);
        hako.line(&hear, SIGNED_OUT);
        while hako.row().says != "サインインが必要です。" {}
        hako.talks.go_on(&hako.bot.id).unwrap();
        let signs_in = hako.sign_ins.recv_timeout(LIMIT).unwrap();
        signs_in.send(true).unwrap();
        assert_eq!(hako.sent().1, "a");
    }

    /// The Claude Code that runs was told the name when it started.
    #[test]
    fn is_started_again_with_its_new_name_for_what_the_user_says_next() {
        let hako = ready(&[]);
        hako.open();
        let hear = hako.hears.recv().unwrap();
        let start = hako.start();
        assert!(start.arguments.concat().contains("\"Hako\""));
        let answers = |said: &str| {
            hako.state(&hear, "running", "s");
            hako.line(&hear, &began(said));
            hako.state(&hear, "idle", "s");
        };
        let rename = |name: &str| hako.rename(&hako.bot.id, name);

        // Nothing that it does not know.
        for name in ["Hako", " Hako\n", " "] {
            rename(name);
        }
        hako.say("a");
        let (said, text) = hako.sent();
        assert_eq!(text, "a");
        answers(&said);

        // Not before there is something to say, and once for all of it.
        rename("一");
        rename("二");
        hako.asks_nothing();
        hako.say("b");
        hako.say("c");
        hako.make_way(&hear, &hako.bot.id);
        assert!(hako.start().arguments.concat().contains("\"二\""));
        assert_eq!([hako.sent().1, hako.sent().1], ["b", "c"]);
        hako.asks_nothing();
        let ids: Vec<_> = {
            let all = hako.talks.lock();
            let items = all.talks[&hako.bot.id].conversation.as_ref().unwrap();
            let items = items.items(None, PAGE).iter();
            items.map(|item| item.id.clone()).collect()
        };
        answers(ids.last().unwrap());
        hako.say("d");
        assert_eq!(hako.sent().1, "d");
        hako.asks_nothing();
    }

    /// The mark is only for the user to see.
    #[test]
    fn is_started_again_for_all_that_it_reads_then_but_not_for_a_mark() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["a"]);
        hako.state(&hear, "idle", "s");
        let set_up = |changes| hako.talks.set_up(&hako.bot.id, changes).unwrap();
        set_up(Changes {
            mark: Some(3),
            ..Changes::default()
        });
        hako.say("b");
        let (said, text) = hako.sent();
        assert_eq!(text, "b");
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(&said));
        hako.state(&hear, "idle", "s");

        set_up(Changes {
            task: Some("短く。".into()),
            ..Changes::default()
        });
        hako.say("c");
        hako.make_way(&hear, &hako.bot.id);
        hako.start();
        let (said, text) = hako.sent();
        assert_eq!(text, "c");
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(&said));
        hako.state(&hear, "idle", "s");

        // The Bot wrote that itself, or the user did in another app.
        let folder = hako.bots.folder(&hako.bot.id);
        fs::write(folder.join("CLAUDE.md"), "短く。\n英語で。").unwrap();
        hako.say("d");
        hako.make_way(&hear, &hako.bot.id);
        hako.start();
        let (said, text) = hako.sent();
        assert_eq!(text, "d");
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(&said));
        hako.state(&hear, "idle", "s");

        // It searches its notes each time.
        fs::write(folder.join("knowledge/a.md"), "a").unwrap();
        // Nobody can tell what is in this.
        fs::write(folder.join("CLAUDE.md"), b"\xff").unwrap();
        hako.say("e");
        assert_eq!(hako.sent().1, "e");
        hako.asks_nothing();
    }

    /// Or it would stop in the middle of its work for what is not for it.
    #[test]
    fn a_worker_is_not_started_again_for_what_its_bot_goes_by() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["a"]);
        hako.state(&hear, "idle", "s");
        let is = Worker {
            working: false,
            ..worker(1, "題名")
        };
        hako.happens(&hear, Event::Workers(vec![is]));
        let worker = worker_of(&hako);
        hako.talks.open(&worker).unwrap();
        fs::write(hako.bots.folder(&hako.bot.id).join("CLAUDE.md"), "短く。").unwrap();
        assert!(hako.talks.say(&worker, &["b".into()], false).unwrap());
        let mut asked = hako.asked.iter();
        let asked = asked.find(|asked| matches!(asked.ask, Ask::Send { .. } | Ask::StopOne));
        let asked = asked.unwrap();
        assert_eq!(asked.conversation, worker);
        assert!(matches!(asked.ask, Ask::Send { .. }), "{asked:?}");
        hako.asks_nothing();
    }

    #[test]
    fn has_notes_in_the_place_of_what_claude_code_remembers() {
        let hako = ready(&[]);
        hako.open();
        let start = hako.start();
        assert_eq!(start.arguments[0], "--settings");
        let settings: serde_json::Value = serde_json::from_str(&start.arguments[1]).unwrap();
        let expected = json!({
            "env": {"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1"},
            KEEPS_ALL.0: KEEPS_ALL.1,
        });
        assert_eq!(settings, expected);
        // So that its first search finds a folder.
        assert!(hako.bots.folder(&hako.bot.id).join("knowledge").is_dir());

        // A repository is not only for the workers of Hako.
        let of_workers = start.workers.unwrap().arguments.concat();
        assert!(!of_workers.contains("AUTO_MEMORY") && !of_workers.contains("knowledge"));
    }

    #[test]
    fn has_what_was_remembered_among_its_notes_once() {
        let hako = ready(&[]);
        let id = &hako.bot.id;
        let folder = hako.bots.folder(id);
        let carried_over = |is: Option<bool>| {
            if let Some(is) = is {
                let change = |bot: &mut Bot| bot.carried_over = is;
                hako.bots.change(id, change).unwrap();
            }
            hako.bots.all().unwrap().unwrap()[0].carried_over
        };
        // There was never anything to carry over for a new one.
        assert!(carried_over(None));
        carried_over(Some(false));
        let memory = hako.talks.kept_of(id).join("memory");
        fs::create_dir_all(&memory).unwrap();
        for file in ["MEMORY.md", "a.md", "b.md"] {
            fs::write(memory.join(file), file).unwrap();
        }
        let files = || {
            let notes = hako.talks.setup(id).unwrap().notes.into_iter();
            let mut files: Vec<_> = notes.map(|note| note.file).collect();
            files.sort();
            files
        };

        // It cannot write there, and works all the same.
        fs::write(folder.join("knowledge"), "").unwrap();
        assert!(hako.talks.setup(id).is_err());
        hako.open();
        hako.start();
        assert!(!carried_over(None));

        fs::remove_file(folder.join("knowledge")).unwrap();
        assert_eq!(files(), ["a.md", "b.md"]);
        assert!(carried_over(None));
        // The Bot deleted one since.
        fs::remove_file(folder.join("knowledge/a.md")).unwrap();
        assert_eq!(files(), ["b.md"]);
        fs::remove_dir_all(folder.join("knowledge")).unwrap();
        assert!(files().is_empty());
        assert!(folder.join("knowledge").is_dir());
    }

    /// The error is the one that says so.
    #[test]
    fn a_folder_that_is_gone_is_not_there_again_for_the_notes() {
        let hako = ready(&[]);
        let folder = hako.bots.folder(&hako.bot.id);
        fs::remove_dir(&folder).unwrap();
        hako.open();
        hako.start();
        assert!(!folder.exists());
    }

    #[test]
    fn is_not_started_again_in_the_middle_of_something() {
        let hako = ready(&[]);
        let (hear, ids) = busy(&hako, &["a", "b"]);
        let rename = |name: &str| hako.rename(&hako.bot.id, name);
        rename("一");
        // While it is at work, also in the moment before it gets to the next one.
        let says = |text: &str| {
            hako.say(text);
            assert_eq!(hako.sent().1, text);
        };
        says("c");
        hako.state(&hear, "idle", "s");
        says("d");
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(&ids[1]));

        // What it asks is answered by the one that asks.
        hako.line(&hear, r#"{"type":"control_request","request_id":"1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"ls"}}}"#);
        hako.reply("e");
        assert_eq!(hako.sent().1, "e");
        assert!(matches!(hako.asked(), Ask::Send { .. }));

        // A command that it left running would end with it.
        let tasks = |tasks: &str| {
            hako.line(
                &hear,
                &format!(
                    r#"{{"type":"system","subtype":"background_tasks_changed","tasks":[{tasks}]}}"#
                ),
            );
        };
        tasks(r#"{"task_type":"local_bash"}"#);
        while hako.talks.lock().talks[&hako.bot.id].waiting.is_any() {
            let next = hako.talks.lock().talks[&hako.bot.id].waiting.queue()[0]
                .id
                .clone();
            hako.line(&hear, &began(&next));
        }
        hako.state(&hear, "idle", "s");
        hako.say("f");
        let (last, text) = hako.sent();
        assert_eq!(text, "f");
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(&last));
        tasks("");
        hako.state(&hear, "idle", "s");

        // It still does not know.
        hako.say("g");
        hako.make_way(&hear, &hako.bot.id);
        assert!(hako.start().arguments.concat().contains("\"一\""));
        assert_eq!(hako.sent().1, "g");
    }

    #[test]
    fn is_not_started_again_when_it_was_since() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["a"]);
        hako.state(&hear, "idle", "s");
        hako.rename(&hako.bot.id, "一");
        hako.happens(&hear, ENDED);
        // While none runs, there is none to end.
        hako.rename(&hako.bot.id, "二");
        hako.say("b");
        assert!(hako.start().arguments.concat().contains("\"二\""));
        let (said, text) = hako.sent();
        assert_eq!(text, "b");
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(&said));
        hako.state(&hear, "idle", "s");
        hako.say("c");
        assert_eq!(hako.sent().1, "c");
        hako.asks_nothing();
    }

    #[test]
    fn is_not_started_again_when_it_had_yet_to_start() {
        let (go_on, wait) = channel();
        let wait = Mutex::new(wait);
        let hako = outside_that(&[], move |_| {
            let _ = wait.lock().unwrap().recv();
            Ok(Got::at("/claude"))
        });
        hako.open();
        while hako.told() != Told::Now(State::Preparing) {}
        hako.rename(&hako.bot.id, "一");
        hako.say("a");
        go_on.send(()).unwrap();
        assert!(hako.start().arguments.concat().contains("\"一\""));
        assert_eq!(hako.sent().1, "a");
        hako.asks_nothing();
    }

    /// The user signed in too, which has it started again as well.
    #[test]
    fn is_started_again_once_for_two_reasons() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["a"]);
        hako.line(&hear, SIGNED_OUT);
        hako.state(&hear, "idle", "s");
        hako.rename(&hako.bot.id, "一");
        hako.say("b");
        hako.make_way(&hear, &hako.bot.id);
        assert!(hako.start().arguments.concat().contains("\"一\""));
        assert_eq!(hako.sent().1, "b");
        hako.asks_nothing();
    }

    #[test]
    fn says_so_when_there_is_no_claude_code_and_tries_again() {
        let hako = outside(&[], Err("offline".into()));
        hako.open();
        let failed = Told::Now(State::Failed(Trouble::no_claude_code()));
        while hako.told() != failed {}
        assert!(!hako.talks.is_any_busy());
        assert!(hako.say("やあ"));
        assert!(matches!(hako.told(), Told::Changed(_)));
        assert_eq!(hako.told(), Told::Now(State::Preparing));
        assert_eq!(hako.told(), failed);
        assert!(!hako.talks.is_any_busy());
    }

    #[test]
    fn a_bot_that_broke_off_goes_on_once_the_user_wants_that() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["やあ"]);
        hako.happens(&hear, cut_off());
        while hako.told() != Told::Now(broke_off()) {}
        let row = || hako.talks.rows().unwrap().remove(0);
        assert_eq!(row().says, "異常終了しました。");
        hako.open();
        hako.talks.go_on(&hako.bot.id).unwrap();
        hako.start();
        assert_eq!(hako.sent().1, "続けて");
        assert_eq!(row().says, "");

        // It did not get to that, so there is nothing else to say.
        hako.happens(&hear, cut_off());
        hako.talks.go_on(&hako.bot.id).unwrap();
        hako.start();
        assert_eq!(hako.sent().1, "続けて");
        assert!(hako.asked.try_recv().is_err());
    }

    #[test]
    fn says_nothing_of_a_bot_that_ended_with_nothing_to_do_until_a_worker_is_done() {
        let hako = ready(&[]);
        hako.open();
        let hear = hako.hears.recv().unwrap();
        hako.start();
        let workers = |unread: bool| {
            let mut workers = vec![worker(1, "一つ目"), worker(2, "二つ目")];
            // Also when a command that it left running still does.
            workers[0].unread = unread;
            Event::Workers(workers)
        };
        hako.happens(&hear, workers(false));
        while !matches!(hako.told(), Told::Known(known) if known.len() == 2) {}
        hako.happens(&hear, ENDED);
        hako.happens(&hear, workers(false));
        hako.asks_nothing();
        hako.happens(&hear, workers(true));
        hako.start();
        assert_eq!(hako.told(), Told::Now(State::Preparing));
        assert_eq!(hako.told(), Told::Now(State::Idle));

        // It cannot start any more, and nobody looks.
        hako.talks.close();
        hako.happens(&hear, Event::NotStarted(NotStarted::Other("a".into())));
        let row = hako.row();
        assert!(row.unread && row.says == "起動できませんでした。");
        hako.happens(&hear, workers(false));
        hako.happens(&hear, workers(true));
        hako.asks_nothing();
    }

    #[test]
    fn starts_again_for_what_was_said_as_claude_code_ended() {
        let hako = ready(&[]);
        hako.open();
        let hear = hako.hears.recv().unwrap();
        hako.start();
        hako.say("a");
        let said = hako.sent();
        // It ended before it got that.
        hako.happens(&hear, ENDED);
        hako.start();
        assert_eq!(hako.sent(), said);
    }

    /// Has all of them end, and waits until Hako Bots is to.
    fn end_all(hako: &Outside) -> thread::JoinHandle<()> {
        let talks = hako.talks.clone();
        let ending = thread::spawn(move || talks.end_all());
        while !hako.talks.lock().is_ending {
            assert!(!ending.is_finished());
            thread::yield_now();
        }
        ending
    }

    /// Hako Bots ended, as nobody could ask it for anything any more.
    fn closed() -> Said {
        Said::Over(Over::Itself(hako_runner::app::Why::Closed))
    }

    #[test]
    fn ends_all_of_them_without_a_word_of_something_that_went_wrong() {
        let hako = ready(&[]);
        let (hear, ids) = busy(&hako, &["a"]);
        hako.say("b");
        hako.line(&hear, &began(&ids[0]));
        hako.line(&hear, &answer("1", "途中まで"));
        hako.happens(&hear, Event::Workers(vec![worker(1, "一つ目")]));
        while !hako.row().workers.iter().any(|worker| worker.runs) {}
        hako.talks.close();
        assert!(hako.talks.is_any_at_work());
        hako.notices();

        let ending = end_all(&hako);
        while hako.asked.try_recv().is_ok() {}
        // As Hako Bots tells of what it stops.
        hako.happens(
            &hear,
            Event::Ended(Ended {
                asked: true,
                cut_off: true,
                background: false,
                status: "signal: 15 (SIGTERM)".into(),
                error: String::new(),
            }),
        );
        let stopped = Worker {
            working: false,
            cut_off: true,
            unread: true,
            ..worker(1, "一つ目")
        };
        hako.happens(&hear, Event::Workers(vec![stopped]));
        assert!(!ending.is_finished());
        hear(closed());
        ending.join().unwrap();

        // The Bot is not started again to hear of its worker.
        hako.asks_nothing();
        assert!(!hako.talks.is_any_at_work() && !hako.talks.is_any_busy());
        assert_eq!(hako.notices(), [""; 0]);
        let row = hako.talks.rows().unwrap().remove(0);
        assert_eq!((row.says.as_str(), row.at_work), ("途中まで", false));
        assert!(!row.unread && !row.workers[0].runs);
        let returned = &hako.talks.returned()[&hako.bot.id];
        assert_eq!(returned.len(), 1);
        assert_eq!(returned[0].parts, ["b".into()]);

        // The user turns them on again, and goes on with the same conversation.
        assert_eq!(hako.sessions(), ["s"]);
        hako.log("s", r#"{"type":"user","uuid":"u"}"#);
        hako.open();
        assert_eq!(hako.start().session, Session::Resume("s".into()));
        hako.say("c");
        assert_eq!(hako.sent().1, "c");
    }

    #[test]
    fn asks_nothing_any_more_once_all_of_them_ended() {
        let hako = ready(&[]);
        let (hear, _) = busy(&hako, &["a"]);
        hako.talks.close();
        hako.line(&hear, &asks_to_run("q", "ls"));
        while hako.row().at_work {}
        assert!(hako.talks.is_any_at_work());
        assert_eq!(hako.notices().len(), 1);
        let ending = end_all(&hako);
        hear(closed());
        ending.join().unwrap();
        assert_eq!(hako.notices(), [""; 0]);
        assert!(!hako.talks.is_any_at_work());
    }

    #[test]
    fn starts_none_that_was_on_its_way_as_all_of_them_ended() {
        let (go_on, wait) = channel();
        let (came, comes) = channel();
        let wait = Mutex::new((came, wait));
        let hako = outside_that(&[], move |_| {
            let wait = wait.lock().unwrap();
            wait.0.send(()).unwrap();
            wait.1.recv().unwrap();
            Ok(Got::at("/claude"))
        });
        hako.open();
        // Hako gets Claude Code, but not for something the user said.
        assert!(hako.talks.is_any_busy() && !hako.talks.is_any_at_work());
        hako.say("a");
        assert!(hako.talks.is_any_at_work());
        hako.talks.end_all();
        assert!(!hako.talks.is_any_busy());
        assert_eq!(hako.talks.returned()[&hako.bot.id][0].parts, ["a".into()]);

        // They are on again before the first one is there. That one goes on first, so it has to
        // wait already: its thread can start later than the next one's.
        comes.recv().unwrap();
        hako.open();
        go_on.send(()).unwrap();
        hako.asks_nothing();
        go_on.send(()).unwrap();
        hako.start();
        hako.asks_nothing();
    }

    #[test]
    fn says_nothing_went_wrong_where_there_is_no_claude_code_as_they_are_off() {
        let hako = outside_that(&[], |_| Err(No::Off));
        hako.open();
        hako.say("a");
        while hako.talks.is_any_busy() {
            thread::yield_now();
        }
        assert_eq!(hako.talks.returned()[&hako.bot.id][0].parts, ["a".into()]);
        let all = hako.talks.lock();
        assert_eq!(all.talks[&hako.bot.id].state(), State::Idle);
    }

    #[test]
    fn gives_signing_in_up_as_all_of_them_ended() {
        let hako = ready(&[]);
        hako.open();
        let hear = hako.hears.recv().unwrap();
        hako.start();
        hako.line(&hear, SIGNED_OUT);
        while hako.row().says != "サインインが必要です。" {}
        hako.talks.go_on(&hako.bot.id).unwrap();
        let signs_in = hako.sign_ins.recv_timeout(LIMIT).unwrap();
        assert!(hako.talks.is_any_busy() && !hako.talks.is_any_at_work());
        let ending = end_all(&hako);
        hear(closed());
        ending.join().unwrap();
        assert!(!hako.talks.is_any_busy());
        // The user can still be on the page as that is closed.
        let _ = signs_in.send(true);
        hako.asks_nothing();
    }

    #[test]
    fn opens_no_page_to_sign_in_once_that_was_given_up() {
        let (go_on, wait) = channel();
        let wait = Mutex::new(wait);
        let hako = outside_that(&[], move |_| {
            wait.lock().unwrap().recv().unwrap();
            Ok(Got::at("/claude"))
        });
        go_on.send(()).unwrap();
        hako.open();
        let hear = hako.hears.recv().unwrap();
        hako.start();
        hako.line(&hear, SIGNED_OUT);
        while hako.row().says != "サインインが必要です。" {}
        hako.talks.go_on(&hako.bot.id).unwrap();
        let ending = end_all(&hako);
        hear(closed());
        ending.join().unwrap();
        go_on.send(()).unwrap();
        let opened = hako.sign_ins.recv_timeout(Duration::from_millis(200));
        assert!(opened.is_err());
    }

    #[test]
    fn says_so_when_hako_bots_ended_with_a_worker_at_work() {
        let hako = ready(&[]);
        hako.open();
        let hear = hako.hears.recv().unwrap();
        hako.start();
        hako.happens(&hear, Event::Workers(vec![worker(1, "一つ目")]));
        hako.happens(&hear, ENDED);
        assert!(hako.talks.is_any_at_work());
        hear(Said::Over(hako_runner::Over::UnknownMessage));
        assert!(!hako.talks.is_any_at_work());
        while !matches!(hako.told(), Told::Now(State::Failed(why)) if why.is_in_the_middle()) {}
        hako.talks.go_on(&hako.bot.id).unwrap();
        hako.start();
        assert_eq!(hako.sent().1, "続けて");
    }

    #[test]
    fn says_so_when_the_conversation_cannot_be_read_and_tries_again() {
        let hako = ready(&["a"]);
        hako.log("a", &(answer("a", "a") + "\n"));
        let away = hako.folder.join("away");
        fs::rename(&hako.logs, &away).unwrap();
        fs::write(&hako.logs, "").unwrap();
        hako.open();
        assert!(matches!(
            hako.told(),
            Told::Opened { state: State::Failed(why), .. } if why.goes_on.is_some()
        ));
        assert!(!hako.say("やあ"));

        fs::remove_file(&hako.logs).unwrap();
        fs::rename(&away, &hako.logs).unwrap();
        hako.talks.go_on(&hako.bot.id).unwrap();
        assert!(matches!(hako.told(), Told::Opened { items, .. } if items.len() == 1));
        hako.start();
    }

    #[test]
    fn answers_each_question_so_that_claude_code_does_not_wait_for_ever() {
        let hako = ready(&[]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        for (subtype, expected) in [("elicitation", "cancel"), ("new", "error")] {
            // Cut inside an emoji.
            hako.line(
                &hear,
                &format!(r#"{{"type":"control_request","request_id":"q1","request":{{"subtype":"{subtype}","input":"\\ud83d"}}}}"#),
            );
            let Ask::Send { line } = hako.asked() else {
                panic!();
            };
            assert!(line.contains("q1") && line.contains(expected), "{line}");
        }
    }

    #[test]
    fn waits_for_what_the_user_answers() {
        let hako = ready(&["a"]);
        hako.log("a", &(answer("a", "a") + "\n"));
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        while hako.told() != Told::Now(State::Idle) {}
        assert!(hako.say("やあ"));
        hako.sent();
        hako.state(&hear, "running", "a");
        while hako.told() != Told::Now(State::Working) {}
        let asks = |id: &str| {
            hako.line(
                &hear,
                &format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"can_use_tool","tool_name":"Bash","input":{{"command":"{id}"}}}}}}"#),
            );
        };
        let asked = |expected: &str| matches!(hako.told(), Told::Now(State::Asks(question)) if question.id == expected);
        let answered = || {
            let Ask::Send { line } = hako.asked() else {
                panic!();
            };
            line
        };
        let row = || hako.talks.rows().unwrap().remove(0);

        // The oldest one first.
        asks("1");
        assert!(asked("1"));
        asks("2");
        assert_eq!((row().at_work, row().says.as_str()), (false, RUN));
        assert!(row().asks && !row().unread && !hako.talks.is_any_busy());
        hako.talks.answer(&hako.bot.id, "1", &Answer::Yes);
        assert!(asked("2"));
        assert!(answered().contains("allow"));
        // It is answered already.
        hako.talks.answer(&hako.bot.id, "1", &Answer::No);
        hako.line(
            &hear,
            r#"{"type":"control_cancel_request","request_id":"2"}"#,
        );
        assert_eq!(hako.told(), Told::Now(State::Working));
        assert_eq!((row().at_work, row().says.as_str()), (true, "a"));

        // Seen, it is not forgotten.
        asks("2");
        hako.talks.in_front(true);
        assert!(row().asks);
        hako.talks.close();
        assert!(row().asks);
        hako.open();
        hako.talks.answer(&hako.bot.id, "2", &Answer::No);
        assert!(answered().contains("interrupt"));
        while hako.told() != Told::Now(State::Working) {}

        // What is said before the user sees them answers none, and what is said after
        // that all of them.
        asks("3");
        asks("4");
        assert!(asked("3"));
        assert!(hako.say("まだ") && hako.reply("/clear"));
        assert_eq!([hako.sent().1, hako.sent().1], ["まだ", "/clear"]);
        assert_eq!(row().says, RUN);
        assert!(hako.reply("やめて"));
        assert_eq!(hako.sent().1, "やめて");
        for id in ["3", "4"] {
            let line = answered();
            assert!(line.contains(id) && line.contains("deny") && !line.contains("interrupt"));
        }

        asks("5");
        hako.happens(&hear, cut_off());
        while hako.told() != Told::Now(broke_off()) {}
        assert_eq!(row().says, "異常終了しました。");
    }

    /// Claude Code notes it down as if it was cut off while it ran.
    #[test]
    fn what_was_never_answered_was_not_done() {
        let ran = |id: &str| {
            format!(
                r#"{{"type":"assistant","uuid":"of {id}","message":{{"content":[{{"type":"tool_use","id":"{id}","name":"Bash","input":{{"command":"ls"}}}}]}}}}"#
            )
        };
        let hako = ready(&["a"]);
        let log = [ran("1"), ran("2"), ran("3")].join("\n");
        hako.log("a", &(answer("a", "a") + "\n"));
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        for id in ["1", "2", "3"] {
            hako.line(&hear, &ran(id));
        }
        for id in ["1", "2"] {
            hako.line(
                &hear,
                &format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"can_use_tool","tool_name":"Bash","tool_use_id":"{id}","input":{{"command":"ls"}}}}}}"#),
            );
        }
        let kept = || hako.bots.all().unwrap().unwrap().remove(0).unanswered;
        assert_eq!(kept(), ["1", "2"]);
        hako.talks.answer(&hako.bot.id, "1", &Answer::Yes);
        assert_eq!(kept(), ["2"]);

        let outcomes = |items: &[Item]| -> Vec<Outcome> {
            let ends = items.iter().filter_map(|item| match &item.what {
                Shown::Step { end, .. } => Some(end.as_ref()?.outcome),
                _ => None,
            });
            ends.collect()
        };
        let expected = [Outcome::Stopped, Outcome::Refused, Outcome::Stopped];
        hako.happens(&hear, ENDED);
        let all = |hako: &Outside| {
            let all = hako.talks.lock();
            let conversation = all.talks[&hako.bot.id].conversation.as_ref();
            conversation.unwrap().items(None, 9).to_vec()
        };
        assert_eq!(outcomes(&all(&hako)), expected);

        // Hako can quit at any time.
        hako.log("a", &(log + "\n"));
        hako.talks.lock().list.clear();
        hako.open();
        assert_eq!(outcomes(&all(&hako)), expected);
        assert_eq!(kept(), ["2"]);
    }

    #[test]
    fn stops_with_a_no_to_what_was_asked() {
        let hako = ready(&[]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        hako.state(&hear, "running", "a");
        hako.line(
            &hear,
            r#"{"type":"control_request","request_id":"1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"ls"}}}"#,
        );
        assert!(hako.say("一") && hako.say("二"));
        let ids = [hako.sent().0, hako.sent().0];
        hako.talks.stop(&hako.bot.id).unwrap();
        let expected = [
            &ids[1],
            &ids[0],
            r#""behavior":"deny""#,
            r#""subtype":"interrupt""#,
        ];
        for expected in expected {
            let Ask::Send { line } = hako.asked() else {
                panic!();
            };
            assert!(line.contains(expected), "{line}");
        }
        assert_eq!(hako.talks.rows().unwrap()[0].says, "");
    }

    #[test]
    fn hands_what_an_mcp_server_asks_to_the_user_and_the_answer_back() {
        let hako = ready(&[]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        hako.state(&hear, "running", "a");
        let asks = |id: &str| {
            hako.line(
                &hear,
                &format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"elicitation","mcp_server_name":"deploy","message":"どの環境？","mode":"form","requested_schema":{{"properties":{{"env":{{"type":"string"}}}}}},"property_order":["env"]}}}}"#),
            );
        };
        let tool = r#"{"type":"assistant","uuid":"of 1","timestamp":"2026-12-24T03:07:04.599Z","message":{"content":[{"type":"tool_use","id":"t1","name":"mcp__deploy__start","input":{}}]}}"#.to_string();
        let answered = |expected: &str| {
            let Ask::Send { line } = hako.asked() else {
                panic!();
            };
            assert!(line.contains(expected), "{line}");
        };
        let stopped = || hako.talks.lock().talks[&hako.bot.id].stopped;
        let row = || hako.talks.rows().unwrap().remove(0);

        hako.line(&hear, &tool);
        asks("1");
        assert_eq!((row().at_work, row().says.as_str()), (false, "どの環境？"));
        let shown = |hako: &Outside| -> Vec<String> {
            let all = hako.talks.lock();
            let conversation = all.talks[&hako.bot.id].conversation.as_ref();
            let items = conversation.unwrap().items(None, 20).iter();
            let words = items.map(|item| match &item.what {
                Shown::Server(of) => {
                    assert_eq!((&*of.server, &*of.message), ("deploy", "どの環境？"));
                    format!("{:?}", of.became)
                }
                Shown::Step { .. } => "step".into(),
                Shown::Answer { text, .. } => text.clone(),
                Shown::Said { .. } => ">".into(),
                other => panic!("{other:?}"),
            });
            words.collect()
        };
        let filled = || match hako.talks.lock().talks[&hako.bot.id].state() {
            State::Asks(question) => question.filled,
            other => panic!("{other:?}"),
        };
        assert_eq!(filled(), None);
        let first = json!({ "env": "sta" });
        hako.talks.fill(&hako.bot.id, "1", &first);
        assert_eq!(filled(), Some(first));
        // Claude goes on with a no of the user, and so does the Bot.
        hako.talks.answer(&hako.bot.id, "1", &Answer::No);
        answered("decline");
        assert!(row().at_work && !stopped());

        // The server can ask the same again, and that is another question.
        asks("2");
        assert_eq!(filled(), None);
        assert!(hako.reply("やめて"));
        assert_eq!(hako.sent().1, "やめて");
        answered("cancel");

        asks("3");
        asks("3b");
        hako.talks.stop(&hako.bot.id).unwrap();
        answered("cancel");
        answered("cancel");
        answered("interrupt");
        assert!(stopped());

        // Hako cannot ask this, and nobody waits for the next one any more.
        hako.line(
            &hear,
            r#"{"type":"control_request","request_id":"4","request":{"subtype":"elicitation","mcp_server_name":"deploy","message":"どの環境？","mode":"new"}}"#,
        );
        answered("cancel");
        asks("5");
        hako.line(
            &hear,
            r#"{"type":"control_cancel_request","request_id":"5"}"#,
        );
        asks("6");
        let filled = r#"{"type":"filled","value":{"env":"staging"}}"#;
        let filled = serde_json::from_str(filled).unwrap();
        hako.talks.answer(&hako.bot.id, "6", &filled);
        answered("accept");
        let last = answer("last", "できました").replace("2026", "2999");
        hako.line(&hear, &last);
        let became = [
            "Declined",
            "Skipped",
            "Skipped",
            "Skipped",
            "Unknown",
            "TakenBack",
            r#"Answered([Given { label: "env", value: "staging" }])"#,
        ];
        // Claude did not get to what the user said.
        let end = [">", "できました"];
        assert_eq!(shown(&hako)[1..], [&became[..], &end].concat());

        // Claude Code keeps none of them.
        let kept = [&tool, &last].map(|line| line.clone() + "\n");
        hako.log("a", &kept.concat());
        hako.talks.lock().list.clear();
        hako.open();
        assert_eq!(
            shown(&hako),
            [&["step"], &became[..], &["できました"]].concat()
        );
    }

    #[test]
    fn goes_on_once_the_user_or_the_server_says_that_a_page_is_done_with() {
        let hako = ready(&[]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        hako.state(&hear, "running", "a");
        let asks = |id: &str| {
            hako.line(
                &hear,
                &format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"elicitation","mcp_server_name":"a","message":"接続","mode":"url","url":"https://a.b/c?key=1","elicitation_id":"e{id}"}}}}"#),
            );
            while !matches!(hako.told(), Told::Now(State::Asks(question)) if question.id == id) {}
        };
        let done = |id: &str| {
            hako.line(
                &hear,
                &format!(r#"{{"type":"system","subtype":"elicitation_complete","mcp_server_name":"a","elicitation_id":"e{id}"}}"#),
            );
        };
        let accepted = |id: &str| {
            let Ask::Send { line } = hako.asked() else {
                panic!();
            };
            assert!(line.contains(id) && line.contains(r#""accept""#), "{line}");
        };
        let bot = &hako.bot.id;

        asks("1");
        assert_eq!(hako.talks.page(bot, "1").unwrap(), "https://a.b/c?key=1");
        // The user did not see that page yet.
        done("1");
        hako.asks_nothing();
        hako.talks.opened(bot, "1");
        assert!(matches!(hako.told(), Told::Now(State::Asks(asks)) if asks.page().unwrap().1));
        done("2");
        hako.line(
            &hear,
            r#"{"type":"system","subtype":"elicitation_complete","mcp_server_name":"b","elicitation_id":"e1"}"#,
        );
        hako.asks_nothing();
        done("1");
        accepted(r#""1""#);
        assert_eq!(hako.talks.page(bot, "1"), None);

        asks("3");
        hako.talks.opened(bot, "3");
        hako.talks.answer(bot, "3", &Answer::Yes);
        accepted(r#""3""#);
        // Without the key.
        let kept = hako.bots.asked(bot).unwrap();
        let expected = Became::Opened("a.b".into());
        assert!(kept.iter().all(|asked| asked.what.became == expected));
        assert_eq!(kept.len(), 2);

        // Hako quits before there is an answer. What was to be allowed was not done, and
        // the next Hako is to say so.
        asks("4");
        let run = asks_to_run("5", "ls").replace("tool_name", r#"tool_use_id":"t5","tool_name"#);
        hako.line(&hear, &run);
        let before = || hako.bots.all().unwrap().unwrap().remove(0).unanswered;
        while before().is_empty() {
            thread::yield_now();
        }
        hako.talks.end();
        assert_eq!(before().len(), 1);
        let last = || {
            let kept = hako.bots.asked(bot).unwrap().pop().unwrap();
            (kept.id, kept.what.became)
        };
        assert_eq!(last(), ("asked/4".into(), Became::TakenBack));
    }

    #[test]
    fn keeps_what_a_server_asked_as_claude_code_ended() {
        let hako = ready(&[]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv().unwrap();
        hako.line(
            &hear,
            r#"{"type":"control_request","request_id":"1","request":{"subtype":"elicitation","mcp_server_name":"a","message":"いい？","mode":"form","requested_schema":{"properties":{}}}}"#,
        );
        assert_eq!(hako.bots.asked(&hako.bot.id).unwrap(), []);
        hako.happens(&hear, ENDED);
        let kept = || hako.bots.asked(&hako.bot.id).unwrap();
        while kept().is_empty() {
            thread::yield_now();
        }
        let became: Vec<_> = kept().into_iter().map(|asked| asked.what.became).collect();
        assert_eq!(became, [Became::TakenBack]);
    }

    #[test]
    fn has_one_bot_at_first() {
        let folder = Folder::new();
        let talks = Talks::new(
            folder.path(),
            folder.path(),
            |_| panic!("it is not for work"),
            |_, told| panic!("{told:?}"),
            |told| panic!("{told:?}"),
        );
        let rows = talks.rows().unwrap();
        assert_eq!((rows.len(), rows[0].name.as_str()), (1, "Hako"));
        assert_eq!(talks.rows().unwrap(), rows);
    }

    #[test]
    fn says_in_the_list_what_a_bot_said_last_and_whether_the_user_saw_it() {
        let hako = ready(&["a"]);
        hako.log("a", &(answer("1", "**前**") + "\n"));
        assert_eq!(hako.talks.rows().unwrap()[0].says, "");
        hako.talks.read_all().unwrap();
        assert_eq!(hako.row().says, "前");
        // Nothing of a conversation that is not open.
        assert!(hako.told.try_recv().is_err());

        hako.open();
        hako.talks.in_front(true);
        hako.start();
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        let answers = |text| {
            assert!(hako.say("やあ"));
            assert!(hako.row().at_work);
            let (said, _) = hako.sent();
            hako.state(&hear, "running", "a");
            hako.line(
                &hear,
                &format!(
                    r#"{{"type":"command_lifecycle","command_uuid":"{said}","state":"started"}}"#
                ),
            );
            hako.line(&hear, &answer(text, text));
            assert_eq!(hako.row().says, text);
            hako.state(&hear, "idle", "a");
            hako.row()
        };
        let seen = answers("見た");
        assert!(!seen.at_work && !seen.unread);

        hako.talks.in_front(false);
        let not_seen = answers("まだ");
        assert!(!not_seen.at_work && not_seen.unread);
        assert!(hako.bots.all().unwrap().unwrap()[0].unread);
        hako.talks.in_front(true);
        assert!(!hako.row().unread);
        assert!(!hako.bots.all().unwrap().unwrap()[0].unread);

        // The window closes, and opens again.
        hako.talks.close();
        assert!(answers("閉じた").unread);
        assert_eq!(hako.talks.rows().unwrap()[0].says, "閉じた");
        assert_eq!(hako.told.try_recv(), Ok(Told::Answered));
        hako.talks.in_front(true);
        assert!(hako.told.try_recv().is_err());
        hako.open();
        assert!(!hako.row().unread);
    }

    /// What happens to a Bot whose conversation nobody looks at, and whether there is
    /// something new in it then.
    #[test]
    fn has_something_new_only_when_there_is_something_to_see() {
        type Step = fn(&Outside, &Hear);
        let begins: Step = |hako, hear| {
            assert!(hako.say("やあ"));
            let (said, _) = hako.sent();
            hako.state(hear, "running", "a");
            hako.line(hear, &began(&said));
        };
        let says: Step = |hako, hear| hako.line(hear, &answer("2", "調べました"));
        let is_done: Step = |hako, hear| hako.state(hear, "idle", "a");
        let asks: Step = |hako, hear| hako.line(hear, &asks_to_run("q", "ls"));
        let asks_more: Step = |hako, hear| hako.line(hear, &asks_to_run("r", "pwd"));
        let takes_back: Step = |hako, hear| {
            hako.line(
                hear,
                r#"{"type":"control_cancel_request","request_id":"r"}"#,
            );
        };
        let refused: Step = |hako, _| hako.talks.answer(&hako.bot.id, "q", &Answer::No);
        let allowed: Step = |hako, _| hako.talks.answer(&hako.bot.id, "q", &Answer::Yes);
        let ends: Step = |hako, hear| hako.happens(hear, ENDED);
        let breaks_off: Step = |hako, hear| hako.happens(hear, cut_off());

        // Nothing is new of some, and of others there is no notice.
        let cases: &[(&str, Option<&str>, &[Step])] = &[
            ("it answered", Some("調べました"), &[begins, says, is_done]),
            ("it is not done", None, &[begins, says]),
            (
                "it was woken for nothing",
                None,
                &[
                    |hako, hear| hako.state(hear, "running", "a"),
                    |hako, hear| {
                        hako.line(hear, r#"{"type":"result","num_turns":0,"result":""}"#);
                    },
                    is_done,
                ],
            ),
            (
                "it was woken and answered",
                Some("調べました"),
                &[|hako, hear| hako.state(hear, "running", "a"), says, is_done],
            ),
            ("it said nothing", None, &[begins, is_done]),
            (
                "a command printed something",
                Some("ok"),
                &[
                    begins,
                    |hako, hear| {
                        hako.line(
                            hear,
                            r#"{"type":"assistant","uuid":"2","message":{"model":"<synthetic>","content":[{"type":"text","text":"ok"}]},"local_command_run":{"command":"usage"}}"#,
                        );
                    },
                    is_done,
                ],
            ),
            ("it asks", Some(ASKS), &[begins, asks]),
            (
                "it asks while the user looks",
                None,
                &[begins, |hako, _| hako.talks.in_front(true), asks],
            ),
            (
                "the user stopped it",
                None,
                &[
                    begins,
                    says,
                    |hako, _| hako.talks.stop(&hako.bot.id).unwrap(),
                    is_done,
                ],
            ),
            (
                "the user said no",
                None,
                &[begins, asks, SEEN, refused, says, is_done],
            ),
            (
                "the user said no, and the queue was read",
                Some("調べました"),
                &[
                    begins,
                    asks,
                    SEEN,
                    |hako, _| {
                        assert!(hako.say("次"));
                    },
                    refused,
                    |hako, hear| {
                        let (said, _) = hako.sent();
                        hako.line(hear, &began(&said));
                    },
                    says,
                    is_done,
                ],
            ),
            (
                "the user said yes",
                Some("調べました"),
                &[begins, asks, SEEN, allowed, says, is_done],
            ),
            (
                "it asks something else before the first is answered",
                Some(ASKS),
                &[begins, asks, SEEN, asks_more],
            ),
            (
                "the user saw all that it said",
                None,
                &[begins, says, SEEN, is_done],
            ),
            (
                "it answered after the user said no to a worker",
                Some("調べました"),
                &[
                    |hako, hear| {
                        let line = asks_to_run("q", "ls");
                        hako.happens_in(&worker_of(hako), hear, Event::Output { line });
                    },
                    SEEN,
                    |hako, _| hako.talks.answer(&worker_of(hako), "q", &Answer::No),
                    |hako, hear| hako.state(hear, "running", "a"),
                    says,
                    is_done,
                ],
            ),
            (
                "Hako Bots broke off",
                Some("異常終了しました。"),
                &[begins, |_, hear| {
                    hear(Said::Over(hako_runner::Over::UnknownMessage))
                }],
            ),
            (
                "it broke off",
                Some("異常終了しました。"),
                &[begins, says, breaks_off],
            ),
            (
                "it did not start",
                Some("起動できませんでした。"),
                &[|hako, hear| {
                    let why = NotStarted::Other("a".into());
                    hako.happens(hear, Event::NotStarted(why));
                }],
            ),
            (
                "it broke off once more, after the user had it go on",
                Some("異常終了しました。"),
                &[
                    begins,
                    breaks_off,
                    SEEN,
                    |hako, _| hako.talks.go_on(&hako.bot.id).unwrap(),
                    breaks_off,
                ],
            ),
            (
                "the plan is used up",
                Some("プランの上限に達しました。"),
                &[
                    begins,
                    says,
                    |hako, hear| hako.line(hear, &trouble("usage_limit_reached")),
                    is_done,
                ],
            ),
            (
                "it answered, and the user pays more for that",
                Some("調べました"),
                &[
                    begins,
                    |hako, hear| {
                        hako.line(
                            hear,
                            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","isUsingOverage":true}}"#,
                        );
                    },
                    says,
                    is_done,
                ],
            ),
            (
                "it broke off while it waited for an answer",
                Some("異常終了しました。"),
                &[begins, asks, SEEN, breaks_off],
            ),
            (
                "the user said no while it asked something else too",
                None,
                &[
                    begins, asks, asks_more, SEEN, refused, takes_back, says, is_done,
                ],
            ),
            (
                "it took back what it asked and went on",
                Some("調べました"),
                &[begins, asks_more, SEEN, takes_back, says, is_done],
            ),
            (
                "the user had the queue read at once",
                Some("次です"),
                &[
                    begins,
                    |hako, _| {
                        assert!(hako.say("次"));
                        hako.talks.read_now(&hako.bot.id).unwrap();
                    },
                    says,
                    SEEN,
                    is_done,
                    |hako, hear| {
                        let (said, _) = hako.sent();
                        hako.line(hear, &began(&said));
                    },
                    |hako, hear| hako.state(hear, "running", "a"),
                    |hako, hear| hako.line(hear, &answer("3", "次です")),
                    is_done,
                ],
            ),
            ("it ended with nothing to do", None, &[ends]),
            (
                "it ended after the user saw its answer",
                None,
                &[begins, says, is_done, SEEN, ends],
            ),
        ];
        for &(what, expected, steps) in cases {
            let hako = ready(&["a"]);
            hako.log("a", &(answer("1", "前") + "\n"));
            hako.open();
            hako.start();
            let hear = hako.hears.recv_timeout(LIMIT).unwrap();
            while hako.told() != Told::Now(State::Idle) {}
            for step in steps {
                step(&hako, &hear);
            }
            // The page moves the mark of the Bot for an answer alone, once its row has the dot.
            let is_answer = expected
                .is_some_and(|says| ["調べました", "ok", "次です"].contains(&says))
                // Its notice went away again.
                || what == "it ended after the user saw its answer";
            let mut answered = 0;
            let mut unread = false;
            for told in hako.told.try_iter() {
                match told {
                    Told::Row(row) => unread = row.unread,
                    Told::Answered => {
                        assert!(unread, "{what}");
                        answered += 1;
                    }
                    _ => {}
                }
            }
            assert_eq!(answered, usize::from(is_answer), "{what}");
            let row = hako.talks.rows().unwrap().remove(0);
            // What waits for an answer has a sign of its own.
            let has_dot = expected.is_some() && !row.asks;
            assert_eq!(row.unread, has_dot, "{what}");
            let said = expected.filter(|text| !text.is_empty());
            assert_eq!(hako.notices(), Vec::from_iter(said), "{what}");
        }
    }

    #[test]
    fn says_of_each_answer_that_the_user_does_not_see() {
        let hako = ready(&["a"]);
        hako.log("a", &(answer("1", "前") + "\n"));
        hako.open();
        hako.start();
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        while hako.told() != Told::Now(State::Idle) {}
        let answers = |id: &str| {
            while hako.told.try_recv().is_ok() {}
            hako.state(&hear, "running", "a");
            // The same words leave the row as it is.
            hako.line(&hear, &answer(id, "調べました"));
            hako.state(&hear, "idle", "a");
            let is = |told: &_| *told == Told::Answered;
            hako.told.try_iter().filter(is).count()
        };
        assert_eq!(answers("2"), 1);
        assert_eq!(answers("3"), 1);
        hako.talks.in_front(true);
        assert_eq!(answers("4"), 0);
        hako.talks.in_front(false);
        assert_eq!(answers("5"), 1);

        // What the user sees is only the worker.
        hako.happens(&hear, Event::Workers(vec![worker(1, "一つ目")]));
        hako.talks.open(&worker_of(&hako)).unwrap();
        hako.talks.in_front(true);
        assert_eq!(answers("6"), 1);
        hako.talks.open(&hako.bot.id).unwrap();
        assert_eq!(answers("7"), 0);
    }

    #[test]
    fn says_what_is_new_in_a_notice() {
        let hako = ready(&["a"]);
        hako.log("a", &(answer("1", "前") + "\n"));
        hako.open();
        hako.start();
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        while hako.told() != Told::Now(State::Idle) {}
        let asks = |id: &str, command: &str| hako.line(&hear, &asks_to_run(id, command));
        hako.happens(&hear, Event::Workers(vec![worker(1, "一つ目")]));
        let worker = worker_of(&hako);
        let worker_asks = |id: &str| {
            let line = asks_to_run(id, "ls");
            hako.happens_in(&worker, &hear, Event::Output { line });
        };
        let of_worker = "「一つ目」のワーカーがコマンドの実行の許可を求めています";

        hako.state(&hear, "running", "a");
        hako.line(&hear, &answer("2", "調べます"));
        assert!(hako.notices().is_empty());
        asks("q", "ls");
        worker_asks("q");
        worker_asks("r");
        assert_eq!(hako.notices(), [ASKS, of_worker, of_worker]);

        // One is answered, and the others are still there.
        hako.talks.answer(&hako.bot.id, "q", &Answer::Yes);
        hako.talks.answer(&worker, "q", &Answer::Yes);
        for id in ["q", &format!("{worker}/q")] {
            let over = notices::Told::Over(vec![notices::of_question(&hako.bot.id, id)]);
            assert_eq!(hako.notified.try_recv(), Ok(over));
        }

        // Its notice has the last thing that it said, and the next one takes its place.
        hako.line(&hear, &answer("3", "## 直した所\\n\\n1. **一覧**"));
        hako.state(&hear, "idle", "a");
        hako.state(&hear, "running", "a");
        hako.line(&hear, &answer("4", "終わりました。"));
        hako.state(&hear, "idle", "a");
        let news: Vec<_> = hako.notified.try_iter().collect();
        let said = |body: &str| {
            notices::Told::New(Notice {
                id: notices::of_words(&hako.bot.id),
                title: "Hako".into(),
                body: body.into(),
            })
        };
        assert_eq!(news, [said("直した所"), said("終わりました。")]);

        // The user looks at the worker, and then at the Bot.
        hako.talks.open(&worker).unwrap();
        hako.talks.in_front(true);
        let asked = notices::of_question(&hako.bot.id, &format!("{worker}/r"));
        let over = |ids: &[&String]| {
            let ids = ids.iter().copied().cloned().collect();
            Ok(notices::Told::Over(ids))
        };
        assert_eq!(hako.notified.try_recv(), over(&[&asked]));
        assert!(hako.notified.try_recv().is_err());
        hako.talks.open(&hako.bot.id).unwrap();
        let words = notices::of_words(&hako.bot.id);
        assert_eq!(hako.notified.try_recv(), over(&[&words, &asked]));

        // It still waits for an answer when they go, which is not news.
        hako.talks.close();
        assert!(hako.talks.rows().unwrap()[0].workers[0].asks);
        assert!(hako.notified.try_recv().is_err());
        assert!(hako.notified.try_recv().is_err());
    }

    #[test]
    fn has_no_notice_of_a_bot_that_is_deleted() {
        const ID: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
        let hako = ready(&[ID]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        while hako.told() != Told::Now(State::Idle) {}
        hako.state(&hear, "running", ID);
        hako.line(&hear, &answer("1", "a"));
        hako.state(&hear, "idle", ID);
        hako.line(&hear, &asks_to_run("q", "ls"));
        let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
        let deleting = thread::spawn(move || talks.delete(&id));
        assert_eq!(hako.asked(), Ask::Stop);
        hako.happens(&hear, ENDED);
        deleting.join().unwrap().unwrap();
        assert!(hako.notices().is_empty());
    }

    #[test]
    fn going_to_a_bot_is_not_seeing_the_one_that_was_open() {
        let hako = ready(&["a"]);
        hako.open();
        hako.start();
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        while hako.told() != Told::Now(State::Idle) {}
        hako.state(&hear, "running", "a");
        hako.line(&hear, &answer("1", "a"));
        hako.state(&hear, "idle", "a");
        let other = hako.bots.make("ghasec", 1, "").unwrap();

        hako.talks.go_to(&other.id).unwrap();
        while hako.told() != Told::GoTo {}
        // The window comes to the front after it.
        hako.talks.in_front(true);
        let rows = hako.talks.rows().unwrap();
        let unread = rows
            .iter()
            .find(|row| row.id == hako.bot.id)
            .unwrap()
            .unread;
        assert!(unread);
        assert_eq!(hako.notices(), ["a"]);

        // And the one it goes to is seen, once the window is there.
        hako.talks.in_front(false);
        hako.talks.go_to(&hako.bot.id).unwrap();
        hako.talks.in_front(true);
        assert!(!hako.talks.rows().unwrap().iter().any(|row| row.unread));
        let over = hako.notified.try_iter().last();
        assert!(
            matches!(over, Some(notices::Told::Over(ids)) if ids[0] == notices::of_words(&hako.bot.id))
        );
    }

    fn worker_of(hako: &Outside) -> String {
        format!("{}/w1", hako.bot.id)
    }

    /// The window comes to the front for a moment.
    const SEEN: fn(&Outside, &Hear) = |hako, _| {
        hako.talks.in_front(true);
        hako.talks.in_front(false);
    };

    fn trouble(error: &str) -> String {
        let content = json!([{"type": "text", "text": "API Error"}]);
        json!({
            "type": "assistant", "uuid": "9", "is_api_error_message": true, "error": error,
            "message": {"model": "<synthetic>", "content": content},
        })
        .to_string()
    }

    fn asks_to_run(id: &str, command: &str) -> String {
        format!(
            r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"can_use_tool","tool_name":"Bash","input":{{"command":"{command}"}}}}}}"#
        )
    }

    #[test]
    fn makes_uuids_of_the_random_kind() {
        let (one, other) = (new_uuid().unwrap(), new_uuid().unwrap());
        assert_ne!(one, other);
        let kinds: Vec<_> = one.split('-').map(str::len).collect();
        assert_eq!(kinds, [8, 4, 4, 4, 12]);
        assert_eq!(one.as_bytes()[14], b'4');
        assert!(b"89ab".contains(&one.as_bytes()[19]));
    }

    #[test]
    fn there_has_to_be_such_a_bot() {
        let folder = Folder::new();
        let talks = Talks::new(
            folder.path(),
            folder.path(),
            |_| panic!("it is not for work"),
            |_, told| panic!("{told:?}"),
            |told| panic!("{told:?}"),
        );
        assert!(talks.open("none").is_err());
        assert!(!talks.say("none", &["やあ".into()], false).unwrap());
        assert_eq!(talks.output("none", "1"), None);
    }
}
