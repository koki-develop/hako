//! The executable of the app Hako Bots (`app.rs`).

use std::env;
use std::path::Path;
use std::process::ExitCode;

use hako_runner::{app, worktree};

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    match (arguments.next(), arguments.next()) {
        (Some(what), Some(folder)) if what == worktree::ARGUMENT => {
            worktree::run(Path::new(&folder))
        }
        _ => app::run().into(),
    }
}
