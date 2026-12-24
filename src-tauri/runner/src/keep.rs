//! Keeps the conversations of the Bots from being deleted. Claude Code deletes
//! the ones that nobody went on with for a month, by the time of their files,
//! whenever one of it runs. Those of Hako do not ([`KEEPS_ALL`]), but the user can have
//! one of their own. It sets the time to now whenever it writes, so it is moved ahead
//! after that. The long outputs of commands, which it has in files of their own for
//! itself to look up, are left to go.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use serde::Deserialize;

const YEAR: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// The setting that has the Claude Codes of Hako delete nothing by its age, and its value.
/// It would be what the user has of their own as well: the conversations and plans of a
/// month ago, once a Bot is opened. Claude Code takes the last `--settings` alone, so it
/// goes in each.
pub const KEEPS_ALL: (&str, u32) = ("cleanupPeriodDays", 100 * 365);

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

/// Whether the file of a conversation has more than what Claude Code notes for itself.
/// It has a file a moment before what was said first is in it.
pub fn is_anything_said(file: &Path) -> io::Result<bool> {
    #[derive(Deserialize)]
    struct Line {
        r#type: String,
    }
    for line in BufReader::new(File::open(file)?).split(b'\n') {
        // The last one can be cut off.
        if let Ok(Line { r#type }) = serde_json::from_slice(&line?)
            && matches!(r#type.as_str(), "user" | "assistant")
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The name of the folder that Claude Code has for its conversations in `folder`. It has a
/// dash for all but letters and digits, each unit of UTF-16 on its own.
pub fn project_of(folder: &Path) -> String {
    let folder = folder.canonicalize().unwrap_or_else(|_| folder.into());
    let dashes = |char: char| match char {
        'a'..='z' | 'A'..='Z' | '0'..='9' => char.to_string(),
        _ => "-".repeat(char.len_utf16()),
    };
    folder.to_string_lossy().chars().map(dashes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_name_of_the_folder_of_claude_code() {
        let folder = Path::new("/nowhere/Application Support/me.koki.hako/山😀/a1");
        let name = "-nowhere-Application-Support-me-koki-hako-----a1";
        assert_eq!(project_of(folder), name);
    }
}
