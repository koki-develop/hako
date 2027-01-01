//! Hands the Bots on to the next Hako, which takes the place of this one while they go on:
//! after an update, or when the user has Hako restart. Hako Bots stays, and so does what
//! each Claude Code is at. How the two Hakos meet is in `crate::support::handover`.
//!
//! The one there is pauses Hako Bots ([`Ask::Pause`]) and gives what is in [`Talk`] and
//! [`Listed`]. The conversations are not in that: the next one reads what Claude Code
//! keeps, and has Hako Bots tell the rest, up to what this one heard last. Then it has
//! Hako Bots go on, and hears all that came since for the first time.
//!
//! What is given has to be read by every later Hako, as an update can leave out some. So it
//! is only added to, with a default for each new field. `handover/` has a sample of each
//! form of it that was released, by their order.

use std::collections::HashMap;
use std::mem;
use std::os::fd::OwnedFd;
use std::sync::MutexGuard;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hako_runner::claude::Says;
use hako_runner::messages::{Event, NO_CONVERSATION};
use hako_runner::{HakoBots, Paused};
use serde::Deserializer;
use serde_json::Value;

use super::*;
use crate::base::ai::Pipes;

/// How long Hako Bots gets to pause. What it was asked for before that has to be written,
/// which is a lot with an image.
const PAUSES_WITHIN: Duration = Duration::from_secs(5);

/// How long after the time of its timer Claude Code goes on at the latest, in milliseconds.
/// It took half a second.
const WAKES_WITHIN: u64 = 60_000;

/// The longest that a timer of Claude Code runs, in milliseconds: an hour, and up to the next
/// full minute.
const LONGEST_TIMER: u64 = 61 * 60_000;

/// The Hakos up to 0.34 only gave whether there ever was a timer, or something to do at a set
/// time. One that there was could still run.
pub(super) fn wakes_at<'a, D: Deserializer<'a>>(from: D) -> Result<Option<u64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given {
        Whether(bool),
        At(Option<u64>),
    }
    Ok(match Given::deserialize(from)? {
        Given::Whether(is) => is.then(|| now() + LONGEST_TIMER),
        Given::At(at) => at,
    })
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as u64)
}

/// What a Bot said before, for the next Hako to know what is new in the conversation that
/// it reads itself.
#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Words {
    /// The ID of the last one.
    last: Option<String>,
    /// How many the user does not know up to that one.
    unknown: usize,
}

impl Words {
    pub(super) fn are_in(&self, conversation: &Conversation, news: &mut News) {
        let new = conversation.words_after(self.last.as_deref());
        news.count_anew(conversation.words(), new + self.unknown);
    }
}

#[derive(Serialize)]
struct Given<'a> {
    talks: &'a HashMap<String, Talk>,
    list: &'a HashMap<String, Listed>,
    said: HashMap<&'a str, Words>,
    so_far: HashMap<&'a str, Vec<SoFar>>,
    to_start: &'a [String],
    /// What Hako Bots was not asked for any more.
    later: &'a [Request],
}

#[derive(Deserialize)]
struct Got {
    talks: HashMap<String, Talk>,
    list: HashMap<String, Listed>,
    said: HashMap<String, Words>,
    so_far: HashMap<String, Vec<SoFar>>,
    to_start: Vec<String>,
    later: Vec<Request>,
}

/// What the Hako before gave.
pub struct Taken {
    pub what: Value,
    /// The input and the output of Hako Bots, if that ran.
    pub pipes: Option<[OwnedFd; 2]>,
    /// Whether that Hako Bots is another one than comes with this Hako.
    pub is_old: bool,
}

impl Talks {
    /// Has `give` give all of it to the next Hako, with the input and the output of Hako
    /// Bots. While it does, nobody gets to do anything with the Bots.
    ///
    /// After that they are of the next one: this one is to end, and whoever wants something
    /// of the Bots waits until then. When it fails, all goes on here as before.
    pub fn hand_on(
        &self,
        give: impl FnOnce(Value, Pipes) -> Result<(), String>,
    ) -> Result<(), String> {
        // One that is on its way to the Trash is so for some seconds, and a conversation that a
        // Bot has something for can be long.
        let deletes = |all: &mut All| !all.deleting.is_empty() || all.checking > 0;
        let waited = self
            .0
            .stopped
            .wait_timeout_while(self.lock(), PATIENCE, deletes);
        let mut all = waited.unwrap_or_else(PoisonError::into_inner).0;
        may_hand_on(&all)?;
        all.pauses += 1;
        let pause = all.pauses;
        let mut paused = None;
        if let Some((number, asks)) = &mut all.hako_bots {
            let number = *number;
            let asks = mem::replace(asks, Asks::Later(RefCell::default()));
            // All that it said until then is heard, which takes the lock.
            drop(all);
            let is_paused = asks.pause(pause);
            all = self.lock();
            match is_paused {
                Ok(is) => paused = Some(is),
                Err(asks) => {
                    put_back(&mut all, number, asks);
                    return Err("Hako Bots did not pause in time".into());
                }
            }
            if let Err(why) = may_hand_on(&all) {
                go_on(&mut all, paused);
                return Err(why);
            }
        }

        self.write_drafts();
        let later = match &all.hako_bots {
            Some((_, Asks::Later(later))) => later.take(),
            _ => Vec::new(),
        };
        // The next one says that itself, once it has the conversations.
        let on_its_way = later.iter().filter(|request| request.ask != Ask::GoOn);
        let on_its_way: Vec<_> = on_its_way.cloned().collect();
        // What is to come back of what waits is with that, and not in the box too.
        for (id, talk) in &all.talks {
            let returned = talk.returned.iter().map(|returned| returned.parts.clone());
            self.0
                .drafts
                .keep(id, talk.waiting.all(), returned.collect());
        }
        let said = all.list.iter().filter_map(|(id, listed)| {
            let conversation = all.talks.get(id)?.conversation.as_ref()?;
            let words = Words {
                last: conversation.last_of_words().map(String::from),
                unknown: listed.news.unknown_of(conversation.words()),
            };
            Some((id.as_str(), words))
        });
        // Those that this one did not get to itself.
        let not_read = all
            .said
            .iter()
            .map(|(id, words)| (id.as_str(), words.clone()));
        let so_far = all.talks.iter().filter(|(_, talk)| !talk.asks.is_empty());
        let so_far = so_far.map(|(id, talk)| {
            let each = talk.asks.iter().map(Question::so_far);
            (id.as_str(), each.collect())
        });
        let not_built = (all.so_far.iter()).map(|(id, so_far)| (id.as_str(), so_far.clone()));
        let given = Given {
            talks: &all.talks,
            list: &all.list,
            said: said.chain(not_read).collect(),
            so_far: so_far.chain(not_built).collect(),
            to_start: &all.to_start,
            later: &on_its_way,
        };
        let given = serde_json::to_value(given)
            .map_err(|error| error.to_string())
            .and_then(|what| give(what, paused.as_ref().map(Paused::pipes)));
        if given.is_ok() {
            // It is never unlocked again.
            mem::forget(all);
        } else {
            if let Some((_, Asks::Later(requests))) = &all.hako_bots {
                requests.replace(later);
            }
            for (id, talk) in &all.talks {
                self.keep(id, talk);
            }
            go_on(&mut all, paused);
        }
        given
    }

    /// Has what the Hako before gave, at once, before anybody asks for anything. The
    /// conversations are read after that.
    pub fn take_over(&self, taken: Taken) {
        let got: Got = match serde_json::from_value(taken.what) {
            Ok(got) => got,
            Err(error) => {
                // They end with the pipes, and the user can have them go on.
                log::error!("cannot take over the Bots: {error}");
                return;
            }
        };
        let mut all = self.lock();
        if let Some([stdin, stdout]) = taken.pipes {
            let (number, hear) = self.hears(&mut all);
            let hako_bots = HakoBots::taken(stdin, stdout, hako_bots::recorded(hear));
            for request in got.later {
                hako_bots.ask(request);
            }
            all.hako_bots = Some((number, Asks::HakoBots(hako_bots)));
            all.is_old = taken.is_old;
        }
        all.talks = got.talks;
        all.list = got.list;
        all.said = got.said;
        all.so_far = got.so_far;
        let mut to_start = got.to_start;
        for (id, talk) in &mut all.talks {
            talk.is_taken = true;
            // The files of the drafts have these, and had them put into the box.
            talk.returned.clear();
            if talk.stage == Stage::Preparing {
                talk.stage = Stage::Off;
                talk.held_up = None;
                // The others wait for the user, as before.
                if !(talk.failure.as_ref()).is_some_and(Trouble::is_in_the_middle) {
                    to_start.push(id.clone());
                }
            }
        }
        for listed in all.list.values_mut() {
            // No window is open.
            listed.news.leave();
        }
        for (id, talk) in &all.talks {
            self.keep(id, talk);
        }
        all.to_start = to_start;
        let ids = in_order(&all);
        log::info!("took over {} Bots and workers", ids.len());
        // What the workers ask is part of what there is to know of their Bot. So it is asked
        // for before the user can open the Bot, and Hako Bots answers in that order.
        let (bots, workers): (Vec<_>, Vec<_>) = ids.into_iter().partition(|id| bot_of(id) == id);
        if all.hako_bots.is_some() {
            for id in workers {
                self.change(&mut all, &id, |_, ask| {
                    ask(Ask::CatchUp { after: 0 });
                    Vec::new()
                });
            }
        }
        drop(all);

        let talks = self.clone();
        thread::spawn(move || talks.catch_up(bots));
    }

    /// Reads the conversations of the Bots, and has Hako Bots go on after that.
    fn catch_up(&self, bots: Vec<String>) {
        for id in &bots {
            if let Err(error) = self.load(id) {
                log::error!("failed to have the conversation of a Bot: {error}");
            }
        }
        if let Some((_, asks)) = &self.lock().hako_bots {
            asks.ask(request(NO_CONVERSATION, Ask::GoOn));
        }
        for id in bots {
            let is_of = |start: &mut String| bot_of(start) == id;
            let to_start: Vec<_> = self.lock().to_start.extract_if(.., is_of).collect();
            if !to_start.is_empty() {
                self.start_for(&id, &to_start);
            }
        }
    }

    /// Has the Hako Bots of an older Hako end, for the next one to be of this Hako. That is
    /// before the user says something, as nothing runs then that would be cut off, nor is
    /// anything on its way that would be lost. A Bot that does something at set times runs
    /// again at once: Claude Code has those of a conversation that it goes on with.
    pub(super) fn renew(&self) {
        let mut all = self.lock();
        let is_ready = all.is_old && all.deleting.is_empty() && !all.is_ending;
        let is_unread = all.said.keys().any(|id| all.talks.contains_key(id));
        if !is_ready
            || is_unread
            || !all.to_start.is_empty()
            || !all.talks.values().all(|talk| talk.is_at_rest(now()))
        {
            return;
        }
        // It ends with this. The next one waits for that.
        all.hako_bots = None;
        all.is_old = false;
        log::info!("the Hako Bots of the Hako before ends");
        let schedule = all.talks.iter().filter(|(_, talk)| {
            let conversation = talk.conversation.as_ref();
            talk.stage == Stage::On && conversation.is_some_and(Conversation::schedules)
        });
        let schedule: Vec<_> = schedule.map(|(id, _)| id.clone()).collect();
        for id in in_order(&all) {
            self.change(&mut all, &id, |talk, _| {
                talk.forget();
                match talk.stage {
                    Stage::On => talk.off(None),
                    _ => Vec::new(),
                }
            });
        }
        drop(all);
        for id in schedule {
            self.start(&id);
        }
    }

    /// The question in this event, if there is one that can be read.
    pub(super) fn question(&self, of: &str, event: &Event) -> Option<Question> {
        let Event::Output { line } = event else {
            return None;
        };
        let Some(Says::Asks(id, _)) = Says::read(line) else {
            return None;
        };
        self.read_question(of, id, line).ok()
    }
}

impl Talk {
    /// Whether nothing is lost when its Claude Code ends `now`, but for what it does at set
    /// times.
    fn is_at_rest(&self, now: u64) -> bool {
        // It is at work from then on.
        let is_to_wake = self.wakes_at.is_some_and(|at| now < at + WAKES_WITHIN);
        !(self.runs_something()
            || self.is_at_work()
            || self.stage == Stage::Preparing
            || self.waiting.is_any()
            || !self.unheard.is_empty()
            || !self.awaits.is_empty()
            || self.is_next
            || is_to_wake
            || self.left_schedules)
    }
}

impl Asks {
    fn pause(self, number: u64) -> Result<Paused, Asks> {
        match self {
            Asks::HakoBots(hako_bots) => hako_bots
                .pause(number, PAUSES_WITHIN)
                .map_err(Asks::HakoBots),
            asks => Err(asks),
        }
    }
}

/// What is on its way to an end is not to be handed on.
fn may_hand_on(all: &All) -> Result<(), String> {
    if all.is_ending {
        Err("the Bots are ending".into())
    } else if !all.deleting.is_empty() {
        Err("a Bot is being deleted".into())
    } else if all.checking > 0 {
        Err("a Bot is about to message another one".into())
    } else {
        Ok(())
    }
}

/// There is no next Hako after all.
fn go_on(all: &mut MutexGuard<'_, All>, paused: Option<Paused>) {
    if let Some(paused) = paused
        && let Some((number, _)) = all.hako_bots
    {
        put_back(all, number, Asks::HakoBots(paused.go_on()));
    }
}

/// Has what Hako Bots was to be asked for later asked now. It is dropped when it is to end,
/// or ended.
fn put_back(all: &mut All, number: u64, asks: Asks) {
    if let Some((is, there)) = &mut all.hako_bots
        && *is == number
        && let Asks::Later(later) = there
    {
        for request in later.take() {
            asks.ask(request);
        }
        *there = asks;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When this fails as something was added, and Hako was released since the last one, that
    /// one stays, and what there is now goes in a new one.
    #[test]
    fn has_what_every_hako_before_gives() {
        let samples = [
            include_str!("handover/1.json"),
            include_str!("handover/2.json"),
            include_str!("handover/3.json"),
            include_str!("handover/4.json"),
            include_str!("handover/5.json"),
            include_str!("handover/6.json"),
        ];
        for sample in samples {
            let got: Got = serde_json::from_str(sample).unwrap();
            assert!(!got.talks.is_empty() && !got.list.is_empty());
        }

        let last = samples.last().unwrap();
        let got: Got = serde_json::from_str(last).unwrap();
        let given = Given {
            talks: &got.talks,
            list: &got.list,
            so_far: (got.so_far.iter())
                .map(|(id, so_far)| (id.as_str(), so_far.clone()))
                .collect(),
            said: (got.said.iter())
                .map(|(id, said)| (id.as_str(), said.clone()))
                .collect(),
            to_start: &got.to_start,
            later: &got.later,
        };
        let now = serde_json::to_value(given).unwrap();
        let last: Value = serde_json::from_str(last).unwrap();
        assert_eq!(now, last);
    }

    /// The Hakos before did not say when, nor that it was over.
    #[test]
    fn waits_as_long_as_a_timer_can_run_when_no_time_was_given() {
        let mut given: Value = serde_json::from_str(include_str!("handover/2.json")).unwrap();
        let talks = given["talks"].as_object_mut().unwrap();
        for talk in talks.values_mut() {
            talk["later"] = true.into();
        }
        let before = now();
        let got: Got = serde_json::from_value(given).unwrap();
        for talk in got.talks.values() {
            let hour = 60 * 60_000;
            let at = talk.wakes_at.unwrap() - before;
            assert!((hour..hour + 2 * 60_000).contains(&at), "{at}");
        }
    }
}
