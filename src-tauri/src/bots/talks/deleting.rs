//! Deletes a Bot: its folder, which goes to the Trash, and what Claude Code keeps of it
//! and its workers: the conversations, and what it remembers. What the workers made is
//! the user's own, so their worktrees and branches stay.
//!
//! `claude purge` is not for this. Where a folder above is in a git repository, as with
//! one for the settings in the home folder, it deletes what the user has there as well.
//! All that stays without it is an entry with the path of the folder in `~/.claude.json`,
//! which is the user's file too.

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
        let going = self.lock().deleting.remove(id);
        if deleted.is_err() {
            if let Some(going) = going {
                self.write(id, |bot| bot.workers = going.workers);
            }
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

    /// What most likely fails comes first, while there is still all of the rest.
    fn delete_files(&self, id: &str, workers: &[Worker]) -> Result<(), String> {
        let bot = self.bot(id).map_err(|error| error.to_string())?;
        let folder = self.0.bots.folder(id);
        let kept = self.0.means.logs.join(project_of(&folder));
        if folder.exists() {
            (self.0.means.trash)(&folder)?;
        }
        let of_workers = workers.iter().flat_map(|worker| &worker.sessions);
        for session in bot.sessions.iter().chain(of_workers) {
            delete_conversation(&self.0.means.logs, session)
                .map_err(|error| format!("failed to delete a conversation: {error}"))?;
        }
        // With what it remembers, and what it said while it stopped.
        delete_folder(&kept)
            .and_then(|()| self.0.bots.remove(id))
            .map_err(|error| error.to_string())
    }
}

/// The name of the folder in `logs` that is of the work in `folder`. Claude Code has a dash
/// there for all but letters and digits, each unit of UTF-16 on its own.
fn project_of(folder: &Path) -> String {
    let folder = folder.canonicalize().unwrap_or_else(|_| folder.into());
    let dashes = |char: char| match char {
        'a'..='z' | 'A'..='Z' | '0'..='9' => char.to_string(),
        _ => "-".repeat(char.len_utf16()),
    };
    folder.to_string_lossy().chars().map(dashes).collect()
}

/// Deletes the conversation with this ID, and what there is of it elsewhere: what was too
/// long for it, the list of what is to be done, and the files as they were before it
/// changed them. The user can have conversations of their own in the same folder.
fn delete_conversation(logs: &Path, session: &str) -> io::Result<()> {
    // Anything else could be the name of another folder.
    if !is_id(session) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    while let Some(file) = keep::find(logs, session)? {
        delete_folder(&file.with_extension(""))?;
        fs::remove_file(file)?;
    }
    for more in ["../file-history", "../tasks"] {
        delete_folder(&logs.join(more).join(session))?;
    }
    Ok(())
}

fn delete_folder(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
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
        let home = Folder::new();
        let logs = &home.join("projects");
        let id = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
        let other = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a51";
        for id in [id, other] {
            fs::create_dir_all(logs.join(format!("-a/{id}/tool-results"))).unwrap();
            fs::write(logs.join(format!("-a/{id}.jsonl")), "").unwrap();
            fs::create_dir_all(home.join(format!("tasks/{id}"))).unwrap();
            fs::create_dir_all(home.join(format!("file-history/{id}"))).unwrap();
        }
        delete_conversation(logs, id).unwrap();
        delete_conversation(logs, id).unwrap();
        assert!(!logs.join(format!("-a/{id}")).exists());
        for more in ["tasks", "file-history"] {
            assert!(!home.join(format!("{more}/{id}")).exists());
            assert!(home.join(format!("{more}/{other}")).exists());
        }
        assert_eq!(keep::find(logs, id).unwrap(), None);
        assert!(logs.join(format!("-a/{other}/tool-results")).is_dir());
        assert!(keep::find(logs, other).unwrap().is_some());

        for id in ["", ".", "..", "../-a", "*"] {
            assert!(delete_conversation(logs, id).is_err(), "{id}");
        }
        assert!(logs.join("-a").is_dir() && home.join("tasks").is_dir());
    }

    #[test]
    fn finds_what_claude_code_keeps_of_a_folder() {
        let folder = Path::new("/nowhere/Application Support/me.koki.hako/山😀/a1");
        let name = "-nowhere-Application-Support-me-koki-hako-----a1";
        assert_eq!(project_of(folder), name);
    }
}
