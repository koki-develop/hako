//! The workers of a Bot: what it has them do, and how it hears of them. It knows
//! nothing of how a Bot asks for something, which is in `mcp.rs`.
//!
//! A Bot does not wait for its workers. What a worker said last is kept here
//! until the Bot is done with what it is at, and then has it answer again. It
//! comes earlier only with the answer of a tool, or with what the user says. By
//! itself it would go with whatever the user takes back when they stop the Bot.
//!
//! A question of a worker is for the user, and the Bot cannot answer it. It does
//! not have the Bot answer, and only comes along with something else, while it
//! still waits.

use std::fmt::Write;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{env, mem, thread};

use serde_json::Value;

use crate::Input;
use crate::claude::{self, Answered, Says, State, Wrote};
use crate::conversation::{Conversation, News};
use crate::conversations::Conversations;
use crate::hooks::{Held, Hooks};
use crate::keep;
use crate::mcp::{self, Asks, Task, Tool};
use crate::messages::{
    Choice, Ended, Event, NotStarted, OfBots, Session, Start, What, Worker, Workers,
};
use crate::reports::{
    self, CUT_OFF, DONE, FAILED, GOES_ON, HALTED, NOT_ALLOWED, NOT_STARTED, REFUSED, STOPPED,
};
use crate::worktree;

/// What a worker does without. The first two would have it go on by itself later,
/// which nobody can see, and which is lost when Hako quits. It asks in its last
/// answer instead of with the third, as the Bot is to hear of it.
const NOT_FOR_WORKERS: &str = "ScheduleWakeup,CronCreate,AskUserQuestion";

/// How much may go with the answer of a tool, in characters. Claude Code cuts the
/// answer when it is too long, at some tens of thousands.
const ROOM: usize = 10_000;

/// How much of a question the Bot is told, in characters. It can be to write a
/// whole file.
const ENOUGH: usize = 300;

pub struct Team {
    bot: String,
    /// How the Bot was started, which its workers are too.
    start: Start,
    arguments: Vec<String>,
    logs: PathBuf,
    worktrees: PathBuf,
    workers: Vec<Hand>,
    /// What was told of them last.
    told: Vec<Worker>,
    /// What the Bot is to hear, in the order it came.
    replies: Vec<Reply>,
    /// What was said to the Bot, until it gets to it.
    letters: Vec<Letter>,
    /// What went with the answers of tools, until the Bot has them.
    attached: Vec<(Call, Vec<Reply>)>,
    /// Workers to start once their folders were looked at.
    tasks: Vec<(Call, Task)>,
    /// The tools that wait for Hako.
    asked: Vec<Call>,
    /// What it has for other Bots, with the question of the tool, until that is taken
    /// ([`crate::between`]).
    to_bots: Vec<(String, mcp::Letter)>,
    /// The ID of the conversation of the Bot. `/clear` makes another one, which
    /// knows nothing of the workers.
    session: String,
    cleared: bool,
    /// Whether the plan of the user is used up, or nobody is signed in. The Bot
    /// is left alone until the user writes to it, or another Bot asks something of it.
    refused: bool,
}

/// A worker, and what is only known while this runs.
struct Hand {
    is: Worker,
    /// Whether it is known where it works.
    placed: bool,
    since: Option<Instant>,
    /// Whether the Bot said something that it has not answered.
    owes: bool,
    /// What it wrote last, until that answer ended.
    wrote: Wrote,
    /// Whether something in its answers was in a form that Hako does not know.
    unknown: bool,
    /// Whether a hook of the user stopped it, or kept something from it that was not the
    /// user's, since the Bot heard of it. All that it did after that does not make it done.
    stopped_short: bool,
    /// How its answers ended, until it is done for now.
    answers: Vec<Answered>,
    hooks: Hooks,
    /// What it waits for the user with, by the ID of the question.
    asks: Vec<(String, String)>,
    /// What the user did not allow since the Bot heard of it.
    not_allowed: Vec<String>,
    /// What the user said to it since the Bot heard of it, and what the Bot said
    /// and it has not got to.
    said: Vec<Words>,
    /// What the Bot said that it got to, until that answer ended: a hook of the user can
    /// still keep it from Claude.
    begun: Vec<Words>,
    /// What it is to hear once it runs. There are words in it when there is anything:
    /// only they have it run.
    waiting: Vec<Waits>,
    /// The tools that wait until it does.
    calls: Vec<Call>,
}

enum Waits {
    Words(Words),
    /// Something else for Claude Code, such as to stop.
    Line(String),
}

/// What was said to a worker.
#[derive(Clone)]
struct Words {
    id: String,
    text: String,
    /// All of it, for Claude Code.
    line: String,
    /// It is of the Bot, or of the user.
    of_bot: bool,
    /// The tool it came with, when that waits for the worker to run.
    call: Option<Call>,
    /// Whether the worker got to it.
    read: bool,
}

struct Reply {
    worker: u64,
    /// The ID of the question that the worker waits with, if this tells of one.
    question: Option<String>,
    text: String,
    /// Whether the Bot is to answer to it, or only to know.
    wakes: bool,
    /// Whether the worker was in the middle of something.
    cut_off: bool,
}

struct Letter {
    id: String,
    replies: Vec<Reply>,
    cleared: bool,
}

/// A tool that the Bot waits for.
#[derive(Clone)]
struct Call {
    /// The ID of the question of Claude Code, and the one in it.
    question: String,
    id: Value,
}

/// What a Bot is told of a worker that it started, after its number.
const STARTED: &str = " was started. Its reply comes to you as a message after your turn.";

/// The number of the worker that was started, by the answer of the tool for it.
pub fn started(answer: &str) -> Option<u64> {
    mcp::number(answer.split_once(STARTED)?.0)
}

/// What a folder is looked at for.
pub enum Look {
    /// The task of the tool with this question.
    Task(String),
    Worker(u64),
}

impl Team {
    pub fn new(bot: &str, start: &Start, workers: &Workers) -> Team {
        let mut team = Team {
            bot: bot.to_string(),
            start: start.clone(),
            arguments: workers.arguments.clone(),
            logs: workers.logs.clone(),
            worktrees: workers.worktrees.clone(),
            workers: workers.known.iter().cloned().map(Hand::known).collect(),
            told: workers.known.clone(),
            replies: Vec::new(),
            letters: Vec::new(),
            attached: Vec::new(),
            tasks: Vec::new(),
            asked: Vec::new(),
            to_bots: Vec::new(),
            session: String::new(),
            cleared: false,
            refused: false,
        };
        // They ran in a Hako Bots that is gone.
        for worker in workers.known.iter().filter(|worker| !worker.stopped) {
            let state = if worker.working || worker.cut_off {
                CUT_OFF
            } else if worker.unread {
                "reply lost"
            } else {
                continue;
            };
            let text = if worker.unread {
                "What it said last could not reach you."
            } else {
                ""
            };
            team.reply(worker.number, state, text, false, false);
        }
        team
    }

    /// The Bot was started, and is to know what it missed before anything else. It is
    /// not to answer to what was there before Hako Bots, as opening Hako would use the
    /// plan of the user. What it is to answer to waits for what the user says, if
    /// anything, which comes with the start.
    pub fn started(&mut self, conversations: &mut Conversations, start: Start) {
        let (Session::New(session) | Session::Resume(session)) = &start.session;
        self.session.clone_from(session);
        // It can be that the last one could not be resumed.
        self.cleared |= matches!(start.session, Session::New(_));
        if let Some(workers) = &start.workers {
            self.arguments.clone_from(&workers.arguments);
            self.logs.clone_from(&workers.logs);
            self.worktrees.clone_from(&workers.worktrees);
        }
        self.start = start;
        if !self.wakes() {
            self.write(conversations, false);
        }
    }

    /// Says something to the Bot, or to a worker, for the user. Whether it can get
    /// there.
    pub fn send(
        &mut self,
        conversations: &mut Conversations,
        worker: Option<u64>,
        line: String,
    ) -> bool {
        let said = claude::said(&line);
        let Some(number) = worker else {
            if said.is_some() {
                self.refused = false;
                // What it does not know yet comes before what the user says. That
                // has it answer, unless it is a command of Claude Code.
                if !claude::words(&line).starts_with('/') && is_open(conversations, &self.bot) {
                    self.write(conversations, false);
                }
            }
            return conversations.send(&self.bot, line);
        };
        let Some(at) = self.position(number) else {
            return false;
        };
        let is = &self.workers[at].is;
        if is.stopped {
            return false;
        }
        let name = self.name(number);
        let Some(id) = said else {
            if let Some(question) = claude::answered(&line) {
                self.forget_question(number, Some(&question));
                let asks = &mut self.workers[at].asks;
                // Answered once, as it is by the conversation too.
                if let Some(asked) = asks.iter().position(|(id, _)| *id == question) {
                    let (_, what) = asks.remove(asked);
                    if claude::refuses(&line) {
                        self.workers[at].not_allowed.push(what);
                    }
                }
            } else if !is_open(conversations, &name) && !self.workers[at].waiting.is_empty() {
                self.workers[at].waiting.push(Waits::Line(line));
                return true;
            }
            return conversations.send(&name, line);
        };
        let open = is_open(conversations, &name);
        // It is only started when there is a conversation to go on with.
        if !open && !is.begun {
            return false;
        }
        // The Bot is told to ask the user about that first.
        let mut of_letters = self.letters.iter().flat_map(|letter| &letter.replies);
        let is_of = |reply: &Reply| reply.worker == number && reply.cut_off;
        if self.replies.iter().any(is_of) || of_letters.any(is_of) {
            self.reply(number, GOES_ON, "", false, false);
        }
        let words = Words {
            id,
            text: claude::words(&line),
            line,
            of_bot: false,
            call: None,
            read: false,
        };
        if open {
            self.say(conversations, at, words);
        } else {
            self.wake(conversations, at, words);
        }
        true
    }

    /// Has the Bot, or a worker, run with something else from now on. Whether it does
    /// or will.
    pub fn choose(
        &mut self,
        conversations: &mut Conversations,
        worker: Option<u64>,
        choice: Choice,
    ) -> bool {
        let Some(number) = worker else {
            return conversations.choose(&self.bot, choice);
        };
        let Some(at) = self.position(number) else {
            return false;
        };
        let name = self.name(number);
        let is = &mut self.workers[at].is;
        if is.stopped || !(is.begun || is_open(conversations, &name)) {
            return false;
        }
        is.chosen = choice.clone();
        conversations.choose(&name, choice);
        true
    }

    /// Says something to a worker that runs.
    fn say(&mut self, conversations: &mut Conversations, at: usize, words: Words) {
        let hand = &mut self.workers[at];
        let name = name(&self.bot, hand.is.number);
        conversations.send(&name, words.line.clone());
        if words.of_bot {
            hand.owes = true;
            let (id, text) = (words.id.clone(), words.text.clone());
            conversations.happened(&name, Event::Said { id, text });
        }
        hand.said.push(words);
    }

    /// Stops all workers, and starts none that were to be.
    pub fn stop(&mut self, conversations: &mut Conversations) {
        self.tasks.clear();
        for at in 0..self.workers.len() {
            self.workers[at].waiting.clear();
            conversations.stop(&self.name(self.workers[at].is.number));
        }
    }

    pub fn hear(&mut self, conversations: &mut Conversations, worker: Option<u64>, news: News) {
        match worker {
            None => self.hear_bot(conversations, news),
            Some(number) => {
                if let Some(at) = self.position(number) {
                    self.hear_worker(conversations, at, news);
                }
            }
        }
    }

    /// Hands on what waits, and tells what changed.
    pub fn settle(&mut self, conversations: &mut Conversations) {
        for at in 0..self.workers.len() {
            let name = self.name(self.workers[at].is.number);
            let conversation = conversations.get(&name);
            if conversation.is_some_and(Conversation::is_free) {
                self.done(at, conversation.is_some_and(Conversation::has_background));
            }
            let hand = &mut self.workers[at];
            hand.is.working = !hand.waiting.is_empty()
                || !hand.calls.is_empty()
                || conversation
                    .is_some_and(|at| at.is_running() && (!at.is_free() || at.has_background()));
        }
        // A question alone can wait, as it may be answered by then.
        let any = self.cleared || self.replies.iter().any(|reply| reply.question.is_none());
        if any && self.is_free(conversations) {
            let wakes = self.wakes();
            self.write(conversations, wakes);
        }

        let missed: Vec<(u64, bool)> = self
            .replies
            .iter()
            .chain(self.letters.iter().flat_map(|letter| &letter.replies))
            .chain(self.attached.iter().flat_map(|(_, replies)| replies))
            .filter(|reply| reply.question.is_none())
            .map(|reply| (reply.worker, reply.cut_off))
            .collect();
        for Hand { is, .. } in &mut self.workers {
            is.cut_off = missed.contains(&(is.number, true));
            is.unread = missed.contains(&(is.number, false));
        }
        self.tell(conversations);
    }

    fn tell(&mut self, conversations: &mut Conversations) {
        if !self.workers.iter().map(|hand| &hand.is).eq(&self.told) {
            self.told = self.workers.iter().map(|hand| hand.is.clone()).collect();
            conversations.happened(&self.bot, Event::Workers(self.told.clone()));
        }
    }

    /// Whether a worker said something that the Bot is to answer to.
    pub fn wakes(&self) -> bool {
        !self.refused && self.replies.iter().any(|reply| reply.wakes)
    }

    fn is_free(&self, conversations: &Conversations) -> bool {
        conversations
            .get(&self.bot)
            .is_some_and(Conversation::is_free)
    }

    fn hear_bot(&mut self, conversations: &mut Conversations, news: News) {
        let says = match news {
            News::Says(says) => says,
            News::Started | News::Runs(_) => return,
            News::Over(_) => {
                self.tasks.clear();
                self.asked.clear();
                for hand in &mut self.workers {
                    hand.drop_waiting(|words| words.of_bot);
                    hand.calls.clear();
                }
                let attached = mem::take(&mut self.attached);
                self.put_back(
                    attached
                        .into_iter()
                        .flat_map(|(_, replies)| replies)
                        .collect(),
                );
                self.take_back_letters(|_| true);
                return;
            }
        };
        match says {
            Says::Began(id) => {
                self.letters.retain(|letter| letter.id != id);
            }
            Says::Dropped(id) => self.take_back_letters(|letter| letter.id == id),
            Says::Has { session, .. } if session != self.session => {
                self.session = session;
                self.cleared = true;
            }
            // The user wants it to be quiet. What comes from now on is new.
            Says::Answered(Answered::Stopped) => {
                self.replies
                    .iter_mut()
                    .for_each(|reply| reply.wakes = false);
            }
            Says::Answered(Answered::Refused(_)) => self.refused = true,
            Says::AsksHako(question, message) => match mcp::read(&message) {
                Asks::Answer(answer) => self.say_answer(conversations, question, &answer),
                Asks::Tool(id, tool) => {
                    let call = Call { question, id };
                    match tool {
                        Ok(tool) => self.tool(conversations, call, tool),
                        Err(why) => self.answer(conversations, call, Err(why)),
                    }
                }
                Asks::TakesBack(id) => {
                    self.say_answer(conversations, question, &mcp::heard());
                    self.give_up(&id);
                }
            },
            Says::GotAnswer(question) => {
                self.attached.retain(|(call, _)| call.question != question);
            }
            _ => {}
        }
    }

    /// The Bot no longer waits for a tool, and drops its answer.
    fn give_up(&mut self, id: &Value) {
        self.tasks.retain(|(call, _)| call.id != *id);
        self.asked.retain(|call| call.id != *id);
        for hand in &mut self.workers {
            hand.drop_waiting(|words| words.call.as_ref().is_some_and(|call| call.id == *id));
            hand.calls.retain(|call| call.id != *id);
        }
        let dropped = self.attached.extract_if(.., |(call, _)| call.id == *id);
        let replies = dropped.flat_map(|(_, replies)| replies).collect();
        self.put_back(replies);
    }

    fn take_back_letters(&mut self, are: impl Fn(&Letter) -> bool) {
        let letters: Vec<Letter> = self.letters.extract_if(.., |letter| are(letter)).collect();
        self.cleared |= letters.iter().any(|letter| letter.cleared);
        self.put_back(
            letters
                .into_iter()
                .flat_map(|letter| letter.replies)
                .collect(),
        );
    }

    /// What the Bot did not get, as it was stopped or ended. It is not to answer
    /// to it by itself any more.
    fn put_back(&mut self, mut replies: Vec<Reply>) {
        replies.iter_mut().for_each(|reply| reply.wakes = false);
        self.replies.splice(0..0, replies);
    }

    /// Says to the Bot what waits for it.
    fn write(&mut self, conversations: &mut Conversations, wakes: bool) {
        let mut text: Vec<String> = Vec::new();
        if mem::take(&mut self.cleared) {
            text.extend(self.roster());
        }
        let cleared = !text.is_empty();
        let replies = mem::take(&mut self.replies);
        text.extend(replies.iter().map(|reply| reply.text.clone()));
        if text.is_empty() {
            return;
        }
        let (id, text) = (uuid(), text.join("\n\n"));
        conversations.send(&self.bot, claude::say(&id, &text, wakes));
        let said = Event::Said {
            id: id.clone(),
            text,
        };
        conversations.happened(&self.bot, said);
        self.letters.push(Letter {
            id,
            replies,
            cleared,
        });
    }

    /// Who there is, for a Bot whose conversation was cleared.
    fn roster(&self) -> Option<String> {
        let workers = self.workers.iter().map(|hand| &hand.is);
        let mut there = workers.filter(|is| !is.stopped).peekable();
        there.peek().is_some().then(|| reports::roster(there))
    }

    fn tool(&mut self, conversations: &mut Conversations, call: Call, tool: Tool) {
        // It asks once more on its way out, and nothing may come of that.
        if !is_open(conversations, &self.bot) {
            return;
        }
        match tool {
            Tool::Start(task) => {
                self.look(
                    conversations,
                    Look::Task(call.question.clone()),
                    vec![task.folder.clone()],
                );
                self.tasks.push((call, task));
            }
            Tool::Message { worker, message } => match self.find(&worker) {
                Ok(at) => self.message(conversations, call, at, &message),
                Err(why) => self.answer(conversations, call, Err(why)),
            },
            Tool::Stop { worker } => {
                let done = self.find(&worker).map(|at| self.end(conversations, at));
                self.answer(conversations, call, done);
            }
            Tool::ListBots {} => self.ask(conversations, call, OfBots::List),
            Tool::CreateBot(bot) => self.ask(conversations, call, OfBots::Create(bot)),
            Tool::UpdateBot(bot) => self.ask(conversations, call, OfBots::Update(bot)),
            Tool::ListSchedules {} => self.ask(conversations, call, OfBots::ListSchedules),
            Tool::CreateSchedule(new) => {
                self.ask(conversations, call, OfBots::CreateSchedule(new));
            }
            Tool::UpdateSchedule(changed) => {
                self.ask(conversations, call, OfBots::UpdateSchedule(changed));
            }
            Tool::DeleteSchedule(which) => {
                self.ask(conversations, call, OfBots::DeleteSchedule(which));
            }
            Tool::MessageBot(letter) => {
                self.to_bots.push((call.question.clone(), letter));
                self.asked.push(call);
            }
        }
    }

    /// Has Hako do something with the Bots.
    fn ask(&mut self, conversations: &mut Conversations, call: Call, what: OfBots) {
        let question = call.question.clone();
        conversations.tell(&self.bot, What::Asks { question, what });
        self.asked.push(call);
    }

    pub fn take_letters(&mut self) -> Vec<(String, mcp::Letter)> {
        mem::take(&mut self.to_bots)
    }

    /// Whether the Bot still waits for the tool with this question.
    pub fn waits_for(&self, question: &str) -> bool {
        self.asked.iter().any(|call| call.question == question)
    }

    /// Whether this has it have another conversation, which knows nothing of the one before.
    pub fn is_cleared_by(&self, news: &News) -> bool {
        matches!(news, News::Says(Says::Has { session, .. }) if *session != self.session)
    }

    pub fn is_refused(&self) -> bool {
        self.refused
    }

    /// The Bot is not left alone any more, until it runs into that again.
    pub fn tries_again(&mut self) {
        self.refused = false;
    }

    /// Whether the Bot will hear of a worker by itself. A command that one left running does
    /// not count.
    pub fn goes_on(&self, conversations: &Conversations) -> bool {
        let is_at_work = |hand: &Hand| {
            let at = conversations.get(&self.name(hand.is.number));
            !hand.waiting.is_empty()
                || !hand.calls.is_empty()
                || at.is_some_and(|at| at.is_running() && !at.is_free())
        };
        self.wakes() || self.workers.iter().any(is_at_work)
    }

    /// Hako did what this question asked for, unless nobody waits for it any more.
    pub fn did(
        &mut self,
        conversations: &mut Conversations,
        question: &str,
        done: Result<String, String>,
        meta: Option<Value>,
    ) {
        let asked = self.asked.iter().position(|call| call.question == question);
        if let Some(at) = asked {
            let call = self.asked.remove(at);
            self.answer_with(conversations, call, done, meta);
        }
    }

    fn message(&mut self, conversations: &mut Conversations, call: Call, at: usize, message: &str) {
        let is = &self.workers[at].is;
        let name = self.name(is.number);
        let conversation = conversations.get(&name);
        let id = uuid();
        let mut words = Words {
            line: claude::say(&id, message, true),
            text: message.to_string(),
            id,
            of_bot: true,
            call: None,
            read: false,
        };
        if !conversation.is_some_and(Conversation::is_open) {
            if is.begun {
                words.call = Some(call);
                self.wake(conversations, at, words);
            } else {
                let why = "It never started. Start another one.".to_string();
                self.answer(conversations, call, Err(why));
            }
            return;
        }
        let when = if conversation.is_some_and(Conversation::has_asked) {
            "It waits for the user to answer a question, and reads this after that."
        } else if conversation.is_some_and(Conversation::is_free) {
            "It reads this now."
        } else {
            "It is at work, and reads this before its next step."
        };
        self.say(conversations, at, words);
        self.answer(conversations, call, Ok(when.to_string()));
    }

    /// Ends a worker for good.
    fn end(&mut self, conversations: &mut Conversations, at: usize) -> String {
        self.workers[at].take_out_held();
        self.forget_question(self.workers[at].is.number, None);
        let hand = &mut self.workers[at];
        hand.is.stopped = true;
        let is = hand.is.clone();
        let name = self.name(is.number);
        let mut text = format!("w{} was stopped.", is.number);
        if conversations
            .get(&name)
            .is_some_and(|at| at.is_running() && !at.is_free())
        {
            text.push_str(" It was in the middle of its work.");
        }
        conversations.stop(&name);
        let _ = write!(text, " Its files are still in {}.", is.works_in.display());
        for log in self.logs_of(&is) {
            let _ = write!(text, "\nAll it did is in {}.", log.display());
        }
        // It hears no more of the worker, and what the user said to that goes with the
        // answer of the tool. What the Bot said itself is of no use now.
        let hand = &mut self.workers[at];
        hand.said
            .extend(hand.waiting.iter().filter_map(|waits| match waits {
                Waits::Words(words) => Some(words.clone()),
                Waits::Line(_) => None,
            }));
        hand.said.retain(|words| !words.of_bot);
        if !hand.said.is_empty() || !hand.not_allowed.is_empty() {
            self.reply(is.number, "stopped", "", false, false);
        }
        text
    }

    /// Has a worker that does not run go on with its conversation, once it is
    /// known that its folder is still there: Claude Code would go on in another
    /// one without a word.
    fn wake(&mut self, conversations: &Conversations, at: usize, words: Words) {
        self.workers[at].waiting.push(Waits::Words(words));
        if self.workers[at].waiting.len() == 1 {
            self.look_again(conversations, at);
        }
    }

    fn look_again(&self, conversations: &Conversations, at: usize) {
        let is = &self.workers[at].is;
        let folders = vec![is.folder.clone(), is.works_in.clone()];
        self.look(conversations, Look::Worker(is.number), folders);
    }

    /// Looks at folders on a thread of its own: macOS may ask the user first
    /// whether Hako Bots may, and others are not to wait for that. What is found is
    /// of the last one.
    fn look(&self, conversations: &Conversations, look: Look, folders: Vec<PathBuf>) {
        let inputs = conversations.inputs.clone();
        let bot = self.bot.clone();
        thread::spawn(move || {
            let found = folders
                .iter()
                .try_fold(false, |_, folder| in_repository(folder));
            let _ = inputs.send(Input::Looked { bot, look, found });
        });
    }

    pub fn looked(
        &mut self,
        conversations: &mut Conversations,
        look: &Look,
        found: Result<bool, String>,
    ) {
        match look {
            Look::Task(question) => {
                // It may have been given up meanwhile.
                let Some(at) = self
                    .tasks
                    .iter()
                    .position(|(call, _)| call.question == *question)
                else {
                    return;
                };
                let (call, task) = self.tasks.remove(at);
                let done = found.map(|git| self.begin(conversations, task, git));
                self.answer(conversations, call, done);
            }
            Look::Worker(number) => {
                if let Some(at) = self.position(*number) {
                    self.go_on(conversations, at, found);
                }
            }
        }
    }

    /// Starts a worker with its task.
    fn begin(&mut self, conversations: &mut Conversations, task: Task, git: bool) -> String {
        let number = self
            .workers
            .iter()
            .map(|hand| hand.is.number)
            .max()
            .unwrap_or(0)
            + 1;
        let session = uuid();
        let mut arguments = Vec::new();
        if apart(&task, git) {
            arguments.extend(["--worktree".into(), uuid()[..8].into()]);
        }
        let start = self.start_of(&task.folder, Session::New(session.clone()), arguments);
        self.workers.push(Hand {
            placed: false,
            ..Hand::known(Worker {
                number,
                title: task.title,
                prompt: task.prompt.clone(),
                works_in: task.folder.clone(),
                folder: task.folder,
                sessions: vec![session],
                worked: 0,
                begun: false,
                working: false,
                cut_off: false,
                unread: false,
                stopped: false,
                chosen: Choice::default(),
                ran_with: Choice::default(),
            })
        });
        let at = self.workers.len() - 1;
        let id = uuid();
        let words = Words {
            line: claude::say(&id, &task.prompt, true),
            text: task.prompt,
            id,
            of_bot: true,
            call: None,
            read: false,
        };
        match conversations.start(&self.name(number), &start) {
            Ok(()) => {
                // Before what is said to it.
                self.workers[at].is.working = true;
                self.tell(conversations);
                self.say(conversations, at, words);
                format!("w{number}{STARTED}")
            }
            // Why goes with it.
            Err(event) => {
                self.workers[at].owes = true;
                self.over(conversations, at, event);
                format!("w{number} did not start.")
            }
        }
    }

    /// Resumes a worker for what it is to hear.
    fn go_on(&mut self, conversations: &mut Conversations, at: usize, found: Result<bool, String>) {
        let is = &self.workers[at].is;
        let name = self.name(is.number);
        // It still stops. This is tried again once it is gone, as two Claude Codes
        // in one conversation would mix it up.
        if self.workers[at].waiting.is_empty() || conversations.is_running(&name) {
            return;
        }
        let refused = if is.stopped {
            Some(NotStarted::Other(format!("w{} was stopped.", is.number)))
        } else if let Err(why) = found {
            let folders = [&is.folder, &is.works_in];
            let is_gone = |folder: &&PathBuf| matches!(folder.try_exists(), Ok(false));
            Some(if folders.iter().any(is_gone) {
                NotStarted::NoFolder(why)
            } else {
                NotStarted::Other(why)
            })
        } else {
            None
        };
        let session = is.sessions.last().cloned().unwrap_or_default();
        let start = Start {
            runs: is.chosen.clone(),
            ..self.start_of(&is.folder, Session::Resume(session), Vec::new())
        };
        let started = match refused {
            Some(why) => {
                conversations.happened(&name, Event::NotStarted(why.clone()));
                Err(reason(why))
            }
            None => conversations.start(&name, &start).map_err(why_over),
        };
        for waits in mem::take(&mut self.workers[at].waiting) {
            let mut words = match waits {
                Waits::Words(words) => words,
                Waits::Line(line) => {
                    conversations.send(&name, line);
                    continue;
                }
            };
            let call = words.call.take();
            match (&started, call) {
                // It is answered once it is known whether the conversation is
                // still there.
                (Ok(()), call) => {
                    self.workers[at].calls.extend(call);
                    self.say(conversations, at, words);
                }
                (Err(why), Some(call)) => self.answer(conversations, call, Err(why.clone())),
                (Err(_), None) => {}
            }
        }
    }

    fn start_of(&self, folder: &Path, session: Session, mut arguments: Vec<String>) -> Start {
        arguments.extend(["--disallowedTools".into(), NOT_FOR_WORKERS.into()]);
        // Not knowing it has the worker not start, and say so.
        let program = env::current_exe().unwrap_or_default();
        let settings = worktree::settings(&program, &self.worktrees);
        arguments.extend(["--settings".into(), settings.to_string()]);
        arguments.extend(self.arguments.iter().cloned());
        Start {
            program: self.start.program.clone(),
            folder: folder.to_path_buf(),
            path: self.start.path.clone(),
            session,
            runs: Choice::default(),
            arguments,
            workers: None,
            keep: None,
        }
    }

    /// Answers a tool, and what waits for the Bot goes with it.
    fn answer(
        &mut self,
        conversations: &mut Conversations,
        call: Call,
        done: Result<String, String>,
    ) {
        self.answer_with(conversations, call, done, None);
    }

    fn answer_with(
        &mut self,
        conversations: &mut Conversations,
        call: Call,
        done: Result<String, String>,
        meta: Option<Value>,
    ) {
        let mut with = Vec::new();
        if done.is_ok() {
            let mut room = ROOM;
            with = self
                .replies
                .extract_if(.., |reply| {
                    let fits = reply.text.chars().count();
                    room.checked_sub(fits).map(|left| room = left).is_some()
                })
                .collect();
        }
        let texts: Vec<_> = with
            .iter()
            .map(|reply: &Reply| reply.text.as_str())
            .collect();
        let answer = mcp::did(&call.id, &done, &texts, meta.as_ref());
        self.say_answer(conversations, call.question.clone(), &answer);
        if !with.is_empty() {
            self.attached.push((call, with));
        }
    }

    fn say_answer(&self, conversations: &mut Conversations, question: String, answer: &Value) {
        if let Some(bot) = conversations.get_mut(&self.bot) {
            bot.answer(question, answer);
        }
    }

    fn hear_worker(&mut self, conversations: &mut Conversations, at: usize, news: News) {
        let held = match &news {
            News::Says(says) => self.workers[at].hooks.take(says),
            _ => None,
        };
        let is_held = held.is_some();
        if let Some(held) = held {
            self.held(at, &held);
        }
        let hand = &mut self.workers[at];
        match news {
            News::Started => {
                for call in mem::take(&mut hand.calls) {
                    let done = "It goes on where it was, and reads this now.".to_string();
                    self.answer(conversations, call, Ok(done));
                }
            }
            News::Over(event) => {
                self.over(conversations, at, event);
                // It was said while it stopped.
                if !self.workers[at].waiting.is_empty() {
                    self.look_again(conversations, at);
                }
            }
            News::Runs(now) => hand.is.ran_with = now,
            News::Says(Says::Is(state)) => hand.is_at_work(state == State::Running),
            News::Says(Says::Has { session, folder }) => {
                // The commands it runs can go to another one later.
                if !mem::replace(&mut hand.placed, true) {
                    hand.is.works_in = folder;
                }
                if hand.is.sessions.last() != Some(&session) {
                    hand.is.sessions.push(session);
                }
            }
            News::Says(Says::Began(id)) => {
                hand.is.begun = true;
                for words in &mut hand.said {
                    words.read |= words.id == id;
                }
                let begun = |words: &mut Words| words.of_bot && words.read;
                hand.begun.extend(hand.said.extract_if(.., begun));
            }
            // The user took it back.
            News::Says(Says::Dropped(id)) => {
                hand.said
                    .retain(|words| words.of_bot || words.read || words.id != id);
            }
            News::Says(Says::Wrote(None, wrote)) => {
                let before = mem::replace(&mut hand.wrote, wrote);
                if before.answer == hand.wrote.answer {
                    let mut texts = vec![before.text, mem::take(&mut hand.wrote.text)];
                    texts.retain(|text| !text.is_empty());
                    hand.wrote.text = texts.join("\n\n");
                    hand.wrote.unknown |= before.unknown;
                    hand.wrote.uses |= before.uses;
                }
            }
            // What it makes way for can come to nothing.
            News::Says(Says::MakesWay) => hand.answers.push(Answered::Stopped),
            News::Says(Says::Answered(answered)) => {
                let wrote = mem::take(&mut hand.wrote);
                hand.begun.clear();
                hand.stopped_short |= answered == Answered::Halted;
                hand.answers.push(match answered {
                    // It has what was held back in it, which can be the user's.
                    Answered::Not(..) if is_held => return,
                    // Claude Code does not have all of what was written then.
                    Answered::Empty(_) | Answered::Done(_) if wrote.unknown && !wrote.uses => {
                        hand.unknown = true;
                        Answered::Done(wrote.text)
                    }
                    Answered::Empty(why) => Answered::Failed(why),
                    answered => answered,
                });
            }
            News::Says(Says::Asks(id, what)) => {
                let what: String = what.chars().take(ENOUGH).collect();
                hand.asks.push((id.clone(), what.clone()));
                let note = "The user is asked in this conversation.".to_string();
                self.replies.push(Reply {
                    worker: hand.is.number,
                    question: Some(id),
                    text: self.element(at, "waiting for the user", &[note], &what),
                    wakes: false,
                    cut_off: false,
                });
            }
            News::Says(Says::TakesBack(id)) => {
                hand.asks.retain(|(asked, _)| *asked != id);
                let number = hand.is.number;
                self.forget_question(number, Some(&id));
            }
            News::Says(_) => {}
        }
    }

    /// A hook of the user held something back from a worker. The Bot hears nothing of what
    /// the user said to it then, also when Claude has that. Of the rest it hears once the
    /// worker is done.
    fn held(&mut self, at: usize, held: &Held) {
        let hand = &mut self.workers[at];
        let is_it = |words: &mut Words| held.texts.contains(&words.id);
        let of_bot = hand.begun.extract_if(.., is_it).count() > 0;
        let own = hand.said.extract_if(.., is_it).count() > 0;
        // With neither, it was to hear that a command is done.
        hand.stopped_short |= of_bot || !own;
    }

    /// A worker is done for now, and what it said is for the Bot.
    fn done(&mut self, at: usize, background: bool) {
        let hand = &mut self.workers[at];
        let (not, answers): (Vec<_>, Vec<_>) = mem::take(&mut hand.answers)
            .into_iter()
            .partition(|answered| matches!(answered, Answered::Not(..)));
        let mut text = words(&answers);
        let stopped_short = mem::take(&mut hand.stopped_short);
        let (state, wakes) = match answers.last() {
            Some(Answered::Refused(_)) => (REFUSED, false),
            Some(Answered::Stopped) if !hand.not_allowed.is_empty() => {
                text = mem::take(&mut hand.not_allowed).join("\n");
                (NOT_ALLOWED, true)
            }
            Some(Answered::Stopped) => (STOPPED, false),
            _ if stopped_short => (HALTED, true),
            Some(Answered::Done(_)) => (DONE, true),
            Some(Answered::Failed(_)) => (FAILED, true),
            // The Bot waits for it, and there will be no more: the user took back
            // what the Bot said, or it did not get to the model.
            _ if !hand.owes => return,
            _ if hand.said.iter().any(|words| words.of_bot) => (STOPPED, false),
            _ => {
                text = words(&not);
                (FAILED, true)
            }
        };
        let number = hand.is.number;
        self.reply(number, state, &text, wakes, background);
    }

    /// A worker ended, or did not start.
    fn over(&mut self, conversations: &mut Conversations, at: usize, event: Event) {
        let hand = &mut self.workers[at];
        hand.is_at_work(false);
        let answers = mem::take(&mut hand.answers);
        let calls = mem::take(&mut hand.calls);
        let stopped_short = mem::take(&mut hand.stopped_short);
        hand.asks.clear();
        hand.not_allowed.clear();
        hand.wrote = Wrote::default();
        hand.take_out_held();
        hand.begun.clear();
        let number = hand.is.number;
        self.forget_question(number, None);
        let hand = &mut self.workers[at];
        if hand.is.stopped {
            for call in calls {
                self.answer(conversations, call, Err(format!("w{number} was stopped.")));
            }
            return;
        }
        match event {
            Event::Ended(Ended {
                asked,
                cut_off,
                background,
                status,
                error,
            }) => {
                for call in calls {
                    self.answer(conversations, call, Err("It was stopped.".to_string()));
                }
                if !(cut_off || background || stopped_short || !answers.is_empty()) {
                    return;
                }
                let mut text = words(&answers);
                if !asked {
                    let _ = write!(text, "\n{}", reports::by_itself(&status, &error));
                }
                self.reply(number, CUT_OFF, text.trim(), !asked, false);
            }
            event => {
                let why = why_over(event);
                // The tools tell of it, and the user sees it where they wrote.
                let owes = mem::take(&mut hand.owes) && calls.is_empty();
                hand.said.retain(|words| words.read);
                for call in calls {
                    let why = format!("It did not go on. {why}\nStart another one instead.");
                    self.answer(conversations, call, Err(why));
                }
                if owes {
                    self.reply(number, NOT_STARTED, &why, true, false);
                }
            }
        }
    }

    /// Keeps something of a worker for the Bot, with what goes with it.
    fn reply(&mut self, number: u64, state: &str, text: &str, wakes: bool, background: bool) {
        let Some(at) = self.position(number) else {
            return;
        };
        let hand = &mut self.workers[at];
        let mut notes = Vec::new();
        if [CUT_OFF, REFUSED].contains(&state) {
            notes.push("Ask the user before it goes on.".to_string());
        }
        if state == HALTED {
            notes.push("It may not have done all that you said to it.".to_string());
        }
        // It went on with something else that was said to it.
        for what in hand.not_allowed.drain(..) {
            notes.push(format!("The user did not allow this: {what}"));
        }
        if mem::take(&mut hand.unknown) {
            notes.push("A part of its answer was in a form that Hako cannot read.".to_string());
        }
        if background {
            notes.push("A command it started still runs.".to_string());
        }
        for words in hand.said.drain(..) {
            notes.push(if words.of_bot {
                format!("It did not read this of yours: {}", words.text)
            } else {
                format!("The user wrote to it: {}", words.text)
            });
        }
        hand.owes = false;
        self.replies.push(Reply {
            worker: number,
            question: None,
            text: self.element(at, state, &notes, text),
            wakes,
            cut_off: state == CUT_OFF,
        });
    }

    /// What a Bot is told of a worker.
    fn element(&self, at: usize, state: &str, notes: &[String], text: &str) -> String {
        let is = &self.workers[at].is;
        reports::write(is, state, &self.logs_of(is), notes, text)
    }

    /// A question of a worker was answered or taken back, or all of them.
    fn forget_question(&mut self, number: u64, question: Option<&str>) {
        let stays = |reply: &Reply| {
            reply.worker != number
                || match (&reply.question, question) {
                    (Some(waits), Some(question)) => waits != question,
                    (waits, _) => waits.is_none(),
                }
        };
        self.replies.retain(stays);
        for letter in &mut self.letters {
            letter.replies.retain(stays);
        }
        for (_, replies) in &mut self.attached {
            replies.retain(stays);
        }
    }

    /// The files that Claude Code keeps the conversations of a worker in. They
    /// are looked for: the name of the folder of each is its own business.
    fn logs_of(&self, worker: &Worker) -> Vec<PathBuf> {
        worker
            .sessions
            .iter()
            .filter_map(|session| keep::find(&self.logs, session).ok().flatten())
            .collect()
    }

    /// The worker that the Bot means, unless it is done with it.
    fn find(&self, worker: &str) -> Result<usize, String> {
        match mcp::number(worker).and_then(|number| self.position(number)) {
            Some(at) if !self.workers[at].is.stopped => Ok(at),
            found => {
                let mut why = match found {
                    Some(_) => format!("{worker} was stopped."),
                    None => format!("There is no {worker}."),
                };
                why.push_str(" You have these:");
                let mut any = false;
                for Hand { is, .. } in self.workers.iter().filter(|hand| !hand.is.stopped) {
                    any = true;
                    let _ = write!(why, " w{} \"{}\"", is.number, is.title);
                }
                if !any {
                    why.push_str(" none.");
                }
                Err(why)
            }
        }
    }

    fn position(&self, number: u64) -> Option<usize> {
        self.workers
            .iter()
            .position(|hand| hand.is.number == number)
    }

    fn name(&self, number: u64) -> String {
        name(&self.bot, number)
    }
}

impl Hand {
    /// It ends, and what a hook of the user just held back goes back to the user.
    fn take_out_held(&mut self) {
        if let Some(held) = self.hooks.end() {
            self.said.retain(|words| !held.texts.contains(&words.id));
        }
    }

    fn known(worker: Worker) -> Hand {
        Hand {
            is: Worker {
                working: false,
                ..worker
            },
            placed: true,
            since: None,
            owes: false,
            wrote: Wrote::default(),
            unknown: false,
            stopped_short: false,
            answers: Vec::new(),
            hooks: Hooks::default(),
            asks: Vec::new(),
            not_allowed: Vec::new(),
            said: Vec::new(),
            begun: Vec::new(),
            waiting: Vec::new(),
            calls: Vec::new(),
        }
    }

    fn drop_waiting(&mut self, are: impl Fn(&Words) -> bool) {
        self.waiting
            .retain(|waits| !matches!(waits, Waits::Words(words) if are(words)));
        if !self
            .waiting
            .iter()
            .any(|waits| matches!(waits, Waits::Words(_)))
        {
            self.waiting.clear();
        }
    }

    fn is_at_work(&mut self, at_work: bool) {
        if at_work {
            self.since.get_or_insert_with(Instant::now);
        } else if let Some(since) = self.since.take() {
            self.is.worked += u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX);
        }
    }
}

/// Whether what is sent there is taken.
fn is_open(conversations: &Conversations, name: &str) -> bool {
    conversations.get(name).is_some_and(Conversation::is_open)
}

fn name(bot: &str, number: u64) -> String {
    format!("{bot}/w{number}")
}

/// Whether a worker gets a folder apart from the one it was given, so that two
/// workers do not write over each other, nor over the user.
fn apart(task: &Task, git: bool) -> bool {
    git && !task.in_place
}

/// Whether a folder is in a git repository, or why it cannot be worked in.
fn in_repository(folder: &Path) -> Result<bool, String> {
    if !folder.is_absolute() {
        return Err(format!("{} is not an absolute path.", folder.display()));
    }
    let real = fs::read_dir(folder)
        .and_then(|_| folder.canonicalize())
        .map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(real.ancestors().any(|at| at.join(".git").exists()))
}

/// All that a worker said in its answers.
fn words(answers: &[Answered]) -> String {
    answers
        .iter()
        .filter_map(|answered| match answered {
            Answered::Done(text)
            | Answered::Failed(text)
            | Answered::Empty(text)
            | Answered::Refused(text)
            | Answered::Not(text, _) => Some(text.trim()),
            Answered::Stopped | Answered::Halted => None,
        })
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Why a worker did not start.
fn why_over(event: Event) -> String {
    match event {
        Event::NotStarted(why) => reason(why),
        _ => String::new(),
    }
}

fn reason(why: NotStarted) -> String {
    match why {
        NotStarted::Other(why) => why,
        NotStarted::NoFolder(why) => {
            format!("It cannot go on, as its folder is gone. {why}\nStart another one instead.")
        }
        NotStarted::Settings(unread) => {
            let mut text = String::from("Claude Code cannot read its settings:");
            for setting in unread {
                let _ = write!(
                    text,
                    "\n{} {}: {}",
                    setting.file, setting.path, setting.message
                );
            }
            text
        }
    }
}

/// A random UUID, which Claude Code wants for what is said and for each
/// conversation.
pub fn uuid() -> String {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut bytes))
        .expect("every Mac has it");
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex = bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}
