//! What a Bot has Hako do with the Bots, itself among them. The user is not asked, and sees
//! it in the conversation.

use std::io;

use hako_runner::messages::{ChangedBot, Names, NewBot, OfBots, ToBot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::conversation::OfBot;
use super::super::conversation::diff::hunks;
use super::{All, Bot, Row, Talk, Talks, Told, bot, row};

const NO_NAME: &str = "The name is empty, or nothing in it can be seen.";

/// The list is not in these two: Claude Code cuts the middle out of a long error, and the
/// Bot would count as having seen all of it.
pub(super) const NO_BOT: &str = "There is no Bot with this ID. list_bots has them.";
const NOT_SEEN: &str = "Nothing was changed, as its instructions are not what you last saw. \
                        list_bots has them.";

const NOT_READ: &str = "Hako cannot read its conversation, so it cannot be reached.";
const STUCK: &str = "It cannot go on until the user sees to it in its conversation. Nothing was \
                     sent.";

/// What the Bot is told, or why nothing was done.
type Done = Result<String, String>;

/// What the Claude Code of a Bot has of it from when it started.
#[derive(PartialEq, Deserialize, Serialize)]
pub(super) struct Look {
    name: String,
    task: String,
}

impl Look {
    pub(super) fn new(bot: &Bot, task: &str) -> Look {
        Look {
            name: bot.name.clone(),
            task: task.into(),
        }
    }
}

/// What became of a change of a Bot.
pub(super) struct Put<T> {
    done: T,
    before: Look,
    after: Look,
    pub(super) row: Row,
}

impl Talks {
    /// Does it for the Bot with the ID `asker`, and says what its conversation is to show.
    pub(super) fn do_for(&self, asker: &str, what: OfBots) -> (Done, Option<Value>) {
        /// What its conversation shows of it.
        fn shown<T: Serialize>((done, did): (Done, Option<T>)) -> (Done, Option<Value>) {
            (done, did.map(|did| json!(did)))
        }
        let done = match what {
            OfBots::List => self.list_for(asker).map(|list| (Ok(list), None)),
            OfBots::Create(new) => self.make_for(asker, new).map(shown),
            OfBots::Update(changed) => self.change_for(asker, changed).map(shown),
            OfBots::ListSchedules => Ok((self.list_schedules(asker), None)),
            OfBots::CreateSchedule(new) => self.make_schedule(asker, new).map(shown),
            OfBots::UpdateSchedule(changed) => self.update_schedule(asker, changed).map(shown),
            OfBots::DeleteSchedule(which) => self.delete_schedule(asker, &which).map(shown),
            // It is asked for elsewhere ([`Talks::may_message`]).
            OfBots::Message(_) => Ok((Err(NO_BOT.into()), None)),
        };
        done.unwrap_or_else(|error| {
            log::error!("failed to do what a Bot wants: {error}");
            (Err(error.to_string()), None)
        })
    }

    /// Whether what the Bot `from` has for another one can get there. It has that one read, as
    /// nothing is known of it until then, and that can take a moment.
    pub(super) fn may_message(&self, from: &str, to: &ToBot) -> Result<Names, String> {
        let failed = |error: io::Error, why: &str| {
            log::error!("a Bot cannot message another one: {error}");
            why.to_string()
        };
        let ToBot { bot, reply } = to;
        self.is_there(bot).map_err(|_| NO_BOT)?;
        self.read(bot).map_err(|error| failed(error, NOT_READ))?;
        // A reply waits for it to go on.
        let is_stuck = |talk: &Talk| talk.failure.is_some();
        if !reply && self.lock().talks.get(bot).is_some_and(is_stuck) {
            return Err(STUCK.into());
        }
        let name = |id| self.bot(id).map(|bot| bot.name);
        let names = name(from).and_then(|from| Ok((from, name(bot)?)));
        let (from, to) = names.map_err(|error| failed(error, NO_BOT))?;
        Ok(Names { from, to })
    }

    fn list_for(&self, asker: &str) -> io::Result<String> {
        let bots = self.0.bots.all()?.unwrap_or_default();
        let mut all = self.lock();
        let mut list = Vec::new();
        for Bot { id, name, .. } in bots {
            if all.deleting.contains_key(&id) {
                continue;
            }
            let task = self.0.bots.task(&id)?;
            let mut is = json!({ "id": id, "name": name, "instructions": task });
            if id == asker {
                is["you"] = true.into();
            }
            list.push(is);
            all.saw(asker, id, task);
        }
        Ok(Value::from(list).to_string())
    }

    fn make_for(&self, asker: &str, new: NewBot) -> io::Result<(Done, Option<OfBot>)> {
        let name = bot::name(&new.name);
        if name.is_empty() {
            return Ok((Err(NO_NAME.into()), None));
        }
        let task = new.instructions.unwrap_or_default();
        let bots = self.0.bots.all()?.unwrap_or_default();
        let same = bots.into_iter().find(|bot| bot.name == name);

        let made = self.0.bots.make(&name, self.free_mark()?, &task)?;
        (self.0.tell)(&made.id, Told::Row(row(&made)));
        let mut text = format!("Made. Its ID is {}.", made.id);
        if let Some(same) = same {
            text.push_str(&format!(
                " There is another one with this name: {}.",
                same.id
            ));
        }
        let did = OfBot {
            bot: made.id.clone(),
            name,
            before: None,
            created: true,
            hunks: hunks("", &task),
        };
        self.lock().saw(asker, made.id, task);
        Ok((Ok(text), Some(did)))
    }

    fn change_for(&self, asker: &str, changed: ChangedBot) -> io::Result<(Done, Option<OfBot>)> {
        let ChangedBot {
            bot: id,
            name,
            instructions,
        } = changed;
        let name = name.map(|name| bot::name(&name));
        if name.as_ref().is_some_and(String::is_empty) {
            return Ok((Err(NO_NAME.into()), None));
        }
        match self.is_there(&id) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok((Err(NO_BOT.into()), None));
            }
            is_there => is_there?,
        }

        let seen = {
            let all = self.lock();
            let asker = all.talks.get(asker);
            asker.and_then(|talk| talk.seen.get(&id).cloned())
        };
        let put = self.put(&id, |bot, task| {
            // It writes all of it, and can have missed what the user changed.
            let is_known = task.is_empty() || seen.as_ref() == Some(task);
            match instructions {
                Some(new) if !is_known && new != *task => return false,
                Some(new) => *task = new,
                None => {}
            }
            if let Some(name) = name {
                bot.name = name;
            }
            true
        })?;
        let Put {
            done,
            before,
            after,
            ..
        } = put;
        if !done {
            return Ok((Err(NOT_SEEN.into()), None));
        }
        if before == after {
            return Ok((Ok("It is so already.".into()), None));
        }
        let did = OfBot {
            bot: id.clone(),
            before: (before.name != after.name).then_some(before.name),
            name: after.name,
            created: false,
            hunks: hunks(&before.task, &after.task),
        };
        if before.task != after.task {
            self.lock().saw(asker, id, after.task);
        }
        Ok((Ok("Changed.".into()), Some(did)))
    }

    /// Changes something of the Bot with this ID and what it is to do, whoever wants that,
    /// and has it known.
    pub(super) fn put<T>(
        &self,
        id: &str,
        change: impl FnOnce(&mut Bot, &mut String) -> T,
    ) -> io::Result<Put<T>> {
        let written = self.0.bots.set_up(id, |bot, task| {
            let before = Look::new(bot, task);
            let done = change(bot, task);
            // Without a text, there is no file.
            if task.trim().is_empty() {
                task.clear();
            }
            (done, before, Look::new(bot, task))
        });
        // One of the two can be written also when the other could not.
        let bot = self.bot(id)?;
        let mut all = self.lock();
        let row = match all.list.get_mut(id) {
            Some(listed) => {
                listed.row.name = bot.name;
                listed.row.mark = bot.mark;
                listed.row.clone()
            }
            None => row(&bot),
        };
        (self.0.tell)(id, Told::Row(row.clone()));
        let (done, before, after) = written?;
        if before.task != after.task {
            (self.0.tell)(id, Told::Task(after.task.clone()));
        }
        Ok(Put {
            done,
            before,
            after,
            row,
        })
    }
}

impl All {
    /// The Bot `asker` gets to see what the one with this ID is to do.
    fn saw(&mut self, asker: &str, id: String, task: String) {
        if let Some(talk) = self.talks.get_mut(asker) {
            talk.seen.insert(id, task);
        }
    }
}
