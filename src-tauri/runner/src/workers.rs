//! The workers of a Bot: what it has them do, and how it hears of them. It knows
//! nothing of how a Bot asks for something, which is in `mcp.rs`.
//!
//! A Bot does not wait for its workers. What a worker said last is kept here
//! until the Bot is done with what it is at, and then has it answer again. It is
//! not said to it earlier, as it would go with whatever the user takes back when
//! they stop the Bot.
//!
//! A question of a worker is for the user, and the Bot cannot answer it. It only
//! hears of one that still waits once the user writes to it.

use std::fmt::Write;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{mem, thread};

use serde_json::Value;

use crate::Input;
use crate::claude::{self, Answered, Says, State};
use crate::conversation::{Conversation, News};
use crate::conversations::Conversations;
use crate::mcp::{self, Asks, Task, Tool};
use crate::messages::{Ended, Event, NotStarted, Session, Start, Worker, Workers};

/// What a worker does without. The first two would have it go on by itself later,
/// which nobody can see, and which is lost when Hako updates. It asks in its last
/// answer instead of with the third, as the Bot is to hear of it.
const NOT_FOR_WORKERS: &str = "ScheduleWakeup,CronCreate,AskUserQuestion";

/// How a worker is that was in the middle of its work, or ran into what the Bot
/// would run into too. Neither goes on before the user says so.
const CUT_OFF: &str = "cut off";
const REFUSED: &str = "usage limit or signed out";

/// How much may go with the answer of a tool, in characters. Claude Code puts a
/// longer answer in a file.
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
    workers: Vec<Hand>,
    /// What was told of them last.
    told: Vec<Worker>,
    /// What the Bot is to hear, in the order it came.
    replies: Vec<Reply>,
    /// What was said to the Bot, until it gets to it.
    letter: Option<Letter>,
    /// What went with the answers of tools, until the Bot has them.
    attached: Vec<(Call, Vec<Reply>)>,
    /// Workers to start once their folders were looked at.
    tasks: Vec<(Call, Task)>,
    /// The ID of the conversation of the Bot. `/clear` makes another one, which
    /// knows nothing of the workers.
    session: String,
    cleared: bool,
    /// Whether the plan of the user is used up, or nobody is signed in. The Bot
    /// is left alone until the user writes to it.
    refused: bool,
}

/// A worker, and what is only known while this runs.
struct Hand {
    is: Worker,
    /// Whether it is known where it works.
    placed: bool,
    since: Option<Instant>,
    /// How its answers ended, until it is done for now.
    answers: Vec<Answered>,
    /// What the user said to it, and what the Bot said and it has not got to.
    from_user: Vec<String>,
    from_bot: Vec<(String, String)>,
    /// What it is to hear once it runs.
    waiting: Vec<(Option<Call>, String)>,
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
            workers: workers.known.iter().cloned().map(Hand::known).collect(),
            told: workers.known.clone(),
            replies: Vec::new(),
            letter: None,
            attached: Vec::new(),
            tasks: Vec::new(),
            session: String::new(),
            cleared: false,
            refused: false,
        };
        // They ran in a Hako Bots that is gone.
        for worker in &workers.known {
            let (state, text) = if worker.working || worker.cut_off {
                (CUT_OFF, "It was in the middle of its work.")
            } else if worker.unread {
                (
                    "reply lost",
                    "It was done, but its reply could not reach you.",
                )
            } else {
                continue;
            };
            team.reply(worker.number, state, text, false, false);
        }
        team
    }

    /// The Bot was started, and is to know what it missed before anything else.
    /// It is not to answer to that: opening Hako would use the plan of the user.
    pub fn started(&mut self, conversations: &mut Conversations, start: Start) {
        let (Session::New(session) | Session::Resume(session)) = &start.session;
        self.session.clone_from(session);
        if let Some(workers) = &start.workers {
            self.arguments.clone_from(&workers.arguments);
            self.logs.clone_from(&workers.logs);
        }
        self.start = start;
        self.refused = false;
        self.write(conversations, false);
    }

    /// Says something to the Bot, or to a worker, for the user. Whether it can get
    /// there.
    pub fn send(
        &mut self,
        conversations: &mut Conversations,
        worker: Option<u64>,
        line: String,
    ) -> bool {
        let said = claude::said(&line).is_some();
        let Some(number) = worker else {
            self.refused &= !said;
            if said && self.is_free(conversations) {
                self.write(conversations, false);
            }
            return conversations.send(&self.bot, line);
        };
        let name = self.name(number);
        let Some(at) = self.position(number) else {
            return false;
        };
        let hand = &mut self.workers[at];
        if hand.is.stopped {
            return false;
        }
        let words = said.then(|| claude::words(&line));
        let answered = claude::answered(&line);
        if !conversations.send(&name, line.clone()) {
            // Only what is said is worth a start, and only when there is a
            // conversation to go on with.
            if !said || !hand.is.begun {
                return false;
            }
            self.wake(conversations, at, None, line);
        }
        self.workers[at].from_user.extend(words);
        if let Some(question) = answered {
            self.forget_question(number, Some(&question));
        }
        true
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
                    self.hear_worker(at, news);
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
                || conversation
                    .is_some_and(|at| at.is_running() && (!at.is_free() || at.has_background()));
        }
        // A question alone can wait, as it may be answered by then.
        let any = self.cleared || self.replies.iter().any(|reply| reply.question.is_none());
        if any && self.is_free(conversations) {
            let wakes = !self.refused && self.replies.iter().any(|reply| reply.wakes);
            self.write(conversations, wakes);
        }

        let missed: Vec<(u64, bool)> = self
            .replies
            .iter()
            .chain(self.letter.iter().flat_map(|letter| &letter.replies))
            .chain(self.attached.iter().flat_map(|(_, replies)| replies))
            .filter(|reply| reply.question.is_none())
            .map(|reply| (reply.worker, reply.cut_off))
            .collect();
        for Hand { is, .. } in &mut self.workers {
            is.cut_off = missed.contains(&(is.number, true));
            is.unread = missed.contains(&(is.number, false));
        }
        if !self.workers.iter().map(|hand| &hand.is).eq(&self.told) {
            self.told = self.workers.iter().map(|hand| hand.is.clone()).collect();
            conversations.happened(&self.bot, Event::Workers(self.told.clone()));
        }
    }

    fn is_free(&self, conversations: &Conversations) -> bool {
        conversations
            .get(&self.bot)
            .is_some_and(Conversation::is_free)
    }

    fn hear_bot(&mut self, conversations: &mut Conversations, news: News) {
        let says = match news {
            News::Says(says) => says,
            News::Over(_) => {
                self.tasks.clear();
                for hand in &mut self.workers {
                    hand.waiting.retain(|(call, _)| call.is_none());
                }
                let attached = mem::take(&mut self.attached);
                self.put_back(
                    attached
                        .into_iter()
                        .flat_map(|(_, replies)| replies)
                        .collect(),
                );
                self.take_back_letter();
                return;
            }
        };
        match says {
            Says::Began(id) => {
                self.letter.take_if(|letter| letter.id == id);
            }
            Says::Dropped(id) => {
                if self.letter.as_ref().is_some_and(|letter| letter.id == id) {
                    self.take_back_letter();
                }
            }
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
        for hand in &mut self.workers {
            hand.waiting
                .retain(|(call, _)| call.as_ref().is_none_or(|call| call.id != *id));
        }
        let dropped = self.attached.extract_if(.., |(call, _)| call.id == *id);
        let replies = dropped.flat_map(|(_, replies)| replies).collect();
        self.put_back(replies);
    }

    fn take_back_letter(&mut self) {
        if let Some(letter) = self.letter.take() {
            self.cleared |= letter.cleared;
            self.put_back(letter.replies);
        }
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
        let id = uuid();
        conversations.send(&self.bot, claude::say(&id, &text.join("\n\n"), wakes));
        self.letter = Some(Letter {
            id,
            replies,
            cleared,
        });
    }

    /// Who there is, for a Bot whose conversation was cleared.
    fn roster(&self) -> Option<String> {
        let mut text = String::from(
            "<workers>\nThe user cleared the conversation. You still have these workers:\n",
        );
        let mut any = false;
        for Hand { is, .. } in self.workers.iter().filter(|hand| !hand.is.stopped) {
            any = true;
            let _ = write!(
                text,
                "\nw{} \"{}\", in {}, {}. You had it do this:\n{}\n",
                is.number,
                is.title,
                is.works_in.display(),
                if is.working {
                    "at work"
                } else {
                    "done for now"
                },
                inside(&is.prompt),
            );
        }
        text.push_str("</workers>");
        any.then_some(text)
    }

    fn tool(&mut self, conversations: &mut Conversations, call: Call, tool: Tool) {
        // It asks once more on its way out, and nothing may come of that.
        if !conversations
            .get(&self.bot)
            .is_some_and(Conversation::is_open)
        {
            return;
        }
        match tool {
            Tool::Start(task) => {
                self.look(
                    conversations,
                    Look::Task(call.question.clone()),
                    task.folder.clone(),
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
        }
    }

    fn message(&mut self, conversations: &mut Conversations, call: Call, at: usize, message: &str) {
        let hand = &mut self.workers[at];
        let name = name(&self.bot, hand.is.number);
        let conversation = conversations.get(&name);
        let runs = conversation.is_some_and(Conversation::is_running);
        if !runs && !hand.is.begun {
            let why = "It never started. Start another one.".to_string();
            return self.answer(conversations, call, Err(why));
        }
        let when = if !runs {
            None
        } else if conversation.is_some_and(Conversation::has_asked) {
            Some("It waits for the user to answer a question, and reads this after that.")
        } else if conversation.is_some_and(Conversation::is_free) {
            Some("It reads this now.")
        } else {
            Some("It is at work, and reads this before its next step.")
        };
        let id = uuid();
        let line = claude::say(&id, message, true);
        hand.from_bot.push((id.clone(), message.to_string()));
        let text = message.to_string();
        conversations.happened(&name, Event::Said { id, text });
        match when {
            Some(when) => {
                conversations.send(&name, line);
                self.answer(conversations, call, Ok(when.to_string()));
            }
            None => self.wake(conversations, at, Some(call), line),
        }
    }

    /// Ends a worker for good.
    fn end(&mut self, conversations: &mut Conversations, at: usize) -> String {
        let hand = &mut self.workers[at];
        hand.is.stopped = true;
        hand.answers.clear();
        hand.from_bot.clear();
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
        text
    }

    /// Has a worker that does not run go on with its conversation, once it is
    /// known that its folder is still there: Claude Code would go on in another
    /// one without a word.
    fn wake(&mut self, conversations: &Conversations, at: usize, call: Option<Call>, line: String) {
        let hand = &mut self.workers[at];
        hand.waiting.push((call, line));
        if hand.waiting.len() == 1 {
            let look = Look::Worker(hand.is.number);
            let folder = hand.is.works_in.clone();
            self.look(conversations, look, folder);
        }
    }

    /// Looks at a folder on a thread of its own: macOS may ask the user first
    /// whether Hako Bots may, and others are not to wait for that.
    fn look(&self, conversations: &Conversations, look: Look, folder: PathBuf) {
        let inputs = conversations.inputs.clone();
        let bot = self.bot.clone();
        thread::spawn(move || {
            let found = in_repository(&folder);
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
            arguments.extend(["--worktree".into(), format!("hako-{}", &uuid()[..8])]);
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
            })
        });
        let at = self.workers.len() - 1;
        let name = self.name(number);
        let id = uuid();
        let line = claude::say(&id, &task.prompt, true);
        let text = task.prompt;
        conversations.happened(&name, Event::Said { id, text });
        match conversations.start(&name, &start) {
            Ok(()) => {
                conversations.send(&name, line);
                format!(
                    "w{number} was started. Its reply comes to you as a message after your turn."
                )
            }
            // Why goes with it.
            Err(event) => {
                self.over(at, event);
                format!("w{number} did not start.")
            }
        }
    }

    /// Resumes a worker for what it is to hear.
    fn go_on(&mut self, conversations: &mut Conversations, at: usize, found: Result<bool, String>) {
        let waiting = mem::take(&mut self.workers[at].waiting);
        if waiting.is_empty() {
            return;
        }
        let name = self.name(self.workers[at].is.number);
        let is = &self.workers[at].is;
        let session = is.sessions.last().cloned().unwrap_or_default();
        let done = match found {
            // Meanwhile, which a Bot can do at the same time.
            _ if is.stopped => Err(format!("w{} was stopped.", is.number)),
            Err(why) => {
                let why = format!("It cannot go on, as its folder is gone. {why}");
                let not_started = Event::NotStarted(NotStarted::Other(why.clone()));
                conversations.happened(&name, not_started);
                self.workers[at].from_bot.clear();
                self.workers[at].from_user.clear();
                Err(why)
            }
            Ok(_) => {
                let start = self.start_of(&is.folder, Session::Resume(session), Vec::new());
                match conversations.start(&name, &start) {
                    Ok(()) => {
                        for (_, line) in &waiting {
                            conversations.send(&name, line.clone());
                        }
                        Ok("It goes on where it was, and reads this now.".to_string())
                    }
                    Err(event) => {
                        self.over(at, event);
                        Ok("It did not start.".to_string())
                    }
                }
            }
        };
        for call in waiting.into_iter().filter_map(|(call, _)| call) {
            self.answer(conversations, call, done.clone());
        }
    }

    fn start_of(&self, folder: &Path, session: Session, mut arguments: Vec<String>) -> Start {
        arguments.extend(["--disallowedTools".into(), NOT_FOR_WORKERS.into()]);
        arguments.extend(self.arguments.iter().cloned());
        Start {
            program: self.start.program.clone(),
            folder: folder.to_path_buf(),
            path: self.start.path.clone(),
            session,
            arguments,
            workers: None,
        }
    }

    /// Answers a tool, and what waits for the Bot goes with it.
    fn answer(
        &mut self,
        conversations: &mut Conversations,
        call: Call,
        mut done: Result<String, String>,
    ) {
        if let Ok(text) = &mut done {
            let mut room = ROOM;
            let with: Vec<Reply> = self
                .replies
                .extract_if(.., |reply| {
                    let fits = reply.text.chars().count();
                    room.checked_sub(fits).map(|left| room = left).is_some()
                })
                .collect();
            for reply in &with {
                text.push_str("\n\n");
                text.push_str(&reply.text);
            }
            if !with.is_empty() {
                self.attached.push((call.clone(), with));
            }
        }
        self.say_answer(conversations, call.question, &mcp::did(&call.id, &done));
    }

    fn say_answer(&self, conversations: &mut Conversations, question: String, answer: &Value) {
        if let Some(bot) = conversations.get_mut(&self.bot) {
            bot.answer(question, answer);
        }
    }

    fn hear_worker(&mut self, at: usize, news: News) {
        let hand = &mut self.workers[at];
        match news {
            News::Over(event) => self.over(at, event),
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
                hand.from_bot.retain(|(said, _)| *said != id);
            }
            News::Says(Says::Answered(answered)) => hand.answers.push(answered),
            News::Says(Says::Asks(id, what)) => {
                let what: String = what.chars().take(ENOUGH).collect();
                self.replies.push(Reply {
                    worker: hand.is.number,
                    question: Some(id),
                    text: self.element(at, "waiting for the user", &[], &what),
                    wakes: false,
                    cut_off: false,
                });
            }
            News::Says(Says::TakesBack(id)) => {
                let number = hand.is.number;
                self.forget_question(number, Some(&id));
            }
            News::Says(_) => {}
        }
    }

    /// A worker is done for now, and what it said is for the Bot.
    fn done(&mut self, at: usize, background: bool) {
        let answers = mem::take(&mut self.workers[at].answers);
        let (state, wakes) = match answers.last() {
            None => return,
            Some(Answered::Done(_)) => ("done", true),
            Some(Answered::Failed(_)) => ("failed", true),
            Some(Answered::Refused(_)) => (REFUSED, false),
            Some(Answered::Stopped) => ("stopped by the user", false),
        };
        let number = self.workers[at].is.number;
        self.reply(number, state, &words(&answers), wakes, background);
    }

    /// A worker ended, or did not start.
    fn over(&mut self, at: usize, event: Event) {
        let hand = &mut self.workers[at];
        hand.is_at_work(false);
        let answers = mem::take(&mut hand.answers);
        let number = hand.is.number;
        // Only the user waits for it, and sees why.
        let for_user = hand.is.begun && hand.from_bot.is_empty();
        let (begun, stopped) = (hand.is.begun, hand.is.stopped);
        self.forget_question(number, None);
        if stopped {
            return;
        }
        match event {
            Event::NotStarted(why) => {
                if !begun {
                    self.workers[at].from_bot.clear();
                }
                self.reply(number, "not started", &reason(why), !for_user, false);
            }
            Event::Ended(Ended {
                asked,
                cut_off,
                background,
                status,
                error,
            }) if cut_off || background || !answers.is_empty() => {
                let mut text = words(&answers);
                if !asked {
                    let _ = write!(text, "\nClaude Code ended by itself: {status}\n{error}");
                }
                self.reply(number, CUT_OFF, text.trim(), !asked, false);
            }
            _ => {}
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
        if background {
            notes.push("A command it started still runs.".to_string());
        }
        for said in hand.from_user.drain(..) {
            notes.push(format!("The user wrote to it: {said}"));
        }
        for (_, said) in hand.from_bot.drain(..) {
            notes.push(format!("It did not read this of yours: {said}"));
        }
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
        let mut whole = format!(
            "<worker id=\"w{}\" title=\"{}\" state=\"{state}\" folder=\"{}\">\n",
            is.number,
            attribute(&is.title),
            attribute(&is.works_in.to_string_lossy()),
        );
        for log in self.logs_of(is) {
            let _ = writeln!(whole, "<log>{}</log>", inside(&log.to_string_lossy()));
        }
        for note in notes {
            let _ = writeln!(whole, "<note>{}</note>", inside(note));
        }
        let _ = write!(whole, "{}\n</worker>", inside(text));
        whole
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
        if let Some(letter) = &mut self.letter {
            letter.replies.retain(stays);
        }
        for (_, replies) in &mut self.attached {
            replies.retain(stays);
        }
    }

    /// The files that Claude Code keeps the conversations of a worker in. They
    /// are looked for: the name of the folder of each is its own business.
    fn logs_of(&self, worker: &Worker) -> Vec<PathBuf> {
        let folders: Vec<PathBuf> = fs::read_dir(&self.logs)
            .into_iter()
            .flatten()
            .flatten()
            .map(|folder| folder.path())
            .collect();
        worker
            .sessions
            .iter()
            .flat_map(|session| {
                folders
                    .iter()
                    .map(move |folder| folder.join(format!("{session}.jsonl")))
            })
            .filter(|log| log.exists())
            .collect()
    }

    /// The worker that the Bot means, unless it is done with it.
    fn find(&self, worker: &str) -> Result<usize, String> {
        let number = worker.trim().trim_start_matches('w').parse().ok();
        match number.and_then(|number| self.position(number)) {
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
    fn known(worker: Worker) -> Hand {
        Hand {
            is: Worker {
                working: false,
                ..worker
            },
            placed: true,
            since: None,
            answers: Vec::new(),
            from_user: Vec::new(),
            from_bot: Vec::new(),
            waiting: Vec::new(),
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
    fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(folder.ancestors().any(|at| at.join(".git").exists()))
}

/// All that a worker said in its answers.
fn words(answers: &[Answered]) -> String {
    answers
        .iter()
        .filter_map(|answered| match answered {
            Answered::Done(text) | Answered::Failed(text) | Answered::Refused(text) => {
                Some(text.trim())
            }
            Answered::Stopped => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn reason(why: NotStarted) -> String {
    match why {
        NotStarted::Other(why) => why,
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

/// Text that cannot end the tag it is in.
fn inside(text: &str) -> String {
    text.replace("</worker", "<\\/worker")
        .replace("</note", "<\\/note")
}

fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('\n', " ")
}

/// A random UUID, which Claude Code wants for what is said and for each
/// conversation.
fn uuid() -> String {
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
