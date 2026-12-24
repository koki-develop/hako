//! Keeps the conversations of the Bots from being deleted. Claude Code deletes
//! the ones that nobody went on with for a month, by the time of their files,
//! whenever one of it runs: the user's own too. It sets the time to now whenever
//! it writes, so it is moved ahead after that. The long outputs of commands, which
//! it has in files of their own for itself to look up, are left to go.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

const YEAR: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// The conversations to keep, by their IDs in Claude Code, and the folder that it
/// has them in.
/// There is nobody to tell when it fails, and it is tried again after the next answer.
#[derive(Clone, Default)]
pub struct Keeper(Arc<Mutex<HashMap<String, PathBuf>>>);

impl Keeper {
    /// Also from now on.
    pub fn keep(&self, logs: &Path, session: &str) {
        self.lock().insert(session.into(), logs.into());
        let _ = keep(logs, session);
    }

    /// Once no Claude Code runs any more, which can still write as it ends.
    pub fn keep_all(&self) {
        for (session, logs) in self.lock().iter() {
            let _ = keep(logs, session);
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, PathBuf>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Keeps a conversation, until something is said in it. One in which nothing was said yet
/// has no file.
pub fn keep(logs: &Path, session: &str) -> io::Result<()> {
    find(logs, session)?.map_or(Ok(()), |file| {
        File::open(file)?.set_modified(SystemTime::now() + YEAR)
    })
}

/// The file that Claude Code keeps a conversation in, if there is one. There is a
/// folder in `logs` for each folder that a Claude Code worked in.
pub fn find(logs: &Path, session: &str) -> io::Result<Option<PathBuf>> {
    let name = format!("{session}.jsonl");
    let folders = match fs::read_dir(logs) {
        Ok(folders) => folders,
        // Before the first conversation.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    for folder in folders {
        let file = folder?.path().join(&name);
        if file.is_file() {
            return Ok(Some(file));
        }
    }
    Ok(None)
}
