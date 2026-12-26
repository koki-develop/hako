//! What runs in the app Hako Bots.
//!
//! The one inside Hako.app only becomes the copy of it outside, whose path it is
//! given. That copy does the work: macOS takes whatever runs inside Hako.app for
//! Hako. The copy is where a command of a Bot can change it, so Hako does not
//! start it itself: whatever it was changed to would have what Hako may do.
//!
//! It works for as long as its input is open, which Hako's end closes. It takes some
//! seconds to end after that, and a Hako that is opened again meanwhile has another one.
//! So each waits for the one before, or there would be two Claude Codes in one
//! conversation.

use std::fs::{File, TryLockError};
use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use std::{env, io, thread};

use crate::Runner;
use crate::messages::{self, Rest};
use crate::permissions::{self, Permissions};
use crate::process::PATIENCE;

/// How long to wait for the one before to end, which takes [`PATIENCE`] and a second at
/// most, and longer on a busy Mac.
const TURN: Duration = Duration::from_secs(10);

/// How long to wait before looking again whether it did.
const GLANCE: Duration = Duration::from_millis(50);

/// Why Hako Bots ended, which it says with the code it exits with.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum Why {
    /// Its input was closed.
    Closed = 0,
    UnknownRequest = 10,
    Unheard = 11,
    /// macOS no longer has what it takes. It is not public.
    NoWayToLetGo = 12,
    NoCopy = 13,
    /// `check-bundle.sh` looks for this one.
    InsideAnApp = 14,
    NotItsOwn = 15,
    /// The one before it still ran.
    NotAlone = 16,
}

impl Why {
    const ALL: [Why; 8] = [
        Why::Closed,
        Why::UnknownRequest,
        Why::Unheard,
        Why::NoWayToLetGo,
        Why::NoCopy,
        Why::InsideAnApp,
        Why::NotItsOwn,
        Why::NotAlone,
    ];

    pub fn of(code: i32) -> Option<Why> {
        Why::ALL.into_iter().find(|why| *why as i32 == code)
    }

    /// For the record.
    pub fn text(self) -> &'static str {
        match self {
            Why::Closed => "it was no longer needed",
            Why::UnknownRequest => "it was asked for something it does not know",
            Why::Unheard => "nobody took what it said",
            Why::NoWayToLetGo => "macOS has no way to keep the permissions of Hako from it",
            Why::NoCopy => "the copy of it could not be started",
            Why::InsideAnApp => "it was started inside another app",
            Why::NotItsOwn => "it was started with the permissions of another app",
            Why::NotAlone => "the one before it did not end",
        }
    }
}

impl From<Why> for ExitCode {
    fn from(why: Why) -> ExitCode {
        ExitCode::from(why as u8)
    }
}

pub fn run() -> Why {
    let Some(permissions) = Permissions::of_macos() else {
        return Why::NoWayToLetGo;
    };
    match env::args_os().nth(1) {
        Some(copy) => {
            permissions.become_without(Path::new(&copy));
            Why::NoCopy
        }
        None if permissions::inside_an_app() => Why::InsideAnApp,
        None if !permissions.are_its_own() => Why::NotItsOwn,
        None => work(),
    }
}

/// The lock that one Hako Bots at a time has, for as long as it runs, once it is the turn
/// of this one. It is of a file beside the app. No process that this one starts gets it:
/// Rust opens each file so that it closes as another program starts.
fn turn() -> Option<File> {
    let path = permissions::executable()?;
    // Out of `Hako Bots.app/Contents/MacOS/hako-bots`.
    let folder = path.ancestors().nth(4)?;
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join("running"))
        .ok()?;
    let since = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Some(lock),
            Err(TryLockError::WouldBlock) if since.elapsed() < TURN => thread::sleep(GLANCE),
            Err(_) => return None,
        }
    }
}

fn work() -> Why {
    let Some(_turn) = turn() else {
        return Why::NotAlone;
    };
    let (messages, to_say) = channel();
    let runner = Runner::new(messages);
    let (over, ended) = channel();

    let unheard = over.clone();
    thread::spawn(move || {
        for message in to_say {
            if messages::write(io::stdout(), &message).is_err() {
                let _ = unheard.send(Why::Unheard);
                return;
            }
        }
    });

    let asked = runner.clone();
    thread::spawn(move || {
        let rest = messages::read_each(io::stdin(), |request| asked.ask(request));
        let _ = over.send(match rest {
            Rest::Closed => Why::Closed,
            Rest::CutOff | Rest::Unknown => Why::UnknownRequest,
        });
    });

    // Neither thread is waited for: one can still have much to do, or wait for
    // someone to read.
    let why = ended.recv().unwrap_or(Why::Closed);
    // Nor is the end of every Claude Code, once it was killed and had a moment
    // to be gone.
    let (gone, all_gone) = channel();
    thread::spawn(move || {
        runner.end();
        let _ = gone.send(());
    });
    let _ = all_gone.recv_timeout(PATIENCE + Duration::from_secs(1));
    why
}
