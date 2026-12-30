//! When a Bot goes on by itself, as it said with `ScheduleWakeup`. The timer is Claude Code's
//! own, which keeps it nowhere: it is gone once that ends, also when it only made way for the
//! next one. So Hako keeps it too, and has the Bot go on when its time comes and no Claude
//! Code is there that does. The user sees nothing of either.

use std::collections::HashMap;
use std::sync::{MutexGuard, PoisonError};

use hako_runner::messages::Due;
use serde::{Deserialize, Serialize};

use super::{Talks, new_uuid};

/// The one that a Bot set last, which is the only one it has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wakeup {
    /// What it is said with, by Hako.
    id: String,
    /// In milliseconds since 1970.
    at: u64,
    /// What the Bot is to be told then.
    prompt: String,
    /// Whether its time came, and no Claude Code has the timer.
    #[serde(skip)]
    is_due: bool,
}

/// What only Claude Code itself can make something of. It stands for the prompt that a `/loop`
/// has when the user gives it none.
const OF_CLAUDE_CODE: &str = "<<";

impl Talks {
    /// The Bot set its timer for this time, to be told the `prompt` then, or stopped it.
    /// Whether Hako Bots has the one before that, which is not to come any more.
    pub(super) fn sets_timer(&self, bot: &str, at: Option<u64>, prompt: Option<String>) -> bool {
        let was_due = self.is_to_wake(bot).is_some();
        let prompt = prompt.filter(|prompt| !prompt.starts_with(OF_CLAUDE_CODE));
        let wakeup = at.zip(prompt).and_then(|(at, prompt)| {
            let failed = |error| log::error!("failed to make a UUID: {error}");
            Some(Wakeup {
                id: new_uuid().map_err(failed).ok()?,
                at,
                prompt,
                is_due: false,
            })
        });
        self.keep_wakeup(bot, wakeup);
        was_due
    }

    /// Claude Code had the Bot go on, as the timer for this time was over.
    pub(super) fn woke(&self, bot: &str, at: u64) {
        let is_it = self.wakeups().get(bot).is_some_and(|is| is.at == at);
        if is_it {
            self.keep_wakeup(bot, None);
        }
    }

    /// The Bot got to what was said with this ID, or never will. Whether that was of its timer.
    pub(super) fn is_awake(&self, bot: &str, said: &str) -> bool {
        let is_it = self.wakeups().get(bot).is_some_and(|is| is.id == said);
        if is_it {
            self.keep_wakeup(bot, None);
        }
        is_it
    }

    /// What Hako says the prompt with.
    pub(super) fn of_timer(&self, bot: &str) -> Option<String> {
        self.wakeups().get(bot).map(|wakeup| wakeup.id.clone())
    }

    /// Looks at the clock. Gives the Bots that Hako is to have go on.
    pub(super) fn look_at_timers(&self, now: i64) -> Vec<String> {
        let all = self.lock();
        let mut wakeups = self.wakeups();
        for (bot, wakeup) in wakeups.iter_mut() {
            let talk = all.talks.get(bot);
            let is_held = talk.is_some_and(|talk| talk.wakes_at == Some(wakeup.at));
            wakeup.is_due = !is_held && now >= wakeup.at as i64;
        }
        let due = wakeups.iter().filter(|(_, wakeup)| wakeup.is_due);
        due.map(|(bot, _)| bot.clone()).collect()
    }

    /// What Hako is to tell the Bot now, as nobody else does.
    pub(super) fn is_to_wake(&self, bot: &str) -> Option<Due> {
        let all = self.wakeups();
        let wakeup = all.get(bot).filter(|is| is.is_due)?;
        Some(Due {
            id: wakeup.id.clone(),
            text: wakeup.prompt.clone(),
        })
    }

    fn keep_wakeup(&self, bot: &str, wakeup: Option<Wakeup>) {
        let mut all = self.wakeups();
        if wakeup.is_none() && !all.contains_key(bot) {
            return;
        }
        let kept = wakeup.clone();
        if let Err(error) = self.0.bots.change(bot, |bot| bot.wakeup = kept) {
            log::error!("failed to keep the timer of a Bot: {error}");
        }
        match wakeup {
            Some(wakeup) => all.insert(bot.into(), wakeup),
            None => all.remove(bot),
        };
    }

    pub(super) fn wakeups(&self) -> MutexGuard<'_, HashMap<String, Wakeup>> {
        let wakeups = &self.0.wakeups;
        wakeups.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
