//! What goes on between the user and the Bots. It has Hako Bots run a Claude Code
//! for each Bot that is talked to, gives it what the user says, and tells the
//! window what there is to show. No Tauri types.
//!
//! A Claude Code runs from when the conversation is first opened until Hako
//! quits, also while the window is closed, and goes on while Hako restarts (`handover.rs`). All that it says is taken in here as
//! it comes, so that a window that is opened again gets all of it.
//!
//! What there is of them, its lock and [`Talks::change`], which all of it goes through, are
//! here, and so is what makes, sets up, opens and closes a Bot. The rest is by its part in
//! `talks/`, and `told.rs` there has what the window gets.
//!
//! What Hako cuts off as it ends, however that happens, goes on once it is opened again
//! and the user says so ([`Bot::unfinished`], `drafts.rs`).

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{fs, io, mem};

use hako_runner::hooks::Hooks;
use hako_runner::messages::{Ask, Awaited, Choice, Request};
use hako_runner::{HakoBots, Said, keep};
use serde::{Deserialize, Serialize};

use super::asked::Asked;
use super::bot::{self, Bot, Bots};
use super::commands::Commands;
use super::conversation::question::{Question, SoFar};
use super::conversation::{Change, Conversation, Held, Item, Output};
use super::drafts::Drafts;
use super::holdup::Holdup;
use super::news::News;
use super::notes::{self, Note};
use super::notices::{self, Notice};
use super::picture::Pictures;
use super::schedules::Schedule;
use super::trouble::Trouble;
use super::waiting::Waiting;
use super::{hako_bots, login_shell, words};
use crate::base::ai::{Got, No};
use crate::support::trash::trash;
use bots::Look;
use listing::row;
use workers::{Hand, Heard};

pub use handover::Taken;
pub use schedules::ScheduleRow;
pub use told::{Known, Now, Returned, Row, Runs, State, Told, WorkerAsks};
pub use wakeups::Wakeup;
pub use workers::bot_of;

mod asking;
mod bots;
mod deleting;
mod handover;
mod listing;
mod running;
mod saying;
mod schedules;
mod talk;
mod told;
mod wakeups;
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
    /// What the Bots do at set times, by their IDs. It is taken after `all`, never before, and
    /// only the files of the Bots and the page are waited for while it is held.
    schedules: Mutex<HashMap<String, Vec<Schedule>>>,
    /// When the Bots go on by themselves, by their IDs. It is taken after
    /// `schedules`, never before.
    wakeups: Mutex<HashMap<String, Wakeup>>,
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
    /// How many messages wait for whether they can get to another Bot ([`Talks::may_message`]).
    checking: usize,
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
    /// The number of what happened last in it ([`hako_runner::messages::Numbered`]).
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
    /// What it is to be told then. Claude Code says when that is only once it may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timer: Option<String>,
    /// Whether it did something at set times before a `/clear`. Its Claude Code still does,
    /// and the next one would not.
    #[serde(default)]
    left_schedules: bool,
    /// The workers of a Bot that said something, or broke off, which it did not hear of yet.
    unheard: Vec<u64>,
    /// What a Bot waits for others to reply to.
    #[serde(default)]
    awaits: Vec<Awaited>,
    /// Whether there is something for a Bot that it is to begin with, of others or as its time
    /// came.
    #[serde(default)]
    is_next: bool,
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
    /// What it does at set times.
    schedules: Vec<ScheduleRow>,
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
        let bots = Bots::new(data);
        let all = bots.all();
        let all = all.inspect_err(|error| log::error!("failed to read the schedules: {error}"));
        let all = all.ok().flatten().unwrap_or_default().into_iter();
        let (mut schedules, mut wakeups) = (HashMap::new(), HashMap::new());
        for bot in all {
            wakeups.extend(bot.wakeup.map(|wakeup| (bot.id.clone(), wakeup)));
            schedules.insert(bot.id, bot.schedules);
        }
        Talks(Arc::new(Inner {
            bots,
            schedules: Mutex::new(schedules),
            wakeups: Mutex::new(wakeups),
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
            schedules: {
                let rows = self.schedule_rows(Some(id)).into_iter();
                rows.map(|(_, row)| row).collect()
            },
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
            awaits: Vec::new(),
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
            awaits: talk.awaits.clone(),
        };
        (self.0.tell)(id, opened);
    }

    /// The user goes to the conversation with a Bot, but not in the page. It is the one
    /// they look at from here on, before the page shows it.
    pub fn go_to(&self, id: &str) -> io::Result<()> {
        self.open(id)?;
        (self.0.tell)(id, Told::GoTo);
        Ok(())
    }

    /// The user goes to what a Bot is, but not in the page.
    pub fn go_to_setup(&self, id: &str) {
        (self.0.tell)(id, Told::Setup);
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

    fn lock(&self) -> MutexGuard<'_, All> {
        self.0.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn schedules(&self) -> MutexGuard<'_, HashMap<String, Vec<Schedule>>> {
        let schedules = &self.0.schedules;
        schedules.lock().unwrap_or_else(PoisonError::into_inner)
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
        self.are_done(id, &conversation);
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

    /// Where Claude Code has the conversations of a Bot, and what it remembered
    /// before a Bot had notes.
    fn kept_of(&self, id: &str) -> PathBuf {
        let folder = self.0.bots.folder(id);
        self.0.means.logs.join(keep::project_of(&folder))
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
        let (asked, awaits) = (talk.asked.len(), talk.awaits.clone());
        let ask = |what| {
            if let Some((_, ask)) = &hako_bots {
                ask.ask(request(id, what));
            }
        };
        let changes = change(talk, &ask);
        talk.is_not_reached(&ask);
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
            if talk.awaits != awaits {
                (self.0.tell)(id, Told::Awaits(talk.awaits.clone()));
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

    fn write(&self, id: &str, change: impl FnOnce(&mut Bot)) {
        if let Err(error) = self.0.bots.change(id, change) {
            log::error!("failed to keep what is known of a Bot: {error}");
        }
    }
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
mod tests;
