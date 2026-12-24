//! Deletes a Bot: its conversations and what it remembers, those of its workers, and
//! its folder, which goes to the Trash. What the workers made is the user's own, so
//! their worktrees and branches stay.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::PoisonError;
use std::time::Duration;

use hako_runner::keep;
use hako_runner::messages::{Ask, Event, Numbered, What, Worker};

use super::{Talks, Told, request, row};

/// How long to wait for all to stop. Hako Bots kills what does not within some seconds.
const PATIENCE: Duration = Duration::from_secs(30);

/// A Bot that is being deleted. It is in no list any more, and nothing can be asked of it.
#[derive(Default)]
pub(super) struct Going {
    /// The conversations that did not say yet that they do not run.
    run: HashSet<String>,
    workers: Vec<Worker>,
}

impl Going {
    pub(super) fn hear(&mut self, conversation: &str, what: What) {
        match what {
            What::NotRunning
            | What::Happened(Numbered {
                event: Event::Ended(_) | Event::NotStarted(_),
                ..
            }) => {
                self.run.remove(conversation);
            }
            What::Happened(Numbered {
                event: Event::Workers(workers),
                ..
            }) => self.workers = workers,
            _ => {}
        }
    }

    /// Hako Bots ended, and all that ran in it.
    pub(super) fn is_over(&mut self) {
        self.run.clear();
    }
}

impl Talks {
    /// Deletes a Bot, which takes some seconds when it or a worker runs. When that fails,
    /// it is in the list again, with what is left of it.
    pub fn delete(&self, id: &str) -> Result<(), String> {
        let bot = self.bot(id).map_err(|error| error.to_string())?;
        {
            let mut all = self.lock();
            if all.deleting.contains_key(id) {
                return Ok(());
            }
            let going = Going {
                workers: bot.workers,
                ..Going::default()
            };
            all.deleting.insert(id.into(), going);
            all.talks.remove(id);
            if all.view.shows(id) {
                all.view.open = None;
            }
            (self.0.tell)(id, Told::Gone);
        }
        let deleted = self
            .stop_all(id)
            .and_then(|workers| self.delete_files(id, &workers));
        self.lock().deleting.remove(id);
        if deleted.is_err() {
            if let Err(error) = self.read(id) {
                log::error!("failed to read what is left of a Bot: {error}");
            }
            if let Ok(bot) = self.bot(id) {
                let all = self.lock();
                let row = all.talks.get(id).map_or(row(&bot), |talk| talk.row.clone());
                (self.0.tell)(id, Told::Row(row));
            }
        }
        deleted
    }

    /// Stops the Bot and then its workers, as it starts none after that. Gives all that
    /// it had.
    fn stop_all(&self, id: &str) -> Result<Vec<Worker>, String> {
        self.stop_and_wait(id, [id.to_string()].into())?;
        let workers = match self.lock().deleting.get(id) {
            Some(going) => going.workers.clone(),
            None => Vec::new(),
        };
        let conversations = workers
            .iter()
            .map(|worker| format!("{id}/w{}", worker.number));
        self.stop_and_wait(id, conversations.collect())?;
        Ok(workers)
    }

    /// Each one answers that it ended, or that it does not run.
    fn stop_and_wait(&self, id: &str, conversations: HashSet<String>) -> Result<(), String> {
        let mut all = self.lock();
        let super::All {
            hako_bots: Some((_, ask)),
            deleting,
            ..
        } = &mut *all
        else {
            return Ok(());
        };
        let Some(going) = deleting.get_mut(id) else {
            return Ok(());
        };
        for conversation in &conversations {
            ask(request(conversation, Ask::Stop));
        }
        going.run = conversations;
        let runs = |all: &mut super::All| {
            let going = all.deleting.get(id);
            going.is_some_and(|going| !going.run.is_empty())
        };
        let stopped = &self.0.stopped;
        let waited = stopped.wait_timeout_while(all, PATIENCE, runs);
        let mut waited = waited.unwrap_or_else(PoisonError::into_inner);
        if runs(&mut waited.0) {
            return Err("it did not stop".into());
        }
        Ok(())
    }

    fn delete_files(&self, id: &str, workers: &[Worker]) -> Result<(), String> {
        let means = &self.0.means;
        let folder = self.0.bots.folder(id);
        let bot = self.bot(id).map_err(|error| error.to_string())?;
        // Claude Code has nothing of one that nobody talked to.
        if !bot.sessions.is_empty() {
            (means.forget)(&folder)?;
        }
        // The user can have conversations of their own in the folders of the workers.
        for session in workers.iter().flat_map(|worker| &worker.sessions) {
            delete_conversation(&means.logs, session)
                .map_err(|error| format!("failed to delete a conversation: {error}"))?;
        }
        if folder.exists() {
            (means.trash)(&folder)?;
        }
        self.0.bots.remove(id).map_err(|error| error.to_string())
    }
}

/// Deletes the conversation with this ID, and the folder beside it with what was too
/// long for it.
fn delete_conversation(logs: &Path, session: &str) -> io::Result<()> {
    // Anything else could be the name of another folder.
    if !is_id(session) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    while let Some(file) = keep::find(logs, session)? {
        let more = file.with_extension("");
        if more.is_dir() {
            fs::remove_dir_all(more)?;
        }
        fs::remove_file(file)?;
    }
    Ok(())
}

/// Whether it is a UUID, as Claude Code has for each of its conversations.
fn is_id(session: &str) -> bool {
    session.len() == 36
        && session
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn deletes_one_conversation_and_no_other() {
        let logs = Folder::new();
        let id = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
        let other = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a51";
        for id in [id, other] {
            fs::create_dir_all(logs.join(format!("-a/{id}/tool-results"))).unwrap();
            fs::write(logs.join(format!("-a/{id}.jsonl")), "").unwrap();
        }
        delete_conversation(logs.path(), id).unwrap();
        delete_conversation(logs.path(), id).unwrap();
        assert!(!logs.join(format!("-a/{id}")).exists());
        assert_eq!(keep::find(logs.path(), id).unwrap(), None);
        assert!(logs.join(format!("-a/{other}/tool-results")).is_dir());
        assert!(keep::find(logs.path(), other).unwrap().is_some());

        for id in ["", ".", "..", "../-a", "*"] {
            assert!(delete_conversation(logs.path(), id).is_err(), "{id}");
        }
        assert!(logs.join("-a").is_dir());
    }
}
