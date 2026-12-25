//! The Bots of Hako, which work in Claude Code. A build has them only with the
//! feature `bots` (`Cargo.toml`), so all that is for them alone is in here. Only
//! `screen.rs` has Tauri types.
//!
//! They run in an app of their own, Hako Bots, which is a package of its own,
//! `runner/`.

pub mod attach;
pub mod bot;
pub mod claude_code;
mod commands;
pub mod conversation;
pub mod hako_bots;
pub mod holdup;
mod instructions;
pub mod login_shell;
mod markdown;
mod memories;
mod news;
mod notices;
pub mod picture;
pub mod said;
pub mod screen;
pub mod sign_in;
pub mod talks;
mod trash;
pub mod trouble;
mod waiting;
mod words;

use std::fs::File;
use std::io;
use std::path::Path;

/// Waits for the lock of `folder`, which is a file in it. It is let go of as it
/// is dropped, and by macOS when Hako ends before that.
fn lock(folder: &Path) -> io::Result<File> {
    // What is in it stays, in case it is a link to something else.
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join("lock"))?;
    lock.lock()?;
    Ok(lock)
}
