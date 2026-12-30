//! What is different with the workers of a Bot: the user has not made them, there can be
//! many, and Hako Bots runs them by itself. So the conversation of one is in here only
//! while it is open. Until then there is what the list and the Bot show of it.
//!
//! Claude Code keeps the conversation and Hako Bots what came since the last answer
//! ended ([`Ask::Forget`]). When one is opened, the first is read and then the second is
//! asked for. A line that is in both has the same ID, and no line is in neither.

use std::collections::HashMap;
use std::io;
use std::mem;

use hako_runner::claude::{Says, State as Doing};
use hako_runner::messages::{Ask, Choice, Event, Numbered, Worker};
use serde::{Deserialize, Serialize};

use super::super::conversation::{Change, Conversation, said_at};
use super::super::trouble::Trouble;
use super::super::waiting::Text;
use super::super::words;
use super::{All, Bot, Known, Now, Runs, Stage, Talk, Talks, WorkerAsks};

/// What the list shows of a worker.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkerRow {
    /// What Hako Bots calls it.
    pub id: String,
    pub title: String,
    /// Also while only a command that it left running still runs, but not while it waits
    /// for an answer.
    pub runs: bool,
    /// Whether it answers.
    pub at_work: bool,
    /// Whether it waits for an answer.
    pub asks: bool,
}

#[derive(Deserialize, Serialize)]
pub struct Hand {
    /// As Hako Bots last told of it.
    pub is: Worker,
    /// Whether its Claude Code runs. It is only started to say something to it.
    pub running: bool,
    /// Whether what Claude Code keeps could not be read, so that there is no conversation
    /// to say something in.
    pub is_unread: bool,
}

/// What was said to a Bot or a worker that Claude Code does not always say: by its Bot, of its
/// workers, or by other Bots.
#[derive(Deserialize, Serialize)]
pub struct Heard {
    pub id: String,
    pub text: String,
    /// Whether it is in the conversation before that gets to it.
    shown: bool,
    begun: bool,
}

/// The name of a worker in Hako Bots.
pub fn name(bot: &str, worker: &Worker) -> String {
    format!("{bot}/w{}", worker.number)
}

/// The title of the worker with this name, as the file of its Bot has it.
pub fn title(bot: &Bot, id: &str) -> Option<String> {
    let mut workers = bot.workers.iter();
    let worker = workers.find(|worker| name(&bot.id, worker) == id)?;
    Some(worker.title.clone())
}

/// The Bot whose worker has this name, or that has it itself.
pub fn bot_of(id: &str) -> &str {
    id.split_once('/').map_or(id, |(bot, _)| bot)
}

/// The names of the Bot and of its workers.
pub fn with(bot: &str, talks: &HashMap<String, Talk>) -> Vec<String> {
    let is_of = |id: &&String| bot_of(id) == bot;
    talks.keys().filter(is_of).cloned().collect()
}

/// The workers of the Bot, the oldest first.
pub fn of<'a>(bot: &str, talks: &'a HashMap<String, Talk>) -> Vec<(&'a str, &'a Hand, &'a Talk)> {
    let of_bot = talks.iter().filter(|(id, _)| bot_of(id) == bot);
    let mut workers: Vec<_> = of_bot
        .filter_map(|(id, talk)| Some((id.as_str(), talk.worker.as_ref()?, talk)))
        .collect();
    workers.sort_by_key(|(_, hand, _)| hand.is.number);
    workers
}

/// Those that Hako stopped and that did not go on since, and why.
pub fn left<'a>(bot: &str, talks: &'a HashMap<String, Talk>) -> Vec<(&'a str, &'a Trouble)> {
    let workers = of(bot, talks).into_iter();
    let left = workers.filter(|(_, _, talk)| talk.is_left && !talk.is_over());
    left.filter_map(|(id, _, talk)| Some((id, talk.failure.as_ref()?)))
        .collect()
}

/// What the Bot shows of them: first what the user can do something about.
pub fn why_left<'a>(left: &[(&str, &'a Trouble)]) -> Option<&'a Trouble> {
    let whys = left.iter().map(|(_, trouble)| *trouble);
    whys.min_by_key(|trouble| (**trouble != Trouble::stopped(), trouble.goes_on.is_none()))
}

/// Has in `asking` what the workers wait for answers to. Whether that is something else
/// than before.
pub fn ask(workers: &[(&str, &Hand, &Talk)], asking: &mut Vec<WorkerAsks>) -> bool {
    let now = || {
        let each = workers.iter();
        each.flat_map(|(id, hand, talk)| talk.asks.iter().map(move |asks| (*id, *hand, asks)))
    };
    let count = asking.len();
    asking.retain(|asking| {
        now().any(|(id, _, asks)| asking.worker == id && asking.question.id == asks.id)
    });
    let mut is_other = asking.len() != count;
    for (id, hand, asks) in now() {
        let is_it = |asking: &&mut WorkerAsks| asking.worker == id && asking.question.id == asks.id;
        if let Some(asking) = asking.iter_mut().find(is_it) {
            // The user had its page opened.
            if asking.question != *asks {
                is_other = true;
                asking.question = asks.clone();
            }
        } else {
            is_other = true;
            let asks = WorkerAsks {
                worker: id.into(),
                title: hand.is.title.clone(),
                wish: words::wish(&asks.about),
                question: asks.clone(),
            };
            asking.insert(0, asks);
        }
    }
    is_other
}

/// All that there ever were, for what the conversation of their Bot says of each.
pub fn known(workers: &[(&str, &Hand, &Talk)]) -> Vec<Known> {
    let workers = workers.iter();
    workers
        .map(|(id, hand, _)| Known {
            number: hand.is.number,
            worker: (*id).into(),
            title: hand.is.title.clone(),
            worked: hand.is.worked,
        })
        .collect()
}

pub fn rows(workers: &[(&str, &Hand, &Talk)]) -> Vec<WorkerRow> {
    let there = workers.iter().filter(|(_, _, talk)| !talk.is_over());
    there
        .map(|(id, hand, talk)| WorkerRow {
            id: (*id).into(),
            title: hand.is.title.clone(),
            runs: talk.asks.is_empty() && (hand.is.working || talk.is_at_work()),
            at_work: talk.asks.is_empty() && talk.is_at_work(),
            asks: !talk.asks.is_empty(),
        })
        .collect()
}

/// The same before the Bot was read. Nothing runs then, whatever its file says.
pub fn rows_before(bot: &str, workers: &[Worker]) -> Vec<WorkerRow> {
    let there = workers.iter().filter(|is| !is.stopped && is.begun);
    there
        .map(|worker| WorkerRow {
            id: name(bot, worker),
            title: worker.title.clone(),
            runs: false,
            at_work: false,
            asks: false,
        })
        .collect()
}

impl Hand {
    /// Hako Bots is gone, and all workers with it. Whether this one was at work.
    pub fn over(&mut self) -> bool {
        mem::replace(&mut self.is.working, false)
    }

    /// Notes down what the user chose for it.
    pub fn chose(&self, bot: &mut Bot, chosen: &Choice) {
        let mut workers = bot.workers.iter_mut();
        if let Some(worker) = workers.find(|worker| worker.number == self.is.number) {
            worker.chosen = chosen.clone();
        }
    }
}

impl Talk {
    /// As the file of its Bot has it, with what nobody answered in all of them.
    pub fn of_worker(bot: &str, is: Worker, unanswered: &[String]) -> (String, Talk) {
        let id = name(bot, &is);
        let effort = is.ran_with.effort.clone();
        let now = is.ran_with.model.clone().map(|model| Now { model, effort });
        let mut talk = Talk {
            unanswered: unanswered.to_vec(),
            ..Talk::new(&id, is.chosen.clone())
        };
        talk.runs = Runs { now, ..talk.runs };
        talk.worker = Some(Hand {
            is: Worker {
                working: false,
                ..is
            },
            running: false,
            is_unread: false,
        });
        (id, talk)
    }

    /// Whether nobody is there to talk to: its Bot is done with it, or it never began.
    pub fn is_over(&self) -> bool {
        let is_over = |is: &Worker| is.stopped || !(is.begun || is.working);
        self.worker.as_ref().is_some_and(|hand| is_over(&hand.is))
    }

    /// The user goes elsewhere. The one of a Bot stays.
    pub fn close(&mut self) {
        if let Some(hand) = &mut self.worker {
            hand.is_unread = false;
            self.loading = None;
            self.conversation = None;
        }
    }

    /// Whether Claude Code has kept all of a worker after this, so that Hako Bots does
    /// not need to. It takes a moment for what is in the middle of an answer.
    pub fn is_kept_after(event: &Event) -> bool {
        match event {
            Event::Output { line } => Says::read(line) == Some(Says::Is(Doing::Idle)),
            Event::Ended(_) | Event::NotStarted(_) => true,
            _ => false,
        }
    }

    /// Claude Code has kept all that it began to read.
    pub fn forget(&mut self) {
        self.heard.retain(|heard| !heard.begun);
    }

    /// Whether a worker is to get to something that its Bot said. A Bot is not always to
    /// answer to what it is told.
    pub fn is_told(&self) -> bool {
        self.worker.is_some() && self.heard.iter().any(|heard| !heard.begun)
    }

    /// The Bot said something to its worker, or is told of its workers or by others. It is shown
    /// once that gets to it.
    pub fn told(&mut self, id: String, text: String) -> Vec<Change> {
        let shown = self.worker.is_some() && !self.has_next();
        let conversation = self.conversation.as_mut().filter(|_| shown);
        let changes = conversation.map(|conversation| conversation.tell(&id, None, &text));
        self.heard.push(Heard {
            id,
            text,
            shown,
            begun: false,
        });
        changes.unwrap_or_default()
    }

    /// It gets to what was said with this ID, and that was not by the user. Claude Code
    /// does not always say what it was.
    pub fn began(&mut self, id: &str, at: Option<String>) -> Vec<Change> {
        let Some(heard) = self.heard.iter_mut().find(|heard| heard.id == id) else {
            return Vec::new();
        };
        heard.begun = true;
        let conversation = self.conversation.as_mut();
        conversation.map_or(Vec::new(), |conversation| {
            conversation.tell(id, at, &heard.text)
        })
    }

    /// It never gets to what Hako Bots said to it, but for what it began to read: to the
    /// one with this ID, or to nothing of it. Hako Bots has it, and tells the Bot.
    pub fn never_began(&mut self, id: Option<&str>) -> Vec<Change> {
        let is_it = |heard: &mut Heard| !heard.begun && id.is_none_or(|id| heard.id == id);
        let heard = self.heard.extract_if(.., is_it);
        let ids: Vec<_> = heard.map(|heard| heard.id).collect();
        let conversation = self.conversation.as_mut();
        conversation.map_or(Vec::new(), |conversation| conversation.unsay(&ids))
    }

    /// Nobody is there to talk to any more. What it did not read stays in the conversation, as
    /// Hako Bots tells the Bot of it, and the user gets back what Hako Bots does not have.
    pub fn end(&mut self) -> Vec<Change> {
        self.unanswered = self.unanswered();
        let mut changes = self.take_back(|_| true);
        let (unread, back) = self.waiting.end();
        changes.extend(self.get_back(back));
        for Text { id, parts } in unread {
            changes.extend(self.says(&id, &parts));
        }
        changes
    }

    /// Has the conversation, with what came after what Claude Code kept. That is only
    /// for the conversation: what there is to answer is known already, and can have been
    /// answered since. Whether there is something to show now.
    fn load(&mut self, kept: Vec<Numbered>) -> bool {
        let Some(mut conversation) = self.loading.take() else {
            return false;
        };
        for Numbered { number, event } in kept {
            // The rest comes by itself, as another Hako paused Hako Bots before it.
            if number > self.last {
                break;
            }
            let Event::Output { line } = event else {
                continue;
            };
            if let Some(Says::Began(id)) = Says::read(&line) {
                if let Some(heard) = self.heard.iter().find(|heard| heard.id == id) {
                    conversation.tell(&id, said_at(&line), &heard.text);
                } else if let Some(text) = self.waiting.at_work_on(&id) {
                    conversation.say(&id, &text.parts);
                }
            }
            conversation.take(&line);
        }
        conversation.unsay(&self.went_back);
        for text in self.waiting.shown() {
            conversation.say(&text.id, &text.parts);
        }
        for heard in self
            .heard
            .iter()
            .filter(|heard| heard.shown && !heard.begun)
        {
            conversation.tell(&heard.id, None, &heard.text);
        }
        for held in &self.kept_from {
            conversation.hold(held);
        }
        if !self.busy {
            conversation.end_all(&self.unanswered);
        }
        conversation.put_in(&self.asked);
        // Claude Code deletes it after a month.
        if let Some(hand) = &self.worker
            && conversation.items(None, 1).is_empty()
        {
            conversation.tell("prompt", None, &hand.is.prompt);
        }
        self.conversation = Some(conversation);
        true
    }
}

impl Talks {
    /// Has the conversation of a worker that is open, or of a Bot that another Hako handed
    /// on, and tells all of it. It takes a moment when it is long, and nothing waits for it.
    pub(super) fn load(&self, id: &str) -> io::Result<()> {
        let sessions = {
            let all = self.lock();
            all.talks.get(id).map_or(Vec::new(), |talk| {
                let hand = talk.worker.as_ref();
                hand.map_or(&talk.sessions, |hand| &hand.is.sessions)
                    .clone()
            })
        };
        let is_bot = bot_of(id) == id;
        let folder = is_bot.then(|| self.folder_of(id));
        let mut kept = self.kept(&sessions, folder.as_deref()).or_else(|error| {
            // Nobody opened it, and the rest of it goes on.
            if is_bot {
                log::error!("failed to read the conversation of a Bot: {error}");
                Ok(Conversation::default())
            } else {
                Err(error)
            }
        })?;
        self.0.pictures.add(kept.take_pictures());
        let mut all = self.lock();
        let is_open = all.view.shows(id);
        let runs = all.hako_bots.is_some();
        let mut is_asked = false;
        // The user can have gone elsewhere since, or have come here twice.
        self.change(&mut all, id, |talk, ask| {
            if (is_open || is_bot) && talk.conversation.is_none() {
                talk.loading = Some(kept);
                if let Some(hand) = &mut talk.worker {
                    hand.is_unread = false;
                }
                is_asked = runs;
                if runs {
                    ask(Ask::CatchUp { after: 0 });
                }
            }
            Vec::new()
        });
        if !is_asked {
            self.caught_up(&mut all, id, Vec::new(), Vec::new());
        }
        Ok(())
    }

    /// Hako Bots told what it kept, and what waits for an answer.
    pub(super) fn caught_up(
        &self,
        all: &mut All,
        id: &str,
        kept: Vec<Numbered>,
        unanswered: Vec<Numbered>,
    ) {
        let Some(talk) = all.talks.get_mut(id) else {
            return;
        };
        if mem::take(&mut talk.is_taken) {
            let known = unanswered.into_iter().filter(|it| it.number <= talk.last);
            talk.asks = known
                .filter_map(|it| self.question(id, &it.event))
                .collect();
            for so_far in all.so_far.remove(id).unwrap_or_default() {
                let mut asks = talk.asks.iter_mut();
                if let Some(asks) = asks.find(|asks| asks.id == so_far.question) {
                    asks.has(so_far);
                }
            }
        }
        if !talk.load(kept) {
            return;
        }
        if let Some(conversation) = &talk.conversation
            && let Some(said) = all.said.remove(id)
            && let Some(listed) = all.list.get_mut(id)
        {
            said.are_in(conversation, &mut listed.news);
        }
        if all.view.shows(id) {
            self.show(all, id);
        }
        self.list(all, bot_of(id));
    }

    /// The Bot has these workers now.
    pub(super) fn have(&self, all: &mut All, bot: &str, workers: &[Worker]) {
        let Some(models) = all.talks.get(bot).map(|talk| talk.runs.models.clone()) else {
            return;
        };
        for worker in workers {
            let id = name(bot, worker);
            if !all.talks.contains_key(&id) {
                let (_, mut talk) = Talk::of_worker(bot, worker.clone(), &[]);
                talk.stage = Stage::On;
                talk.runs.models.clone_from(&models);
                all.talks.insert(id.clone(), talk);
            }
            self.change(all, &id, |talk, _| {
                let was_over = talk.is_over();
                if let Some(hand) = &mut talk.worker {
                    hand.is = worker.clone();
                }
                if talk.is_over() && !was_over {
                    talk.end()
                } else {
                    Vec::new()
                }
            });
        }
        self.write(bot, |bot| bot.workers = workers.to_vec());
    }

    /// The Bot did not start. What keeps it from that does so with its workers too, and
    /// those that have nothing to do yet are started again together with it.
    pub(super) fn start_with_bot(&self, all: &mut All, bot: &str) {
        let trouble = all.talks.get(bot).and_then(|talk| talk.failure.clone());
        for id in with(bot, &all.talks) {
            self.change(all, &id, |talk, _| {
                let is_at_rest = talk.stage == Stage::On && !talk.is_at_work();
                let hand = talk.worker.as_ref().filter(|_| is_at_rest);
                match hand {
                    Some(hand) if !(hand.running || hand.is.working || talk.failure.is_some()) => {
                        talk.off(trouble.clone())
                    }
                    _ => Vec::new(),
                }
            });
        }
    }

    /// What there is to choose is the same for the workers, which can all be at rest.
    pub(super) fn offer_models(&self, all: &mut All, bot: &str) {
        let Some(models) = all.talks.get(bot).map(|talk| talk.runs.models.clone()) else {
            return;
        };
        for id in with(bot, &all.talks) {
            self.change(all, &id, |talk, _| {
                talk.runs.models.clone_from(&models);
                Vec::new()
            });
        }
    }
}
