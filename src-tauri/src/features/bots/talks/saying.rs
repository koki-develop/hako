//! What the user says to a Bot: how it gets there, how it comes back when it did not, and
//! what they attach and write before that.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io, mem};

use hako_runner::keep;
use hako_runner::messages::Ask;

use super::super::asked::Became;
use super::super::attach::Found;
use super::super::conversation::question::Answer;
use super::super::picture::About as Size;
use super::super::said::{self, Image, Part};
use super::super::trouble::Trouble;
use super::super::waiting;
use super::workers::{self, bot_of};
use super::{ATTACHED, All, GO_ON, Returned, Stage, State, Talk, Talks, new_uuid};

impl Talks {
    /// The user wants a Bot or a worker to go on that something kept from it. Where it
    /// broke off, it has to be told so, unless there is something else that it is to read.
    /// The workers that stopped with Hako go on with their Bot.
    pub fn go_on(&self, id: &str) -> io::Result<()> {
        let failed = {
            let all = self.lock();
            let left = workers::left(id, &all.talks);
            let left = left
                .into_iter()
                .filter(|(_, trouble)| trouble.goes_on.is_some());
            let mut failed: Vec<_> = left.map(|(id, _)| id.to_string()).collect();
            let talk = all.talks.get(id);
            let talk = talk
                .filter(|talk| talk.failure.is_some() || matches!(talk.state(), State::Failed(_)));
            talk.map(|talk| {
                // The Bot hears that they go on before it does.
                failed.extend(talk.failure.is_some().then(|| id.to_string()));
                failed
            })
        };
        if let Some(failed) = failed {
            for id in &failed {
                self.have_go_on(id)?;
            }
            self.start_for(bot_of(id), &failed);
            return Ok(());
        }
        let signs_in = {
            let all = self.lock();
            match all.talks.get(id) {
                Some(talk) if talk.is_signed_out(talk.conversation.as_ref()) => !talk.is_signed_in,
                _ => {
                    drop(all);
                    return self.open(id);
                }
            }
        };
        if signs_in {
            self.sign_in(id);
        } else {
            // For another one.
            self.say_again(id);
        }
        Ok(())
    }

    pub(super) fn have_go_on(&self, id: &str) -> io::Result<()> {
        let said = new_uuid()?;
        self.act(id, |talk, ask| {
            talk.waiting.go_on();
            let failure = talk.failure.as_ref();
            let broke_off =
                talk.cut_off || talk.is_left || failure.is_some_and(Trouble::is_in_the_middle);
            let changes = if broke_off && !talk.waiting.is_any_next() {
                talk.waiting.say(&said, vec![GO_ON.into()], false);
                talk.says(&said, &[GO_ON.into()])
            } else {
                Vec::new()
            };
            talk.try_again();
            talk.give(&self.0.pictures, ask);
            changes
        });
        Ok(())
    }

    /// The user says something, which is in the queue while the Bot is at work. When it
    /// `answers` what the Bot waits for, it is read at once. False when it is not said, as
    /// the Bot was not opened.
    pub fn say(&self, id: &str, parts: &[Part], answers: bool) -> io::Result<bool> {
        let said = new_uuid()?;
        // Claude Code reads a command only once the answer it works on is over.
        let answers = answers && !said::text(parts).starts_with('/');
        self.renew();
        let mut is_said = false;
        let look = (id == bot_of(id)).then(|| self.look(id)).flatten();
        self.act(id, |talk, ask| {
            if talk.is_over() || talk.worker.as_ref().is_some_and(|hand| hand.is_unread) {
                return Vec::new();
            }
            is_said = true;
            self.0.drafts.sent(id, parts);
            talk.held = None;
            let answered = if answers {
                mem::take(&mut talk.asks)
            } else {
                Vec::new()
            };
            // What is said in the middle of something is for the one that is at it.
            let goes_by_another = look.is_some() && talk.goes_by.is_some() && talk.goes_by != look;
            let is_outdated = goes_by_another && !talk.has_next() && answered.is_empty();
            if is_outdated || talk.is_signed_out(talk.conversation.as_ref()) {
                talk.make_way(ask);
            }
            let waits = talk.is_at_work() && answered.is_empty();
            let mut changes = if talk.waiting.say(&said, parts.to_vec(), waits) {
                talk.says(&said, parts)
            } else {
                Vec::new()
            };
            talk.try_again();
            talk.give(&self.0.pictures, ask);
            // After it, as Claude goes on with what it has once these are answered.
            for question in answered {
                let line = question.answer(&Answer::Reply);
                ask(Ask::Send { line });
                changes.extend(talk.is_over_with(&question, question.answered(&Answer::Reply)));
            }
            changes
        });
        if is_said {
            self.give_up(id);
            self.start(id);
        }
        Ok(is_said)
    }

    /// The user goes on with the Bot, so that it no longer has to show what no worker can
    /// go on with.
    pub(super) fn give_up(&self, id: &str) {
        let mut all = self.lock();
        let left = workers::left(id, &all.talks).into_iter();
        let over = left.filter(|(_, trouble)| trouble.goes_on.is_none());
        let over: Vec<_> = over.map(|(id, _)| id.to_string()).collect();
        for id in over {
            self.change(&mut all, &id, |talk, _| {
                talk.is_left = false;
                Vec::new()
            });
        }
    }

    /// Where Claude Code has the conversations of a Bot, and what it remembered
    /// before a Bot had notes.
    pub(super) fn kept_of(&self, id: &str) -> PathBuf {
        let folder = self.0.bots.folder(id);
        self.0.means.logs.join(keep::project_of(&folder))
    }

    /// Has the Bot read all of the queue at once, and leave what it does for that.
    pub fn read_now(&self, id: &str) -> io::Result<()> {
        let asked = new_uuid()?;
        self.act(id, |talk, ask| {
            talk.waiting.go_on();
            talk.try_again();
            talk.give(&self.0.pictures, ask);
            if !talk.waiting.is_any_next() {
                return Vec::new();
            }
            // Before it, as a command would count as failed after it.
            let mut changes = Vec::new();
            for question in mem::take(&mut talk.asks) {
                let line = question.answer(&Answer::Reply);
                ask(Ask::Send { line });
                changes.extend(talk.is_over_with(&question, question.answered(&Answer::Reply)));
            }
            if talk.busy {
                let line = waiting::read_now(&asked);
                ask(Ask::Send { line });
            }
            changes
        });
        self.start(id);
        Ok(())
    }

    /// Stops the Bot. What it did not read goes back to the user.
    pub fn stop(&self, id: &str) -> io::Result<()> {
        let asked = new_uuid()?;
        self.act(id, |talk, ask| match talk.stage {
            Stage::On if talk.is_at_work() => {
                talk.stopped = true;
                // Claude Code could go on with the queue once it has an answer. The last
                // one goes back first, as each comes above what is in the box.
                let mut changes = Vec::new();
                if !talk.asks.is_empty() {
                    for (at, text) in talk.waiting.queue().to_vec().iter().enumerate().rev() {
                        let request = format!("{asked}-{at}");
                        let (line, back) = talk.waiting.take_one(&text.id, true, request);
                        if let Some(line) = line {
                            ask(Ask::Send { line });
                        }
                        changes.extend(talk.get_back(back));
                    }
                }
                // Before it stops, as a command would not count as refused after that.
                for question in mem::take(&mut talk.asks) {
                    let line = question.stop();
                    ask(Ask::Send { line });
                    changes.extend(talk.is_over_with(&question, question.became(Became::Skipped)));
                }
                let (line, back) = talk.waiting.stop(asked);
                ask(Ask::Send { line });
                changes.extend(talk.get_back(back));
                changes
            }
            Stage::Preparing => {
                let back = talk.waiting.take_all();
                talk.get_back(back)
            }
            _ => Vec::new(),
        });
        Ok(())
    }

    /// Takes the text with the ID `said` out of the queue, unless the Bot reads it
    /// before. The user gets it `back`, or does not want it any more.
    pub fn take_out(&self, id: &str, said: &str, back: bool) -> io::Result<()> {
        let asked = new_uuid()?;
        self.act(id, |talk, ask| {
            let (line, back) = talk.waiting.take_one(said, back, asked);
            if let Some(line) = line {
                ask(Ask::Send { line });
            }
            talk.get_back(back)
        });
        Ok(())
    }

    /// What the user has written to each Bot and not sent, and what goes back there. No
    /// change of either is between the two.
    pub fn written(&self) -> (HashMap<String, Vec<Part>>, HashMap<String, Vec<Returned>>) {
        let all = self.lock();
        (self.0.drafts.all(), returned(&all))
    }

    /// Keeps what the user has written and not sent. The page took back all up to the one
    /// with the number `took`, which is in it now.
    pub fn write_draft(&self, id: &str, draft: Vec<Part>, took: Option<u64>) {
        let mut all = self.lock();
        // It can be gone by now, and would leave a file.
        let bot = bot_of(id);
        if all.deleting.contains_key(bot) || !self.0.bots.has(bot) {
            return;
        }
        self.0.drafts.write(id, draft);
        if let (Some(number), Some(talk)) = (took, all.talks.get_mut(id)) {
            talk.returned.retain(|returned| returned.number > number);
            self.keep(id, talk);
        }
    }

    /// Hako quits.
    pub fn write_drafts(&self) {
        self.0.drafts.write_all();
    }

    /// Has the file hold what is lost otherwise when Hako ends now.
    pub(super) fn keep(&self, id: &str, talk: &Talk) {
        let (said, back) = talk.waiting.if_it_ended();
        let returned = talk.returned.iter().map(|returned| returned.parts.clone());
        self.0.drafts.keep(id, said, returned.chain(back).collect());
    }

    /// There is nothing in the box to write in to a Bot or a worker. What is on its way there
    /// comes after that.
    pub fn is_empty(&self, id: &str) {
        self.act(id, |talk, _| {
            if talk.returned.is_empty() {
                talk.held = None;
            }
            Vec::new()
        });
    }

    /// What was found of something that the user attaches, as a part of what they say. None
    /// when it is no image and has no file.
    pub fn attach(&self, Found { path, image }: Found) -> io::Result<Option<Part>> {
        if let Some(image) = image {
            let id = new_uuid()?;
            if let Some(Size { width, height, .. }) = self.0.pictures.attach(&id, &image)? {
                return Ok(Some(Part::Image(Image {
                    id,
                    path,
                    width,
                    height,
                })));
            }
        }
        Ok(path.map(|path| Part::File(said::File { path })))
    }

    /// Keeps what is in a file that is nowhere for the Bot or the worker with this ID, for
    /// as long as the Bot is there: Claude Code only gets to know where the file is.
    pub fn keep_file(&self, id: &str, name: &str, data: &[u8]) -> io::Result<Part> {
        let bot = bot_of(id);
        let bots = self.0.bots.all()?.unwrap_or_default();
        // It can be gone by now, and its folder would be there again.
        if !bots.iter().any(|known| known.id == bot) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "the Bot is gone"));
        }
        let folder = self.0.bots.folder(bot).join(ATTACHED).join(new_uuid()?);
        fs::create_dir_all(&folder)?;
        let name = Path::new(name).file_name().unwrap_or(ATTACHED.as_ref());
        let file = folder.join(name);
        fs::write(&file, data)?;
        let path = file.to_string_lossy().into_owned();
        Ok(Part::File(said::File { path }))
    }

    /// The image with this ID and its form, which is attached or in a conversation.
    pub fn picture(&self, id: &str) -> Option<(&'static str, Vec<u8>)> {
        self.0.pictures.read(id)
    }
}

/// What the user gets back and the page did not take yet, by the IDs of the Bots.
pub(super) fn returned(all: &All) -> HashMap<String, Vec<Returned>> {
    let talks = all.talks.iter();
    let talks = talks.filter(|(_, talk)| !talk.returned.is_empty());
    talks
        .map(|(id, talk)| (id.clone(), talk.returned.clone()))
        .collect()
}
