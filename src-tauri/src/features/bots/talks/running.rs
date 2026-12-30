//! Has Claude Code run for the Bots and takes in what it says, from the start of one, with
//! the download and the signing in that it can take, until all of them ended.

use std::path::Path;
use std::sync::{Arc, PoisonError, Weak};
use std::time::Instant;
use std::{io, mem, thread};

use hako_runner::app::Why;
use hako_runner::claude::{self, Answered, Says, State as Doing, session};
use hako_runner::keep;
use hako_runner::messages::{
    Ask, Event, INITIALIZED, Keep, Message, NotStarted, Numbered, OfBots, Session, Start, What,
    Workers,
};
use hako_runner::{Over, Said, settings};
use serde_json::json;

use super::super::asked::Became;
use super::super::commands::Commands;
use super::super::conversation::question::{Answer, Known, Question, Unasked};
use super::super::conversation::{Change, Conversation, said_at};
use super::super::holdup::Holdup;
use super::super::instructions;
use super::super::trouble::Trouble;
use super::bots::NO_BOT;
use super::workers::{self, Hand, bot_of};
use super::{
    All, Asks, GO_ON, Now, PATIENCE, SignIn, Stage, Talk, Talks, deleting, in_order, new_uuid,
    request,
};
use crate::base::ai::No;

impl Talks {
    /// Has the user sign in to Claude in their browser. Nobody tells when they close the
    /// page there, so asked again it opens another one, and the one before is given up.
    pub(super) fn sign_in(&self, id: &str) {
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
    pub(super) fn say_again(&self, id: &str) {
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

    /// Runs the Claude Code of a Bot, unless it runs. With a worker, that of its Bot, as
    /// Hako Bots knows of the worker from then on, and the Bot is to hear of it.
    pub(super) fn start(&self, id: &str) {
        self.start_for(bot_of(id), &[id.into()]);
    }

    /// Does so for these of the Bot at once.
    pub(super) fn start_for(&self, bot: &str, ids: &[String]) {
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
    pub(super) fn hears(&self, all: &mut All) -> (u64, impl Fn(Said) + Send + 'static) {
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
                        settings::with("env", json!({"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1"}))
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
        let due = self.due(id);
        if !due.is_empty() {
            // It can be another Hako Bots than the one that knew of it.
            ask.ask(request(id, Ask::Due(due)));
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
        let is_it = move |(is, _): &(u64, Asks)| *is == number;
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
                what:
                    What::Asks {
                        question,
                        what: OfBots::Message(to),
                    },
            }) => {
                // The one that is to get it may have to be read first.
                all.checking += 1;
                drop(all);
                let talks = self.clone();
                thread::spawn(move || {
                    let names = talks.may_message(&id, &to);
                    let mut all = talks.lock();
                    all.checking -= 1;
                    talks.0.stopped.notify_all();
                    // It can be deleted by now, and Hako Bots was told so before this.
                    let names = names.and_then(|names| {
                        let is_there = all.list.contains_key(&to.bot);
                        is_there.then_some(names).ok_or(NO_BOT.into())
                    });
                    if let Some((_, ask)) = all.hako_bots.as_ref().filter(|bots| is_it(bots)) {
                        ask.ask(request(&id, Ask::MayMessage { question, names }));
                    }
                });
            }
            Said::Message(Message {
                conversation: id,
                what: What::Asks { question, what },
            }) => {
                drop(all);
                let (done, meta) = self.do_for(&id, what);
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
                talk.is_alone();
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
    pub(super) fn ended(&self, all: &mut All) {
        for id in in_order(all) {
            self.change(all, &id, |talk, _| {
                talk.unheard.clear();
                talk.is_alone();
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
        talk.is_some_and(|talk| mem::take(&mut talk.is_needed) || talk.is_to_begin())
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
                    Some(Says::Wrote(_, wrote)) => {
                        talk.failure = None;
                        if wrote.timer.is_some() {
                            talk.timer = wrote.timer;
                        }
                    }
                    Some(Says::Wakes(at)) => {
                        talk.wakes_at = at;
                        // Two that are set at once share the last of the prompts.
                        if self.sets_timer(id, at, talk.timer.clone()) {
                            ask(Ask::Due(self.due(id)));
                        }
                    }
                    Some(Says::Began(said)) => {
                        if let Some(at) = claude::woke(&line) {
                            self.woke(id, at);
                        }
                        talk.stopped = false;
                        talk.is_signed_in = false;
                        self.is_over(id, talk, &said, ask);
                        changes.extend(match talk.waiting.began(&said) {
                            Some(text) => talk.says(&text.id, &text.parts),
                            None => talk.began(&said, said_at(&line)),
                        });
                    }
                    Some(Says::Dropped(said)) => {
                        self.is_over(id, talk, &said, ask);
                        changes.extend(talk.never_began(Some(&said)));
                    }
                    Some(Says::Answered(Answered::Halted)) => {
                        changes.extend(self.halted(id, talk, &line));
                    }
                    Some(Says::Asks(id, _)) => match self.read_question(&talk.id, id, &line) {
                        Ok(question) => talk.asks.push(question),
                        Err(unasked) => {
                            let Unasked { line, what } = *unasked;
                            ask(Ask::Send { line });
                            if let Some((id, what)) = what {
                                changes = talk.became(&id, what);
                            }
                        }
                    },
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
            Event::WithBots { awaits, next } => {
                talk.awaits = awaits;
                talk.is_next = next;
                Vec::new()
            }
            Event::Runs { model, effort } => {
                talk.runs.now = Some(Now { model, effort });
                Vec::new()
            }
            Event::Said { id, text } => talk.told(id, text),
        }
    }

    /// The Bot got to what was said with this ID, or never will.
    fn is_over(&self, id: &str, talk: &Talk, said: &str, ask: &dyn Fn(Ask)) {
        if talk.worker.is_none() && self.is_done_with(id, said) {
            ask(Ask::Due(self.due(id)));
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

    /// What the Bot or worker `of` asks with this ID.
    pub(super) fn read_question(
        &self,
        of: &str,
        id: String,
        line: &str,
    ) -> Result<Question, Box<Unasked>> {
        let known = Known {
            bot: &|id| Some((self.bot(id).ok()?.name, self.0.bots.task(id).ok()?)),
            schedule: &|id| self.schedule(bot_of(of), id),
        };
        Question::read(id, line, &known)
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
