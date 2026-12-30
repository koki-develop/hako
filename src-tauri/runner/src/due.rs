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

    /// Whether the Bot began with one of these.
    pub fn hear(&mut self, bot: &str, news: &News) -> bool {
        match news {
            News::Says(Says::Began(id)) => return self.is_over(bot, id),
            // The user stopped it before that.
            News::Says(Says::Dropped(id)) => {
                self.is_over(bot, id);
            }
            News::Over(_) => {
                for (_, state) in self.of.get_mut(bot).into_iter().flatten() {
                    if *state == State::Handed {
                        *state = State::Waits;
                    }
                }
            }
            _ => {}
        }
        false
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

    pub fn delete(&mut self, bot: &str) {
        self.of.remove(bot);
    }
}
