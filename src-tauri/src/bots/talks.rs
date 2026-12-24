//! What goes on between the user and the Bots. It has Hako Bots run a Claude Code
//! for each Bot that is talked to, gives it what the user says, and tells the
//! window what there is to show. No Tauri types.
//!
//! A Claude Code runs from when the conversation is first opened until Hako
//! quits, also while the window is closed. All that it says is taken in here as
//! it comes, so that a window that is opened again gets all of it.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::io;
use std::iter;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;

use hako_runner::Said;
use hako_runner::claude::{self, Model, Says, State as Doing, session};
use hako_runner::keep;
use hako_runner::messages::{
    Ask, Choice, Event, INITIALIZED, Keep, Message, NotStarted, Numbered, Request, Session, Start,
    Unread, What, Worker, Workers,
};
use serde::Serialize;
use serde_json::json;

use super::bot::{self, Bot, Bots};
use super::commands::Commands;
use super::conversation::question::{About, Answer, Question};
use super::conversation::{Change, Conversation, Item, Output};
use super::news::{self, Came, News};
use super::notices::{self, Notice};
use super::waiting::{self, Back, Text, Waiting};
use super::{claude_code, hako_bots, instructions, login_shell, trash, words};

mod deleting;

/// How many items the window gets at once.
const PAGE: usize = 100;

/// The name of the Bot there is from the start.
const FIRST: &str = "Hako";

/// What there is to tell of a Bot, in order. All but what is of the list is only of the
/// one whose conversation is open.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Told {
    /// What the list shows of it is now this. It can be one that was gone.
    Row(Row),
    /// It is not in the list any more.
    Gone,
    /// All that there is to show at first, in the place of what was there.
    Opened {
        /// The last ones.
        items: Vec<Item>,
        /// What came so far of the answer that is on its way.
        writing: String,
        /// Since when Claude Code makes the conversation shorter, if it does.
        compacting: Option<String>,
        state: State,
        queue: Vec<Text>,
        runs: Box<Runs>,
        asking: Vec<WorkerAsks>,
    },
    Changed(Vec<Change>),
    Now(State),
    /// All that is in the queue now.
    Queue(Vec<Text>),
    Runs(Runs),
    /// What there is to offer after a `/` is not the same any more ([`Talks::commands`]).
    Commands,
    /// The user gets this back in the box to write in. It is of any Bot, and comes
    /// until the page took it ([`Talks::took_back`]).
    Returned(Returned),
    /// What its workers wait for answers to is now this, the newest first.
    Asking(Vec<WorkerAsks>),
    /// The page is to open this one ([`Talks::go_to`]).
    GoTo,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Returned {
    /// Higher than the one before of the same Bot.
    pub number: u64,
    pub text: String,
}

/// The model of a Bot and how much effort it makes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Runs {
    pub chosen: Choice,
    /// What it runs with, as far as it is known.
    pub now: Option<Now>,
    /// What there is to choose. Nothing until Claude Code ran.
    pub models: Vec<Model>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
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

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum State {
    /// It waits for the user to say something.
    Idle,
    /// Hako gets Claude Code, which the first time is a download.
    Preparing,
    Working,
    /// It waits for the answer to this.
    Asks(Question),
    /// It is tried again with the next thing the user says.
    Failed(Failure),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Failure {
    /// There is no Claude Code to run, or nothing to run it in.
    NotReady,
    /// Claude Code cannot read these.
    Settings(Vec<Unread>),
    /// In the words of macOS or of Claude Code. They can quote what the user has,
    /// and are not for the record.
    NotStarted(String),
    Ended,
}

/// What the list of the Bots shows of one.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub name: String,
    pub mark: usize,
    /// What it asks, or else the last thing it said, in one line. Empty when it said
    /// nothing yet.
    pub says: String,
    /// Whether there is something that the user has not seen.
    pub unread: bool,
    /// Not while it waits for an answer.
    pub at_work: bool,
    /// Whether one of its workers is at work.
    pub workers: bool,
}

type Tell = Box<dyn Fn(&str, Told) + Send + Sync>;
type Notify = Box<dyn Fn(notices::Told) + Send + Sync>;
type Hear = Box<dyn Fn(Said) + Send>;
type Asks = Box<dyn Fn(Request) + Send>;
type Trash = Box<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;

/// What it takes to run a Claude Code.
struct Means {
    claude_code: Box<dyn Fn() -> Result<PathBuf, String> + Send + Sync>,
    path: Box<dyn Fn() -> Result<String, String> + Send + Sync>,
    hako_bots: Box<dyn Fn(Hear) -> Result<Asks, String> + Send + Sync>,
    /// Moves a folder to the Trash.
    trash: Trash,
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
    all: Mutex<All>,
    /// Something of a Bot stopped that is being deleted.
    stopped: Condvar,
}

#[derive(Default)]
struct All {
    /// With its number, as the one before can still have something to say.
    hako_bots: Option<(u64, Asks)>,
    started: u64,
    /// The ones that were read, by the IDs of the Bots.
    talks: HashMap<String, Talk>,
    deleting: HashMap<String, deleting::Going>,
    view: View,
}

/// What the user looks at.
#[derive(Default)]
struct View {
    /// The Bot whose conversation the window shows.
    open: Option<String>,
    /// Whether the window is in front.
    in_front: bool,
}

impl View {
    fn shows(&self, id: &str) -> bool {
        self.open.as_deref() == Some(id)
    }
}

struct Talk {
    row: Row,
    /// The conversations of the Bot in Claude Code, by their IDs there.
    sessions: Vec<String>,
    conversation: Conversation,
    stage: Stage,
    failure: Option<Failure>,
    busy: bool,
    /// Whether commands that it left running still do.
    background: bool,
    /// Whether one of its workers is at work, also while the Bot does not run.
    workers: bool,
    /// The conversations of its workers with their titles.
    titles: HashMap<String, String>,
    asking: Vec<WorkerAsks>,
    /// What it waits for an answer to, the oldest first. Another agent that Claude
    /// started can ask while Claude does.
    asks: Vec<Question>,
    /// What the ones before got no answer to, by the IDs of the items.
    unanswered: Vec<String>,
    /// What the user said and Claude Code did not get to. It is said again to the
    /// next one, when this one ends before it does.
    waiting: Waiting,
    /// What the page did not take back yet.
    returned: Vec<Returned>,
    /// How often something was returned.
    returns: u64,
    runs: Runs,
    commands: Arc<Commands>,
    news: News,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Off,
    Preparing,
    /// Hako Bots was asked to run it, and keeps what is said until it does.
    On,
}

impl Talks {
    /// `data` is Hako's data folder, and `home` the one of the user. `tell` gets
    /// what there is to tell of the Bot with an ID, and `notify` what is new where the
    /// user does not look. They may not ask for anything in here.
    pub fn new(
        data: &Path,
        home: &Path,
        tell: impl Fn(&str, Told) + Send + Sync + 'static,
        notify: impl Fn(notices::Told) + Send + Sync + 'static,
    ) -> Talks {
        let (program_in, bots_in) = (data.to_path_buf(), data.to_path_buf());
        let means = Means {
            claude_code: Box::new(move || claude_code::executable(&program_in)),
            path: Box::new(login_shell::path),
            hako_bots: Box::new(move |hear| {
                let hako_bots = hako_bots::start(&bots_in, hear)?;
                Ok(Box::new(move |request| hako_bots.ask(request)))
            }),
            trash: Box::new(trash::trash),
            logs: home.join(".claude/projects"),
            worktrees: home.join(".hako/worktrees"),
        };
        Talks::with(Bots::new(data), means, Box::new(tell), Box::new(notify))
    }

    fn with(bots: Bots, means: Means, tell: Tell, notify: Notify) -> Talks {
        Talks(Arc::new(Inner {
            bots,
            means,
            tell,
            notify,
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
        let row = |bot: Bot| match all.talks.get(&bot.id) {
            Some(talk) => talk.row.clone(),
            None => row(&bot),
        };
        let is_there = |bot: &Bot| !all.deleting.contains_key(&bot.id);
        Ok(bots.into_iter().filter(is_there).map(row).collect())
    }

    /// Makes a Bot with this name, which is to do the `task`. None when there is
    /// nothing to see in the name.
    pub fn make(&self, name: &str, mark: usize, task: &str) -> io::Result<Option<Row>> {
        if bot::name(name).is_empty() {
            return Ok(None);
        }
        Ok(Some(row(&self.0.bots.make(name, mark, task)?)))
    }

    /// Gives a Bot another name, unless there is nothing to see in it. Its Claude Code
    /// hears of it when it starts the next time. The row is told either way, as the
    /// name can be another one than the user wrote.
    pub fn rename(&self, id: &str, name: &str) -> io::Result<()> {
        let name = bot::name(name);
        let changed = if name.is_empty() {
            Ok(())
        } else {
            self.0.bots.change(id, |bot| bot.name = name)
        };
        let bot = self.bot(id)?;
        let mut all = self.lock();
        let row = match all.talks.get_mut(id) {
            Some(talk) => {
                talk.row.name = bot.name;
                talk.row.clone()
            }
            None => row(&bot),
        };
        (self.0.tell)(id, Told::Row(row));
        changed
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

    /// Tells all of the conversation with a Bot and what comes of it from now on,
    /// and has it ready to be talked to.
    pub fn open(&self, id: &str) -> io::Result<()> {
        self.read(id)?;
        let mut all = self.lock();
        if all.view.open.as_deref() != Some(id) {
            self.leave(&mut all);
        }
        all.view.open = Some(id.into());
        // It can be gone by now.
        let Some(talk) = all.talks.get(id) else {
            return Err(io::ErrorKind::NotFound.into());
        };
        let opened = Told::Opened {
            items: talk.conversation.items(None, PAGE).to_vec(),
            writing: talk.conversation.writing().into(),
            compacting: talk.conversation.compacting().map(String::from),
            state: talk.state(),
            queue: talk.waiting.queue().to_vec(),
            runs: Box::new(talk.runs.clone()),
            asking: talk.asking.clone(),
        };
        (self.0.tell)(id, opened);
        self.see(&mut all);
        drop(all);
        self.start(id);
        Ok(())
    }

    /// The user goes to the conversation with a Bot, but not in the page. It is the one
    /// they look at from here on, before the page shows it.
    pub fn go_to(&self, id: &str) -> io::Result<()> {
        self.open(id)?;
        (self.0.tell)(id, Told::GoTo);
        Ok(())
    }

    /// The window came to the front, or another one did.
    pub fn in_front(&self, in_front: bool) {
        let mut all = self.lock();
        all.view.in_front = in_front;
        self.see(&mut all);
    }

    /// The window closed. The Bots go on.
    pub fn close(&self) {
        let mut all = self.lock();
        self.leave(&mut all);
        all.view = View::default();
    }

    /// The user goes elsewhere, and is to come back when the Bot whose conversation is
    /// open waits for an answer, or one of its workers.
    fn leave(&self, all: &mut All) {
        let All { talks, view, .. } = all;
        let Some(id) = &view.open else {
            return;
        };
        if let Some(talk) = talks.get_mut(id).filter(|talk| talk.waits()) {
            self.change(view, id, talk, |talk| {
                talk.row.unread = true;
                Vec::new()
            });
        }
    }

    /// The user sees what the Bot said whose conversation is open.
    fn see(&self, all: &mut All) {
        let All { talks, view, .. } = all;
        let Some(id) = view.open.as_ref().filter(|_| view.in_front) else {
            return;
        };
        // Also when there is nothing new, as the Bot can be at work and have said a part.
        if let Some(talk) = talks.get_mut(id) {
            self.change(view, id, talk, |talk| {
                talk.row.unread = false;
                Vec::new()
            });
        }
    }

    /// The user says something, which is in the queue while the Bot is at work. When it
    /// `answers` what the Bot waits for, it is read at once. False when it is not said, as
    /// the Bot was not opened.
    pub fn say(&self, id: &str, text: &str, answers: bool) -> io::Result<bool> {
        let said = new_uuid()?;
        // Claude Code reads a command only once the answer it works on is over.
        let answers = answers && !text.starts_with('/');
        let is_said = self.act(id, |talk, ask| {
            let answered = if answers {
                mem::take(&mut talk.asks)
            } else {
                Vec::new()
            };
            let waits = talk.is_at_work() && answered.is_empty();
            let changes = if talk.waiting.say(&said, text, waits) {
                talk.conversation.say(&said, text)
            } else {
                Vec::new()
            };
            talk.give(ask);
            // After it, as Claude goes on with what it has once these are answered.
            for question in answered {
                let line = question.answer(&Answer::Reply);
                ask(Ask::Send { line });
            }
            changes
        });
        self.start(id);
        Ok(is_said)
    }

    /// Where Claude Code has the conversations of a Bot, and what it remembers.
    fn kept_of(&self, id: &str) -> PathBuf {
        let folder = self.0.bots.folder(id);
        self.0.means.logs.join(keep::project_of(&folder))
    }

    /// Has the Bot read all of the queue at once, and leave what it does for that.
    pub fn read_now(&self, id: &str) -> io::Result<()> {
        let asked = new_uuid()?;
        self.act(id, |talk, ask| {
            talk.waiting.go_on();
            talk.give(ask);
            if !talk.waiting.is_any_next() {
                return Vec::new();
            }
            // Before it, as a command would count as failed after it.
            for question in mem::take(&mut talk.asks) {
                let line = question.answer(&Answer::Reply);
                ask(Ask::Send { line });
            }
            if talk.busy {
                let line = waiting::read_now(&asked);
                ask(Ask::Send { line });
            }
            Vec::new()
        });
        self.start(id);
        Ok(())
    }

    /// Stops the Bot. What it did not read goes back to the user.
    pub fn stop(&self, id: &str) -> io::Result<()> {
        let asked = new_uuid()?;
        self.act(id, |talk, ask| match talk.stage {
            Stage::On if talk.is_at_work() => {
                talk.news.stop();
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
                    let line = question.answer(&Answer::No);
                    ask(Ask::Send { line });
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

    /// What the user gets back and the page did not take yet, by the IDs of the Bots.
    pub fn returned(&self) -> HashMap<String, Vec<Returned>> {
        let all = self.lock();
        let talks = all.talks.iter();
        let talks = talks.filter(|(_, talk)| !talk.returned.is_empty());
        talks
            .map(|(id, talk)| (id.clone(), talk.returned.clone()))
            .collect()
    }

    /// The page took all back up to the one with this number.
    pub fn took_back(&self, id: &str, number: u64) {
        if let Some(talk) = self.lock().talks.get_mut(id) {
            talk.returned.retain(|returned| returned.number > number);
        }
    }

    /// The user chooses what a Bot runs with, from now on.
    pub fn choose(&self, id: &str, choice: Choice) {
        self.act(id, |talk, ask| {
            let chosen = talk.runs.choose(choice, talk.stage == Stage::On).clone();
            self.write(id, |bot| bot.runs = chosen.clone());
            if talk.stage == Stage::On {
                ask(Ask::Choose(chosen));
            }
            Vec::new()
        });
    }

    /// Changes something of a Bot that was opened, and says whether it was. What its
    /// Claude Code is asked for meanwhile gets there only when it runs.
    fn act(&self, id: &str, change: impl FnOnce(&mut Talk, &dyn Fn(Ask)) -> Vec<Change>) -> bool {
        let mut all = self.lock();
        let All {
            hako_bots,
            talks,
            view,
            ..
        } = &mut *all;
        let Some(talk) = talks.get_mut(id) else {
            return false;
        };
        self.change(view, id, talk, |talk| {
            change(talk, &|what| {
                if let Some((_, ask)) = &hako_bots {
                    ask(request(id, what));
                }
            })
        });
        true
    }

    /// The user answers the question with the ID `question` in the conversation of a Bot
    /// or a worker, unless it was taken back.
    pub fn answer(&self, id: &str, question: &str, answer: &Answer) {
        let mut all = self.lock();
        let All {
            hako_bots: Some((_, ask)),
            talks,
            view,
            ..
        } = &mut *all
        else {
            return;
        };
        if let Some(bot) = bot_of(id) {
            let Some(talk) = talks.get_mut(bot) else {
                return;
            };
            let is_it =
                |asking: &&WorkerAsks| asking.worker == id && asking.question.id == question;
            let Some(asking) = talk.asking.iter().find(is_it) else {
                return;
            };
            let line = asking.question.answer(answer);
            ask(request(id, Ask::Send { line }));
            self.change(view, bot, talk, |talk| talk.answered(id, Some(question)));
            return;
        }
        let Some(talk) = talks.get_mut(id) else {
            return;
        };
        let Some(at) = talk.asks.iter().position(|asks| asks.id == question) else {
            return;
        };
        let line = talk.asks[at].answer(answer);
        ask(request(id, Ask::Send { line }));
        self.change(view, id, talk, |talk| {
            talk.asks.remove(at);
            if *answer == Answer::No {
                talk.news.stop();
            }
            Vec::new()
        });
    }

    /// The items before the one with the ID `before`.
    pub fn earlier(&self, id: &str, before: &str) -> Vec<Item> {
        self.lock().talks.get(id).map_or(Vec::new(), |talk| {
            talk.conversation.items(Some(before), PAGE).to_vec()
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
            .output(step)
            .cloned()
    }

    /// Whether quitting would cut something off.
    pub fn is_any_at_work(&self) -> bool {
        let all = self.lock();
        let is_at_work = |talk: &Talk| {
            talk.workers
                || talk.stage == Stage::Preparing
                || talk.stage == Stage::On && (talk.is_at_work() || talk.background)
                // It is only in here.
                || !talk.waiting.queue().is_empty()
        };
        !all.deleting.is_empty() || all.talks.values().any(is_at_work)
    }

    fn lock(&self) -> MutexGuard<'_, All> {
        self.0.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the conversation with a Bot, unless it was. It takes a moment when it
    /// is long, and nothing waits for it.
    fn read(&self, id: &str) -> io::Result<()> {
        if self.lock().talks.contains_key(id) {
            return Ok(());
        }
        let bot = self.bot(id)?;
        let files: io::Result<Vec<_>> = bot.sessions.iter().map(|id| self.log(id)).collect();
        let mut conversation = Conversation::kept(&files?)?;
        conversation.end_all(&bot.unanswered);
        let mut talk = Talk {
            news: News::new(conversation.words()),
            row: row(&bot),
            sessions: bot.sessions,
            conversation,
            stage: Stage::Off,
            failure: None,
            busy: false,
            background: false,
            workers: false,
            titles: HashMap::new(),
            asking: Vec::new(),
            asks: Vec::new(),
            unanswered: bot.unanswered,
            waiting: Waiting::default(),
            returned: Vec::new(),
            returns: 0,
            runs: Runs {
                chosen: bot.runs,
                ..Runs::default()
            },
            commands: Arc::default(),
        };
        // It can have been read here and there at once, and be at work already.
        let mut all = self.lock();
        if all.deleting.contains_key(id) {
            return Ok(());
        }
        // The user can have given it another name since.
        talk.row.name = self.bot(id)?.name;
        let All { talks, view, .. } = &mut *all;
        if let Entry::Vacant(place) = talks.entry(id.into()) {
            let talk = place.insert(talk);
            self.change(view, id, talk, |_| Vec::new());
        }
        Ok(())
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

    /// Changes something of a Bot, and tells what is different after it.
    fn change(
        &self,
        view: &View,
        id: &str,
        talk: &mut Talk,
        change: impl FnOnce(&mut Talk) -> Vec<Change>,
    ) {
        let (state, row, returns) = (talk.state(), talk.row.clone(), talk.returns);
        let (queue, runs) = (talk.waiting.queue().to_vec(), talk.runs.clone());
        let asking = talk.asking.clone();
        let commands = talk.commands.clone();
        let unanswered = talk.unanswered();
        let changes = change(talk);
        let only_writes = !changes.is_empty()
            && changes
                .iter()
                .all(|change| matches!(change, Change::Writes(_)));
        if view.shows(id) && !changes.is_empty() {
            (self.0.tell)(id, Told::Changed(changes));
        }
        // They come in a great many, and change nothing of the rest.
        if only_writes {
            return;
        }
        if talk.unanswered() != unanswered {
            let unanswered = talk.unanswered();
            self.write(id, |bot| bot.unanswered = unanswered);
        }
        let now = talk.state();
        if view.shows(id) {
            if talk.waiting.queue() != queue {
                (self.0.tell)(id, Told::Queue(talk.waiting.queue().to_vec()));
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
            if talk.asking != asking {
                (self.0.tell)(id, Told::Asking(talk.asking.clone()));
            }
        }
        for returned in &talk.returned {
            if returned.number > returns {
                (self.0.tell)(id, Told::Returned(returned.clone()));
            }
        }

        talk.row.says = match talk.asks.first() {
            Some(asks) => asks.sentence.clone(),
            None => talk.conversation.last_words(),
        };
        talk.row.workers = talk.workers;
        talk.row.at_work = talk.is_at_work() && talk.asks.is_empty();
        let now = talk.now(view.in_front && view.shows(id));
        let came = talk.news.look(now);
        talk.row.unread |= came.is_any();
        for told in talk.notices(&came, row.unread) {
            (self.0.notify)(told);
        }
        if talk.row == row {
            return;
        }
        if talk.row.unread != row.unread {
            let unread = talk.row.unread;
            self.write(id, |bot| bot.unread = unread);
        }
        (self.0.tell)(id, Told::Row(talk.row.clone()));
    }

    fn write(&self, id: &str, change: impl FnOnce(&mut Bot)) {
        if let Err(error) = self.0.bots.change(id, change) {
            log::error!("failed to keep what is known of a Bot: {error}");
        }
    }

    /// Runs the Claude Code of a Bot, unless it runs.
    fn start(&self, id: &str) {
        let mut all = self.lock();
        let All { talks, view, .. } = &mut *all;
        let Some(talk) = talks.get_mut(id) else {
            return;
        };
        if talk.stage != Stage::Off {
            return;
        }
        self.change(view, id, talk, |talk| {
            talk.stage = Stage::Preparing;
            talk.failure = None;
            Vec::new()
        });
        let (talks, id) = (self.clone(), id.to_string());
        thread::spawn(move || {
            let means = &talks.0.means;
            let (program, path) = thread::scope(|scope| {
                let path = scope.spawn(|| (means.path)());
                let program = (means.claude_code)();
                (
                    program,
                    path.join().unwrap_or_else(|_| Err("it panicked".into())),
                )
            });
            // Without the tools that the user installed, there is still the rest.
            let path = path.unwrap_or_else(|error| {
                log::error!("failed to get the PATH of the user: {error}");
                std::env::var("PATH").unwrap_or_default()
            });
            let ready = program.and_then(|program| talks.run(&id, program, path));
            if let Err(error) = ready {
                log::error!("a Bot cannot work: {error}");
                let mut all = talks.lock();
                let All {
                    talks: all, view, ..
                } = &mut *all;
                if let Some(talk) = all.get_mut(&id) {
                    talks.change(view, &id, talk, |talk| talk.off(Some(Failure::NotReady)));
                }
            }
        });
    }

    fn run(&self, id: &str, program: PathBuf, path: String) -> Result<(), String> {
        let mut all = self.lock();
        if all.hako_bots.is_none() {
            all.started += 1;
            let number = all.started;
            let talks = Arc::downgrade(&self.0);
            let hear = move |said| {
                if let Some(inner) = Weak::upgrade(&talks) {
                    Talks(inner).hear(number, said);
                }
            };
            all.hako_bots = Some((number, (self.0.means.hako_bots)(Box::new(hear))?));
        }
        let All {
            hako_bots: Some((_, ask)),
            talks,
            view,
            ..
        } = &mut *all
        else {
            return Ok(());
        };
        let Some(talk) = talks.get_mut(id) else {
            return Ok(());
        };

        // Claude Code cannot go on with one that it has no file of: it ended
        // before it wrote it, or it deleted it.
        let sessions = &mut talk.sessions;
        while let Some(last) = sessions.last() {
            // Not when it cannot tell, or the conversation is lost to the user.
            let file = self.log(last).map_err(|error| error.to_string())?;
            if file.is_some() {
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
        let logs = &self.0.means.logs;
        ask(request(
            id,
            Ask::Start(Start {
                program,
                folder: self.0.bots.folder(id),
                path,
                session,
                arguments: [
                    vec![
                        "--include-partial-messages".into(),
                        "--settings".into(),
                        // Else it can be the one of a git repository above the folder, and
                        // what the Bot remembers mixes with what is the user's.
                        json!({"autoMemoryDirectory": self.kept_of(id).join("memory")}).to_string(),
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
        self.change(view, id, talk, |talk| {
            talk.stage = Stage::On;
            talk.give(&|what| ask(request(id, what)));
            Vec::new()
        });
        Ok(())
    }

    /// Takes in what the Hako Bots with this number says.
    fn hear(&self, number: u64, said: Said) {
        let mut all = self.lock();
        let All {
            hako_bots,
            talks,
            view,
            deleting,
            ..
        } = &mut *all;
        let Some((_, ask)) = hako_bots.as_ref().filter(|(is, _)| *is == number) else {
            return;
        };
        match said {
            Said::Over(_) => {
                *hako_bots = None;
                deleting.values_mut().for_each(deleting::Going::is_over);
                self.0.stopped.notify_all();
                for (id, talk) in talks.iter_mut() {
                    talk.workers = false;
                    self.change(view, id, talk, |talk| {
                        talk.asking.clear();
                        if talk.stage == Stage::On {
                            talk.off(Some(Failure::Ended))
                        } else {
                            Vec::new()
                        }
                    });
                }
            }
            Said::Message(Message { conversation, what })
                if let Some(going) =
                    deleting.get_mut(bot_of(&conversation).unwrap_or(&conversation)) =>
            {
                going.hear(&conversation, what);
                self.0.stopped.notify_all();
            }
            Said::Message(Message {
                conversation: id,
                what: What::Happened(happened),
            }) => {
                if let Some(bot) = bot_of(&id) {
                    let ask = |ask_for| ask(request(&id, ask_for));
                    if let Some(talk) = talks.get_mut(bot) {
                        self.change(view, bot, talk, |talk| {
                            talk.hear_worker(&id, happened, &ask)
                        });
                    }
                    return;
                }
                let Some(talk) = talks.get_mut(&id) else {
                    return;
                };
                self.change(view, &id, talk, |talk| {
                    self.happened(&id, talk, happened.event, &|ask_for| {
                        ask(request(&id, ask_for));
                    })
                });
                // It is all in here now. Not after each line, as an answer comes in
                // a great many.
                if !talk.busy {
                    let through = happened.number;
                    ask(request(&id, Ask::Forget { through }));
                }
            }
            // What was said to one that does not run is said again to the next.
            Said::Message(_) => {}
        }
    }

    fn happened(&self, id: &str, talk: &mut Talk, event: Event, ask: &dyn Fn(Ask)) -> Vec<Change> {
        match event {
            Event::Started => Vec::new(),
            Event::NotStarted(why) => {
                log::error!("the Claude Code of a Bot did not start");
                talk.off(Some(match why {
                    NotStarted::Settings(unread) => Failure::Settings(unread),
                    NotStarted::Other(why) => Failure::NotStarted(why),
                }))
            }
            Event::Ended(ended) => {
                log::info!("the Claude Code of a Bot ended: {}", ended.status);
                talk.off((!ended.asked).then_some(Failure::Ended))
            }
            Event::Output { line } => {
                let mut changes = Vec::new();
                if let Some(commands) = claude::commands(&line) {
                    talk.commands = Arc::new(Commands::new(commands));
                }
                match Says::read(&line) {
                    Some(Says::Is(doing)) => {
                        let idle = doing == Doing::Idle;
                        talk.busy = !idle;
                        if let Some(session) = session(&line) {
                            self.is_in(id, talk, session, idle);
                        }
                    }
                    Some(Says::Background(runs)) => talk.background = runs,
                    Some(Says::Began(said)) => {
                        talk.news.go_on();
                        if let Some(text) = talk.waiting.began(&said) {
                            changes = talk.conversation.say(&text.id, &text.text);
                        }
                    }
                    Some(Says::Asks(id, _)) => match Question::read(id, &line) {
                        Ok(question) => talk.asks.push(question),
                        Err(line) => ask(Ask::Send { line }),
                    },
                    Some(Says::TakesBack(id)) => talk.asks.retain(|asks| asks.id != id),
                    None => match claude::answered(&line) {
                        Some(asked) if asked == INITIALIZED => {
                            talk.runs.models = claude::models(&line);
                        }
                        Some(asked) => {
                            let back = talk.waiting.answered(&asked, &line);
                            changes = talk.get_back(back);
                        }
                        None => {}
                    },
                    _ => {}
                }
                let back = talk.waiting.ended_one(&line);
                changes.extend(talk.get_back(back));
                changes.extend(talk.conversation.take(&line));
                changes
            }
            Event::Workers(workers) => {
                talk.workers = workers.iter().any(|worker| worker.working);
                let title =
                    |worker: &Worker| (format!("{id}/w{}", worker.number), worker.title.clone());
                talk.titles = workers.iter().map(title).collect();
                self.write(id, |bot| bot.workers = workers);
                Vec::new()
            }
            Event::Runs { model, effort } => {
                talk.runs.now = Some(Now { model, effort });
                Vec::new()
            }
            // That is only in the conversations of the workers.
            Event::Said { .. } => Vec::new(),
        }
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
        let sessions = talk.sessions.clone();
        self.write(id, |bot| bot.sessions = sessions);
    }
}

impl Talk {
    /// Takes in what happened to one of its workers. Nothing shows the conversation of
    /// a worker yet, so all that is kept of it is what it waits for. Claude Code keeps
    /// the rest.
    fn hear_worker(&mut self, id: &str, happened: Numbered, ask: &dyn Fn(Ask)) -> Vec<Change> {
        let is_done = match &happened.event {
            Event::Output { line } => match Says::read(line) {
                Some(Says::Asks(question, _)) => {
                    match Question::read(question, line) {
                        // What is to be different in a plan is said to the worker, which
                        // there is no way to do yet.
                        Ok(question) if question.about != About::Plan => {
                            let title = self.titles.get(id).cloned().unwrap_or_default();
                            let worker = id.into();
                            self.asking.insert(
                                0,
                                WorkerAsks {
                                    worker,
                                    title,
                                    wish: words::wish(&question.about),
                                    question,
                                },
                            );
                        }
                        Ok(question) => ask(Ask::Send {
                            line: question.refusal(),
                        }),
                        Err(line) => ask(Ask::Send { line }),
                    }
                    false
                }
                Some(Says::TakesBack(question)) => {
                    self.answered(id, Some(&question));
                    false
                }
                says => says == Some(Says::Is(Doing::Idle)),
            },
            Event::Said { .. } | Event::Started => true,
            Event::Ended(_) | Event::NotStarted(_) => {
                self.answered(id, None);
                true
            }
            Event::Workers(_) | Event::Runs { .. } => true,
        };
        // Not after each line, as an answer comes in a great many.
        if is_done {
            let through = happened.number;
            ask(Ask::Forget { through });
        }
        Vec::new()
    }

    /// The worker does not wait for an answer to this any more, or to anything.
    fn answered(&mut self, worker: &str, question: Option<&str>) -> Vec<Change> {
        let is_it = |asking: &WorkerAsks| {
            asking.worker == worker && question.is_none_or(|id| asking.question.id == id)
        };
        self.asking.retain(|asking| !is_it(asking));
        Vec::new()
    }

    /// Whether there is something for the user to answer.
    fn waits(&self) -> bool {
        !self.asks.is_empty() || !self.asking.is_empty()
    }

    fn state(&self) -> State {
        match (&self.failure, self.stage) {
            (Some(failure), _) => State::Failed(failure.clone()),
            (None, Stage::Preparing) => State::Preparing,
            (None, _) if let Some(question) = self.asks.first() => State::Asks(question.clone()),
            (None, _) if self.is_at_work() => State::Working,
            (None, _) => State::Idle,
        }
    }

    /// Whether it answers, or is about to. It is idle for a moment before it gets
    /// to what was said.
    fn is_at_work(&self) -> bool {
        self.failure.is_none() && (self.busy || self.waiting.is_any_next())
    }

    /// What there is to see of it, by the user when it is `seen`.
    fn now(&self, seen: bool) -> news::Now {
        news::Now {
            seen,
            at_work: self.is_at_work(),
            failed: self.failure.is_some(),
            words: self.conversation.words(),
            asks: self.sentences().map(|(id, _)| id).collect(),
        }
    }

    /// What the notices say of what came, where something was new before or not.
    fn notices(&self, came: &Came, was_unread: bool) -> Vec<notices::Told> {
        let bot = &self.row.id;
        let question = |id: &String| notices::of_question(bot, id);
        let mut told = Vec::new();
        if was_unread && !self.row.unread {
            told.push(self.all_seen(&came.over));
        } else if !came.over.is_empty() {
            let over = came.over.iter().map(question);
            told.push(notices::Told::Over(over.collect()));
        }
        let mut say = |id, body: String| {
            if !body.is_empty() {
                let title = self.row.name.clone();
                told.push(notices::Told::New(Notice { id, title, body }));
            }
        };
        // When it broke off, what it said was not the end of it.
        if came.said > 0 && !came.broke_off {
            say(
                notices::of_words(bot),
                self.conversation.last_line(came.said),
            );
        }
        for (id, sentence) in self.sentences() {
            if came.asks.contains(&id) {
                say(question(&id), sentence);
            }
        }
        told
    }

    /// No notice of it is of use any more, nor of what it asked before.
    fn all_seen(&self, before: &[String]) -> notices::Told {
        let bot = &self.row.id;
        let asks = self.news.asks().iter().chain(before);
        let asks = asks.map(|id| notices::of_question(bot, id));
        let all = iter::once(notices::of_words(bot)).chain(asks);
        notices::Told::Over(all.collect())
    }

    /// What it, and its workers, wait for an answer to: an ID and what it asks.
    fn sentences(&self) -> impl Iterator<Item = (String, String)> {
        let own = self.asks.iter();
        let own = own.map(|asks| (asks.id.clone(), asks.sentence.clone()));
        let workers = self.asking.iter().map(|asking| {
            let id = format!("{}/{}", asking.worker, asking.question.id);
            (id, format!("「{}」{}", asking.title, asking.wish))
        });
        own.chain(workers)
    }

    /// Gives Claude Code what it does not have yet, when there is one.
    fn give(&mut self, ask: &dyn Fn(Ask)) {
        if self.stage == Stage::On {
            for line in self.waiting.give() {
                ask(Ask::Send { line });
            }
        }
    }

    fn get_back(&mut self, back: Back) -> Vec<Change> {
        if let Some(text) = back.text {
            self.returns += 1;
            let number = self.returns;
            self.returned.push(Returned { number, text });
        }
        self.conversation.unsay(&back.shown)
    }

    /// Nothing of it runs any more.
    fn off(&mut self, failure: Option<Failure>) -> Vec<Change> {
        self.stage = Stage::Off;
        self.failure = failure;
        self.busy = false;
        self.background = false;
        self.unanswered = self.unanswered();
        self.asks.clear();
        let back = self.waiting.ended();
        let ended = self.conversation.end_all(&self.unanswered);
        [self.get_back(back), ended].concat()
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
        unread: bot.unread,
        at_work: false,
        workers: false,
    }
}

/// The Bot whose worker has the conversation with this ID.
fn bot_of(id: &str) -> Option<&str> {
    id.split_once('/').map(|(bot, _)| bot)
}

/// What the Bots and their workers have in common. Claude Code asks the user only
/// about what it finds risky.
fn arguments(instructions: String) -> Vec<String> {
    let mut arguments = ["--permission-mode", "auto", "--append-system-prompt"]
        .map(String::from)
        .to_vec();
    arguments.push(instructions);
    arguments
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
    use std::time::{Duration, SystemTime};

    use hako_runner::messages::{Ended, Worker};

    use super::*;
    use crate::bots::conversation::{Outcome, Part, What as Shown};
    use crate::testing::Folder;

    const LIMIT: Duration = Duration::from_secs(30);

    /// Stands in for the window and for Hako Bots.
    struct Outside {
        talks: Talks,
        bots: Bots,
        bot: Bot,
        told: Receiver<Told>,
        notified: Receiver<notices::Told>,
        asked: Receiver<Request>,
        /// Where each Hako Bots says something, the last one last.
        hears: Receiver<Hear>,
        logs: PathBuf,
        folder: Folder,
    }

    fn outside(sessions: &[&str], claude_code: Result<PathBuf, String>) -> Outside {
        outside_that(sessions, move || claude_code.clone())
    }

    fn outside_that(
        sessions: &[&str],
        claude_code: impl Fn() -> Result<PathBuf, String> + Send + Sync + 'static,
    ) -> Outside {
        let folder = Folder::new();
        let bots = Bots::new(folder.path());
        let bot = bots.make("Hako", 0, "").unwrap();
        let sessions = sessions.iter().copied().map(String::from).collect();
        bots.change(&bot.id, |bot| bot.sessions = sessions).unwrap();
        let logs = folder.join("logs");
        fs::create_dir_all(logs.join("-a")).unwrap();

        let (ask, asked) = channel();
        let (add, hears): (Sender<Hear>, _) = channel();
        let add = Mutex::new(add);
        let means = Means {
            claude_code: Box::new(claude_code),
            path: Box::new(|| Ok("/opt/tools:/bin".into())),
            hako_bots: Box::new(move |hear| {
                add.lock().unwrap().send(hear).unwrap();
                let ask = ask.clone();
                Ok(Box::new(move |request: Request| {
                    let _ = ask.send(request);
                }))
            }),
            trash: Box::new({
                let trash = folder.join("trash");
                move |folder| fs::rename(folder, &trash).map_err(|error| error.to_string())
            }),
            logs: logs.clone(),
            worktrees: folder.join("worktrees"),
        };
        let (tell, told) = channel();
        let tell = Mutex::new(tell);
        let (notify, notified) = channel();
        let notify = Mutex::new(notify);
        let talks = Talks::with(
            Bots::new(folder.path()),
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
        assert_eq!(hako.talks.rows().unwrap()[1], made);

        hako.talks.rename(&made.id, "調べもの").unwrap();
        assert_eq!(hako.row().name, "調べもの");
        hako.talks.open(&made.id).unwrap();
        for (name, is) in [("a\nb", "a b"), (" ", "a b")] {
            hako.talks.rename(&made.id, name).unwrap();
            while hako.row().name != is {}
            assert_eq!(hako.talks.rows().unwrap()[1].name, is);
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
        while !hako.row().workers {}

        let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
        let deleting = thread::spawn(move || talks.delete(&id));
        while hako.told() != Told::Gone {}
        assert_eq!(hako.asked(), Ask::Stop);
        assert!(hako.talks.rows().unwrap().is_empty());
        assert!(hako.talks.is_any_at_work() && !hako.say("a"));
        assert!(hako.talks.open(&hako.bot.id).is_err());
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
        assert!(!hako.talks.is_any_at_work());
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
            self.talks.say(&self.bot.id, text, false).unwrap()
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

        /// In the place of an answer to what the Bot asks.
        fn reply(&self, text: &str) -> bool {
            self.talks.say(&self.bot.id, text, true).unwrap()
        }

        /// The next one besides [`Told::Row`].
        fn told(&self) -> Told {
            loop {
                match self.told.recv_timeout(LIMIT).unwrap() {
                    Told::Row(_) => {}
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
            items: vec![],
            writing: String::new(),
            compacting: None,
            state,
            queue: vec![],
            runs: Box::default(),
            asking: vec![],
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
        assert!(hako.talks.is_any_at_work());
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
            assert!(arguments.contains(&"auto".into()));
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
        };
        hako.happens(&hear, Event::Workers(vec![worker.clone()]));
        hako.happens(&hear, ENDED);
        assert!(hako.talks.is_any_at_work());
        named("新");
        hako.say("やあ");
        let start = hako.start();
        has(&start.arguments, "You are \"新\", a Bot in Hako");
        let workers = start.workers.unwrap();
        has(&workers.arguments, "You work for \"新\", another");
        assert_eq!(workers.known, std::slice::from_ref(&worker));

        hako.happens(&hear, ENDED);
        assert!(hako.talks.is_any_at_work());
        hear(Said::Over(hako_runner::Over::UnknownMessage));
        assert!(!hako.talks.is_any_at_work());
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
        assert!(hako.row().unread && hako.say("やあ"));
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
        let ended = Event::Ended(Ended {
            asked: false,
            cut_off: true,
            background: false,
            status: String::new(),
            error: String::new(),
        });
        hako.happens_in(&id(1), &hear, ended);
        assert!(asking().is_empty());
        assert_eq!(next(1), Some(Ask::Forget { through: 1 }));

        // Nobody could say what is to be different.
        asks(1, "q4", "ExitPlanMode", r##"{"plan":"# a"}"##);
        assert!(matches!(next(1), Some(Ask::Send { line }) if line.contains("deny")));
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
        while hako.told() != Told::Now(State::Failed(Failure::Ended)) {}
        hako.say("やあ");
        while hako.told() != Told::Now(State::Failed(Failure::NotReady)) {}
        fs::remove_file(&hako.logs).unwrap();
        fs::rename(&away, &hako.logs).unwrap();
        hako.say("やあ");
        assert_eq!(hako.start().session, Session::Resume("a".into()));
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
        assert!(!hako.talks.is_any_at_work());

        hako.say("まだ");
        hako.start();
        assert_eq!(hako.sent().1, "まだ");
        hear(Said::Over(hako_runner::Over::UnknownMessage));
        while hako.told() != Told::Now(State::Failed(Failure::Ended)) {}
        while hako.told() != Told::Now(State::Failed(Failure::Ended)) {}

        // With a Hako Bots of its own. What the last one still says is nothing.
        hako.say("次");
        hako.start();
        assert_eq!([hako.sent().1, hako.sent().1], ["まだ", "次"]);
        let next = hako.hears.recv().unwrap();
        hako.happens(&hear, ENDED);
        while hako.told() != Told::Now(State::Working) {}
        let settings = vec![Unread {
            file: "settings.json".into(),
            path: "a".into(),
            message: "b".into(),
        }];
        let why = NotStarted::Settings(settings.clone());
        hako.happens(&next, Event::NotStarted(why));
        let failed = State::Failed(Failure::Settings(settings));
        assert_eq!(hako.told(), Told::Now(failed));
    }

    const RUN: &str = "このコマンドの実行を許可しますか？";

    const ENDED: Event = Event::Ended(Ended {
        asked: false,
        cut_off: false,
        background: false,
        status: String::new(),
        error: String::new(),
    });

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

    fn in_queue(told: &Told) -> Vec<&str> {
        let Told::Queue(queue) = told else {
            panic!("{told:?}");
        };
        queue.iter().map(|text| text.text.as_str()).collect()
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
            queue.iter().map(|text| text.text.clone()).collect()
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
            text: "一\n二".into(),
        };
        assert_eq!(hako.told(), Told::Returned(returned.clone()));
        assert_eq!(hako.talks.returned()[&hako.bot.id], [returned]);
        hako.talks.took_back(&hako.bot.id, 1);
        assert!(hako.talks.returned().is_empty());
        hako.state(&hear, "idle", "s");
        assert!(!hako.talks.is_any_at_work());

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
        assert!(matches!(hako.told(), Told::Returned(back) if back.text == "やあ"));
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
        assert!(matches!(hako.told(), Told::Returned(back) if back.text == "一"));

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
        hako.happens(&hear, ENDED);
        assert_eq!(hako.told(), Told::Now(State::Failed(Failure::Ended)));
        // An update would lose it.
        assert!(hako.talks.is_any_at_work());
        hako.open();
        hako.start();
        while hako.told() != Told::Now(State::Idle) {}
        assert_eq!(hako.queue(), ["一", "二"]);
        assert!(!hako.talks.rows().unwrap()[0].at_work);

        hako.talks.read_now(&hako.bot.id).unwrap();
        assert_eq!([hako.sent().1, hako.sent().1], ["一", "二"]);
        assert_eq!(hako.told(), Told::Now(State::Working));

        hako.happens(&hear, ENDED);
        assert!(hako.say("三"));
        hako.start();
        let sent = [hako.sent().1, hako.sent().1, hako.sent().1];
        assert_eq!(sent, ["一", "二", "三"]);

        // Claude Code is not asked for what it does not have.
        hako.happens(&hear, ENDED);
        hako.open();
        hako.start();
        let queue = hako.talks.lock().talks[&hako.bot.id]
            .waiting
            .queue()
            .to_vec();
        for (text, back) in [(&queue[0], true), (&queue[1], false)] {
            hako.talks.take_out(&hako.bot.id, &text.id, back).unwrap();
        }
        while hako.queue() != ["三"] {}
        let returned = hako.talks.returned().remove(&hako.bot.id).unwrap();
        assert!(matches!(&returned[..], [back] if back.text == "一"));
        assert!(hako.asked.try_recv().is_err());
    }

    #[test]
    fn a_stop_while_claude_code_is_on_its_way_gives_all_back() {
        let (go, wait) = channel::<()>();
        let wait = Mutex::new(wait);
        let hako = outside_that(&[], move || {
            let _ = wait.lock().unwrap().recv();
            Ok("/claude".into())
        });
        hako.open();
        assert!(hako.say("やあ") && hako.say("一"));
        hako.talks.stop(&hako.bot.id).unwrap();
        assert!(
            matches!(&hako.talks.returned()[&hako.bot.id][..], [back] if back.text == "やあ\n一")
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
    fn says_so_when_there_is_no_claude_code_and_tries_again() {
        let hako = outside(&[], Err("offline".into()));
        hako.open();
        let failed = Told::Now(State::Failed(Failure::NotReady));
        while hako.told() != failed {}
        assert!(!hako.talks.is_any_at_work());
        assert!(hako.say("やあ"));
        assert!(matches!(hako.told(), Told::Changed(_)));
        assert_eq!(hako.told(), Told::Now(State::Preparing));
        assert_eq!(hako.told(), failed);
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
        assert!(row().unread && hako.talks.is_any_at_work());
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
        assert!(!row().unread);
        hako.talks.close();
        assert!(row().unread);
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
        hako.happens(
            &hear,
            Event::Ended(Ended {
                status: String::new(),
                asked: false,
                cut_off: true,
                background: false,
                error: String::new(),
            }),
        );
        while hako.told() != Told::Now(State::Failed(Failure::Ended)) {}
        assert_eq!(row().says, "a");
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
            hako.talks.lock().talks[&hako.bot.id]
                .conversation
                .items(None, 9)
                .to_vec()
        };
        assert_eq!(outcomes(&all(&hako)), expected);

        // Hako can quit at any time.
        hako.log("a", &(log + "\n"));
        hako.talks.lock().talks.clear();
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
    fn has_one_bot_at_first() {
        let folder = Folder::new();
        let talks = Talks::new(
            folder.path(),
            folder.path(),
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
            ("it asks", Some(RUN), &[begins, asks]),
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
                Some(RUN),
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
                Some(""),
                &[begins, |_, hear| {
                    hear(Said::Over(hako_runner::Over::UnknownMessage))
                }],
            ),
            ("it broke off", Some(""), &[begins, says, ends]),
            (
                "it could not go on, which is not shown",
                Some("調べました"),
                &[
                    begins,
                    says,
                    |hako, hear| hako.line(hear, &trouble("server_error")),
                    is_done,
                ],
            ),
            (
                "the plan is used up",
                Some("Claude のプランの上限に達しました。"),
                &[
                    begins,
                    says,
                    |hako, hear| hako.line(hear, &trouble("usage_limit_reached")),
                    is_done,
                ],
            ),
            (
                "it broke off while it waited for an answer",
                Some(""),
                &[begins, asks, SEEN, ends],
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
            let is_new = hako.talks.rows().unwrap()[0].unread;
            assert_eq!(is_new, expected.is_some(), "{what}");
            let said = expected.filter(|text| !text.is_empty());
            assert_eq!(hako.notices(), Vec::from_iter(said), "{what}");
        }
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
        let worker = worker_of(&hako);
        let worker_asks = |id: &str| {
            let line = asks_to_run(id, "ls");
            hako.happens_in(&worker, &hear, Event::Output { line });
        };
        let command = "このコマンドの実行を許可しますか？";
        let of_worker = "「」のワーカーがコマンドの実行の許可を求めています";

        hako.state(&hear, "running", "a");
        hako.line(&hear, &answer("2", "調べます"));
        assert!(hako.notices().is_empty());
        asks("q", "ls");
        worker_asks("q");
        worker_asks("r");
        assert_eq!(hako.notices(), [command, of_worker, of_worker]);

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

        // The user looks, and all of them go.
        hako.talks.in_front(true);
        let ids = vec![
            notices::of_words(&hako.bot.id),
            notices::of_question(&hako.bot.id, &format!("{worker}/r")),
        ];
        assert_eq!(hako.notified.try_recv(), Ok(notices::Told::Over(ids)));
        hako.talks.in_front(true);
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
            |_, told| panic!("{told:?}"),
            |told| panic!("{told:?}"),
        );
        assert!(talks.open("none").is_err());
        assert!(!talks.say("none", "やあ", false).unwrap());
        assert_eq!(talks.output("none", "1"), None);
    }
}
