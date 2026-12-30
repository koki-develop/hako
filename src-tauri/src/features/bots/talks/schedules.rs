//! What a Bot does at set times: it makes the schedules itself, and Hako has them, says when
//! one is due, and has the Bot run for that. Hako Bots gives it to the Bot, once that is done
//! with all else.
//!
//! What is due is in the file of the Bot before anybody hears of it, with the ID that it is
//! said with, and until Claude Code says that it got to that. So each comes once, also when
//! Hako or a Claude Code ends at any time in between.

use std::io;

use hako_runner::messages::{Ask, ChangedSchedule, Due, NewSchedule, OneSchedule, When};
use hako_runner::reports::{self, OfSchedule as At};
use serde::Serialize;
use serde_json::{Value, json};

use super::super::bot;
use super::super::conversation::OfSchedule;
use super::super::schedules::{Clock, Schedule};
use super::super::words;
use super::{Conversation, Stage, Talks, Told, new_uuid};

const NO_NAME: &str = "The name is empty, or nothing in it can be seen.";
const NO_PROMPT: &str = "The prompt is empty.";
const NO_SCHEDULE: &str = "There is no schedule with this ID. list_schedules has yours.";

type Done = Result<String, String>;

/// A schedule as the user sees it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScheduleRow {
    pub id: String,
    pub name: String,
    /// In words.
    when: String,
    prompt: String,
    paused: bool,
}

impl ScheduleRow {
    fn of(schedule: &Schedule) -> ScheduleRow {
        ScheduleRow {
            id: schedule.id.clone(),
            name: schedule.name.clone(),
            when: words::when(&schedule.when),
            prompt: schedule.prompt.clone(),
            paused: schedule.paused,
        }
    }
}

impl Talks {
    /// Looks at the clock, for each Bot that is to do something by now. It can take a moment,
    /// as the conversation of one may have to be read. Whether there is any schedule or timer
    /// that the clock is needed for.
    pub fn look_at_clock(&self) -> bool {
        self.look_at(&Clock::now())
    }

    pub(super) fn look_at(&self, clock: &Clock) -> bool {
        let mut bots: Vec<_> = self.schedules().keys().cloned().collect();
        for bot in &bots {
            let looked = self.change_schedules(bot, |all| {
                for schedule in all {
                    schedule.look(clock, || {
                        let id = new_uuid();
                        let failed = |error| log::error!("failed to make a UUID: {error}");
                        id.map_err(failed).ok()
                    });
                }
            });
            // Nobody hears of what is not kept, or it could come twice.
            if let Err(error) = looked {
                log::error!("failed to keep what a Bot is to do now: {error}");
            }
        }
        bots.extend(self.look_at_timers(clock.now));
        bots.sort();
        bots.dedup();
        for bot in &bots {
            if !self.due(bot).is_empty() {
                self.begin_due(bot);
            }
        }
        let any_timer = !self.wakeups().is_empty();
        let all = self.schedules();
        let mut all = all.values().flatten();
        any_timer || all.any(|schedule| !schedule.paused || schedule.due.is_some())
    }

    /// Has the Bot run for what is due, unless the user is to see to something first.
    fn begin_due(&self, id: &str) {
        // The conversation can have what Hako did not keep that it was done with.
        if let Err(error) = self.is_there(id).and_then(|()| self.read(id)) {
            log::error!("a Bot cannot do what is due: {error}");
            return;
        }
        if self.due(id).is_empty() {
            return;
        }
        // An older one may not know what it is asked here.
        self.renew();
        let look = self.look(id);
        let mut is_off = false;
        self.act(id, |talk, ask| {
            if !talk.makes_way && talk.is_outdated(look.as_ref()) {
                talk.make_way(ask);
            }
            is_off = talk.stage == Stage::Off && talk.failure.is_none();
            // As it is by now: the Bot can have got to it since.
            ask(Ask::Due(self.due(id)));
            Vec::new()
        });
        // Hako Bots asks for that itself once it knows of them, if it runs at all.
        if is_off {
            self.start(id);
        }
    }

    /// What is due for the Bot, for Hako Bots, the oldest first. What it is to go on with by
    /// itself comes last.
    pub(super) fn due(&self, bot: &str) -> Vec<Due> {
        let clock = Clock::now();
        let all = self.schedules();
        let all = all.get(bot).into_iter().flatten();
        let due = all.filter_map(|schedule| Some((schedule.due.as_ref()?, schedule)));
        let mut due: Vec<_> = due.collect();
        due.sort_by_key(|(came, _)| came.at);
        let due = due.into_iter().map(|(came, schedule)| {
            let of = At {
                name: schedule.name.clone(),
                at: clock.written(came.at),
            };
            Due {
                id: came.id.clone(),
                text: reports::of_schedule(&of, &schedule.prompt),
            }
        });
        due.chain(self.is_to_wake(bot)).collect()
    }

    /// The Bot got to what was said with this ID, or never will. Whether that was due.
    pub(super) fn is_done_with(&self, bot: &str, said: &str) -> bool {
        if self.is_awake(bot, said) {
            return true;
        }
        let is_it = |schedule: &Schedule| schedule.due.as_ref().is_some_and(|due| due.id == said);
        let all = self.schedules();
        if !all.get(bot).is_some_and(|all| all.iter().any(is_it)) {
            return false;
        }
        drop(all);
        let done = self.change_schedules(bot, |all| {
            all.retain(|schedule| !(is_it(schedule) && matches!(schedule.when, When::Once { .. })));
            for schedule in all.iter_mut().filter(|schedule| is_it(schedule)) {
                schedule.due = None;
            }
        });
        if let Err(error) = done {
            log::error!("failed to keep that a Bot began with what was due: {error}");
        }
        true
    }

    /// Hako ended right after the Bot got to it, and did not keep that.
    pub(super) fn are_done(&self, bot: &str, conversation: &Conversation) {
        let due = self.due(bot).into_iter().map(|due| due.id);
        for said in due.chain(self.of_timer(bot)) {
            if conversation.has(&said) {
                self.is_done_with(bot, &said);
            }
        }
    }

    /// Changes what the Bot does at set times, in its file and then here.
    pub(super) fn change_schedules<T>(
        &self,
        bot: &str,
        change: impl FnOnce(&mut Vec<Schedule>) -> T,
    ) -> io::Result<T> {
        let mut all = self.schedules();
        let before = all.get(bot).cloned().unwrap_or_default();
        let mut now = before.clone();
        let done = change(&mut now);
        if now != before {
            let kept = now.clone();
            self.0.bots.change(bot, |bot| bot.schedules = kept)?;
            let rows = |of: &[Schedule]| of.iter().map(ScheduleRow::of).collect::<Vec<_>>();
            let shown = rows(&now);
            let is_new = shown != rows(&before);
            all.insert(bot.into(), now);
            if is_new {
                (self.0.tell)(bot, Told::Schedules(shown));
            }
        }
        Ok(done)
    }

    /// Those of all Bots, or of the one with this ID, with the IDs of the Bots.
    pub fn schedule_rows(&self, bot: Option<&str>) -> Vec<(String, ScheduleRow)> {
        let all = self.schedules();
        let mut all: Vec<_> = all.iter().collect();
        all.retain(|(id, _)| bot.is_none_or(|bot| bot == *id));
        // In the order the Bots are in the list.
        all.sort_by_key(|(id, _)| *id);
        let rows = |(id, schedules): (&String, &Vec<Schedule>)| {
            let rows = schedules.iter().map(ScheduleRow::of);
            rows.map(|row| (id.clone(), row)).collect::<Vec<_>>()
        };
        all.into_iter().flat_map(rows).collect()
    }

    /// The user has one of the Bot wait, or go on with the next of its times. One that is not
    /// there any more is left as it is.
    pub fn pause_schedule(&self, bot: &str, id: &str, paused: bool) -> io::Result<()> {
        let now = Clock::now().now;
        self.change_schedules(bot, |all| {
            let is_other = |is: &&mut Schedule| is.id == id && is.paused != paused;
            if let Some(schedule) = all.iter_mut().find(is_other) {
                schedule.paused = paused;
                // What came until now is not to be made up for.
                schedule.due = None;
                schedule.since = now;
            }
        })?;
        self.is_due(bot);
        Ok(())
    }

    /// The user deletes one of the Bot.
    pub fn remove_schedule(&self, bot: &str, id: &str) -> io::Result<()> {
        self.change_schedules(bot, |all| all.retain(|schedule| schedule.id != id))?;
        self.is_due(bot);
        Ok(())
    }

    pub(super) fn list_schedules(&self, bot: &str) -> Done {
        let clock = Clock::now();
        let all = self.schedules();
        let all = all.get(bot).into_iter().flatten().map(|schedule| {
            let mut is = json!({
                "id": schedule.id,
                "name": schedule.name,
                "prompt": schedule.prompt,
                "when": schedule.when,
            });
            if schedule.paused {
                is["paused"] = "by the user".into();
            } else if let Some(next) = schedule.next(&clock) {
                is["next"] = clock.written(next).into();
            }
            is
        });
        Ok(Value::from(all.collect::<Vec<_>>()).to_string())
    }

    pub(super) fn make_schedule(
        &self,
        bot: &str,
        new: NewSchedule,
    ) -> io::Result<(Done, Option<OfSchedule>)> {
        let clock = Clock::now();
        let name = bot::name(&new.name);
        if name.is_empty() {
            return Ok((Err(NO_NAME.into()), None));
        }
        if new.prompt.trim().is_empty() {
            return Ok((Err(NO_PROMPT.into()), None));
        }
        let when = match clock.check(new.when) {
            Ok(when) => when,
            Err(why) => return Ok((Err(why), None)),
        };
        let schedule = Schedule {
            id: new_uuid()?[..8].into(),
            name,
            prompt: new.prompt,
            when,
            paused: false,
            since: clock.now,
            due: None,
        };
        let text = format!(
            "Made. Its ID is {}.{}",
            schedule.id,
            next(&schedule, &clock)
        );
        let did = OfSchedule::made(&schedule);
        self.change_schedules(bot, |all| all.push(schedule))?;
        Ok((Ok(text), Some(did)))
    }

    pub(super) fn update_schedule(
        &self,
        bot: &str,
        changed: ChangedSchedule,
    ) -> io::Result<(Done, Option<OfSchedule>)> {
        let clock = Clock::now();
        let name = changed.name.map(|name| bot::name(&name));
        if name.as_ref().is_some_and(String::is_empty) {
            return Ok((Err(NO_NAME.into()), None));
        }
        if changed
            .prompt
            .as_ref()
            .is_some_and(|new| new.trim().is_empty())
        {
            return Ok((Err(NO_PROMPT.into()), None));
        }
        let when = match changed.when.map(|when| clock.check(when)).transpose() {
            Ok(when) => when,
            Err(why) => return Ok((Err(why), None)),
        };
        let put = self.change_schedules(bot, |all| {
            let schedule = all.iter_mut().find(|is| is.id == changed.schedule)?;
            let before = schedule.clone();
            if let Some(name) = name {
                schedule.name = name;
            }
            if let Some(prompt) = changed.prompt {
                schedule.prompt = prompt;
            }
            if let Some(when) = when.filter(|when| *when != schedule.when) {
                schedule.when = when;
                // What came by then was at the time that is not to be any more.
                schedule.since = clock.now;
                schedule.due = None;
            }
            Some((before, schedule.clone()))
        })?;
        let Some((before, now)) = put else {
            return Ok((Err(NO_SCHEDULE.into()), None));
        };
        if before == now {
            return Ok((Ok("It is so already.".into()), None));
        }
        self.is_due(bot);
        let text = format!("Changed.{}", next(&now, &clock));
        Ok((Ok(text), Some(OfSchedule::changed(&before, &now))))
    }

    pub(super) fn delete_schedule(
        &self,
        bot: &str,
        which: &OneSchedule,
    ) -> io::Result<(Done, Option<OfSchedule>)> {
        let gone = self.change_schedules(bot, |all| {
            let at = all.iter().position(|is| is.id == which.schedule)?;
            Some(all.remove(at))
        })?;
        let Some(gone) = gone else {
            return Ok((Err(NO_SCHEDULE.into()), None));
        };
        self.is_due(bot);
        Ok((Ok("Deleted.".into()), Some(OfSchedule::deleted(&gone))))
    }

    /// Says to Hako Bots what is due now, which can be less than before.
    fn is_due(&self, bot: &str) {
        self.act(bot, |_, ask| {
            ask(Ask::Due(self.due(bot)));
            Vec::new()
        });
    }

    /// The schedule of this Bot with this ID.
    pub(super) fn schedule(&self, bot: &str, id: &str) -> Option<Schedule> {
        let all = self.schedules();
        let mut of = all.get(bot)?.iter();
        of.find(|schedule| schedule.id == id).cloned()
    }
}

fn next(schedule: &Schedule, clock: &Clock) -> String {
    let next = schedule.next(clock).filter(|_| !schedule.paused);
    next.map_or(String::new(), |next| {
        format!(" Its next time is {}.", clock.written(next))
    })
}
