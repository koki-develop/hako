//! What a Bot is to begin with as its time came. Hako has the schedules and the clock, and
//! says what each Bot did not read yet ([`Due`]). In here is how far each of these got, so
//! that a Bot gets each once, whatever Hako says again.

use std::collections::HashMap;

use crate::claude::Says;
use crate::conversation::News;
use crate::messages::Due;

#[derive(Default)]
pub struct Dues {
    /// The ones that Hako last said there are, by the Bots, in the order it has them.
    of: HashMap<String, Vec<(Due, State)>>,
    /// How many messages each Bot that is at one of these sent to others for it, besides
    /// first replies.
    sent: HashMap<String, usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waits,
    /// Its Claude Code has it, and did not get to it.
    Handed,
    /// It got to it, or dropped it. Hako is told so, and leaves it out from then on.
    Over,
}

impl Dues {
    /// These are all there are for the Bot. One that it has already stays so.
    pub fn are(&mut self, bot: &str, all: Vec<Due>) {
        let before = self.of.remove(bot).unwrap_or_default();
        let known = |due: &Due| before.iter().find(|(known, _)| known.id == due.id);
        let now = all.into_iter().map(|due| {
            let state = known(&due).map_or(State::Waits, |(_, state)| *state);
            (due, state)
        });
        let now: Vec<_> = now.collect();
        if !now.is_empty() {
            self.of.insert(bot.into(), now);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.of.is_empty()
    }

    pub fn bots(&self) -> impl Iterator<Item = &String> {
        self.of.keys()
    }

    /// Whether there is one that the Bot did not get to.
    pub fn is_any(&self, bot: &str) -> bool {
        let of = self.of.get(bot);
        of.is_some_and(|all| all.iter().any(|(_, state)| *state != State::Over))
    }

    /// Takes the next one that the Bot is to get.
    pub fn next(&mut self, bot: &str) -> Option<Due> {
        let mut all = self.of.get_mut(bot)?.iter_mut();
        let (due, state) = all.find(|(_, state)| *state == State::Waits)?;
        *state = State::Handed;
        Some(due.clone())
    }

    pub fn hear(&mut self, bot: &str, news: &News) {
        match news {
            News::Says(Says::Began(id)) if self.is_over(bot, id) => {
                self.sent.insert(bot.into(), 0);
            }
            // The user stopped it before that.
            News::Says(Says::Dropped(id)) => {
                self.is_over(bot, id);
            }
            News::Says(Says::Answered(_) | Says::MakesWay) => {
                self.sent.remove(bot);
            }
            News::Over(_) => {
                self.sent.remove(bot);
                for (_, state) in self.of.get_mut(bot).into_iter().flatten() {
                    if *state == State::Handed {
                        *state = State::Waits;
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether the Bot had this one, and was not done with it.
    fn is_over(&mut self, bot: &str, id: &str) -> bool {
        let mut all = self.of.get_mut(bot).into_iter().flatten();
        let found = all.find(|(due, state)| due.id == id && *state == State::Handed);
        found.is_some_and(|(_, state)| {
            *state = State::Over;
            true
        })
    }

    /// How many messages the Bot sent for the one that it is at, if it is at one.
    pub fn sent(&mut self, bot: &str) -> Option<&mut usize> {
        self.sent.get_mut(bot)
    }

    pub fn delete(&mut self, bot: &str) {
        self.of.remove(bot);
        self.sent.remove(bot);
    }
}
