//! What changes in one conversation. Nothing here asks for the lock: the [`Talk`] is given.

use std::collections::HashMap;
use std::mem;
use std::sync::Arc;

use hako_runner::hooks::{self, Hooks};
use hako_runner::messages::{Ask, Choice};

use super::super::asked::{self, Asked, Became, OfServer};
use super::super::conversation::question::Question;
use super::super::conversation::{Change, Conversation, Held, form};
use super::super::picture::Pictures;
use super::super::said::{self, Part};
use super::super::trouble::Trouble;
use super::super::waiting::{Back, Waiting};
use super::workers::Heard;
use super::{Look, Now, Returned, Runs, Stage, State, Talk, Whys};

impl Whys {
    /// Another one each time, also among the workers of a Bot.
    pub(super) fn id(&self, of: &str) -> String {
        format!("{of}/held/{}", self.number)
    }
}

impl Talk {
    /// That was not at work yet.
    pub(super) fn new(id: &str, chosen: Choice) -> Talk {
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
            timer: None,
            left_schedules: false,
            asks: Vec::new(),
            is_taken: false,
            unanswered: Vec::new(),
            unheard: Vec::new(),
            awaits: Vec::new(),
            is_next: false,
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

    pub(super) fn state(&self) -> State {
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

    /// What the file of the Bot has of that ([`super::Bot::unfinished`]).
    pub(super) fn unfinished(&self) -> Option<bool> {
        let knows = self.cut_off && self.failure.is_some();
        self.is_in_the_middle().then_some(knows)
    }

    /// Whether it answers, or is about to. It is idle for a moment before it gets
    /// to what was said.
    pub(super) fn is_at_work(&self) -> bool {
        !self.is_over() && self.failure.is_none() && (self.has_next() || self.is_told())
    }

    /// Whether something runs in its Claude Code, or in one that it was started for.
    pub(super) fn runs_something(&self) -> bool {
        let of_worker = self.worker.as_ref();
        of_worker.is_some_and(|hand| hand.is.working)
            || self.stage == Stage::On && (self.busy || self.background)
    }

    /// Whether it is at something, or gets to what the user said.
    pub(super) fn has_next(&self) -> bool {
        self.busy || self.waiting.is_any_next()
    }

    /// Whether a Claude Code runs for it.
    pub(super) fn is_running(&self) -> bool {
        let of_worker = self.worker.as_ref();
        of_worker.map_or(self.stage == Stage::On, |hand| hand.running)
    }

    /// The user goes on with it, whatever went wrong. A Bot is started for that.
    pub(super) fn try_again(&mut self) {
        if self.stage != Stage::Off {
            self.failure = None;
        }
    }

    /// The user says something in the conversation.
    pub(super) fn says(&mut self, id: &str, parts: &[Part]) -> Vec<Change> {
        let conversation = self.conversation.as_mut();
        conversation.map_or(Vec::new(), |conversation| conversation.say(id, parts))
    }

    /// Whether it waits for the user to sign in to Claude, when this is its conversation.
    pub(super) fn is_signed_out(&self, conversation: Option<&Conversation>) -> bool {
        let trouble = conversation.and_then(Conversation::trouble);
        !self.is_at_work() && trouble.is_some_and(Trouble::is_signed_out)
    }

    /// Whether a new Claude Code is to have what comes next: the user changed what the Bot
    /// goes by, or it waits for them to sign in. Not in the middle of something.
    pub(super) fn is_outdated(&self, look: Option<&Look>) -> bool {
        let goes_by_another =
            look.is_some() && self.goes_by.is_some() && self.goes_by.as_ref() != look;
        goes_by_another && !self.has_next() || self.is_signed_out(self.conversation.as_ref())
    }

    /// Has the Claude Code of one that does nothing stop, for the next one to get what
    /// waits: the user signed in, or changed what it reads when it starts. On macOS, one
    /// that runs goes on for half a minute with what it read of the Keychain last. A
    /// command that it left running would stop with it.
    pub(super) fn make_way(&mut self, ask: &dyn Fn(Ask)) {
        if self.is_running() && !self.background {
            ask(Ask::StopOne);
            self.makes_way = true;
        }
    }

    /// Gives Claude Code what it does not have yet, when there is one.
    pub(super) fn give(&mut self, pictures: &Pictures, ask: &dyn Fn(Ask)) {
        if self.stage == Stage::On && !self.makes_way {
            let content = |parts: &[Part]| said::content(parts, |id| pictures.in_base64(id));
            for line in self.waiting.give(content) {
                ask(Ask::Send { line });
            }
        }
    }

    pub(super) fn get_back(&mut self, back: Back) -> Vec<Change> {
        if let Some(parts) = back.parts {
            self.returns += 1;
            let number = self.returns;
            self.returned.push(Returned { number, parts });
        }
        let conversation = self.conversation.as_mut();
        conversation.map_or(Vec::new(), |conversation| conversation.unsay(&back.shown))
    }

    /// Why hooks held back what is in the box to write in again.
    pub(super) fn whys(&self) -> Option<Vec<String>> {
        self.held.as_ref().map(|held| held.whys.clone())
    }

    /// A hook of the user held something back. They get back what they said, and the
    /// conversation says so of the rest.
    pub(super) fn hold(&mut self, held: hooks::Held) -> Vec<Change> {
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
        // What a Bot heard of its workers and of others has lines of its own.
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

    /// Whether a Bot is to run for what others have for it.
    pub(super) fn is_to_begin(&self) -> bool {
        self.is_next && self.stage == Stage::Off && self.failure.is_none()
    }

    /// Something keeps a Bot from that, and is to be seen to by the user. The others are not
    /// to wait for it until then.
    pub(super) fn is_not_reached(&mut self, ask: &dyn Fn(Ask)) {
        if self.stage == Stage::Off && self.failure.is_some() && mem::take(&mut self.is_next) {
            ask(Ask::NotReached);
        }
    }

    /// Hako Bots is gone, and what the Bots have for each other with it.
    pub(super) fn is_alone(&mut self) {
        self.awaits.clear();
        self.is_next = false;
    }

    /// Nothing of it runs any more, and it is started again first.
    pub(super) fn off(&mut self, failure: Option<Trouble>) -> Vec<Change> {
        self.stage = Stage::Off;
        self.waiting.over();
        self.ended(failure)
    }

    /// The user had it end. They get back what was not read, for when they go on.
    pub(super) fn end_for_now(&mut self) -> Vec<Change> {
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
    pub(super) fn ended(&mut self, failure: Option<Trouble>) -> Vec<Change> {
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
    pub(super) fn did_not_start(&mut self, trouble: Trouble) -> Vec<Change> {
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
    pub(super) fn done_with(&self, line: &str) -> Option<usize> {
        let is_open = |asks: &Question| asks.page().is_some_and(|(_, opened)| opened);
        if !self.asks.iter().any(is_open) {
            return None;
        }
        let done = form::done(line)?;
        let is_it = |asks: &Question| is_open(asks) && asks.is_done(&done);
        self.asks.iter().position(is_it)
    }

    /// Notes down what became of a question, when it was of an MCP server.
    pub(super) fn is_over_with(
        &mut self,
        question: &Question,
        what: Option<OfServer>,
    ) -> Vec<Change> {
        what.map_or(Vec::new(), |what| self.became(&question.id, what))
    }

    pub(super) fn became(&mut self, question: &str, what: OfServer) -> Vec<Change> {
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
    pub(super) fn take_back(&mut self, which: impl Fn(&Question) -> bool) -> Vec<Change> {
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
    pub(super) fn unanswered(&self) -> Vec<String> {
        let now = self.asks.iter().filter_map(|asks| asks.item.clone());
        self.unanswered.iter().cloned().chain(now).collect()
    }
}

impl Runs {
    /// Says at once what it runs with, as far as that follows from the choice. The rest is
    /// as it was while `is_running`, as Claude Code says it a moment later, and is not
    /// known otherwise.
    pub(super) fn choose(&mut self, choice: Choice, is_running: bool) -> &Choice {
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
