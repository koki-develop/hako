//! Whether the user lets Hako have the Finder do things. macOS shows a question of
//! its own once, and keeps the answer in System Settings. Asking macOS for it has
//! been seen to never return (https://developer.apple.com/forums/thread/666528), so
//! a process of its own asks, which ends after a while (`asking.rs`).

use std::process::ExitStatus;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use super::{asking, platform};

/// Has the process say what the user chose, by what it ends with.
pub const TELL: &str = "--tell-finder";

/// How often, and how long apart, macOS is asked as Hako starts until it tells.
const TRIES: usize = 20;
const BETWEEN_TRIES: Duration = Duration::from_secs(3);

/// What the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Finder {
    NotAskedYet,
    Denied,
    Allowed,
}

impl Finder {
    /// What the process ends with. Others mean that it failed.
    pub fn code(self) -> i32 {
        match self {
            Self::NotAskedYet => 20,
            Self::Denied => 21,
            Self::Allowed => 22,
        }
    }

    fn of(status: ExitStatus) -> Option<Self> {
        [Self::NotAskedYet, Self::Denied, Self::Allowed]
            .into_iter()
            .find(|finder| status.code() == Some(finder.code()))
    }
}

/// What macOS said last.
static KNOWN: Mutex<Finder> = Mutex::new(Finder::NotAskedYet);

pub fn known() -> Finder {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks macOS as Hako starts, which can be before the Finder does as the user logs in.
pub fn start() {
    std::thread::spawn(|| {
        for _ in 0..TRIES {
            if look() {
                return;
            }
            std::thread::sleep(BETWEEN_TRIES);
        }
    });
}

/// Asks macOS anew, which takes a moment, so not on the main thread, and says whether it
/// told. It cannot while the Finder does not run: what it said before holds then.
pub fn look() -> bool {
    // One at a time, so that an answer from before does not come last.
    static LOOKING: Mutex<()> = Mutex::new(());
    let _looking = LOOKING.lock().unwrap_or_else(PoisonError::into_inner);
    let finder = match asking::run(TELL) {
        Ok(status) => Finder::of(status).ok_or(format!("it ended with {status}")),
        Err(error) => Err(error.to_string()),
    };
    match finder {
        Ok(finder) => set(finder),
        Err(error) => {
            log::error!("did not find out whether Hako may control the Finder: {error}");
            return false;
        }
    }
    true
}

/// Has macOS ask the user, and remembers what they chose.
pub fn ask() {
    std::thread::spawn(|| match platform::control_finder(true) {
        Ok(finder) => set(finder),
        Err(code) => log::error!("macOS did not ask whether Hako may control the Finder: {code}"),
    });
}

fn set(finder: Finder) {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if *known != finder {
        log::info!("whether Hako may control the Finder is another now: {finder:?}");
        *known = finder;
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    use super::*;

    #[test]
    fn tells_what_the_process_said_from_its_failures() {
        // The code a process ends with is in the second byte.
        let ended = |code: i32| ExitStatus::from_raw(code << 8);
        for finder in [Finder::NotAskedYet, Finder::Denied, Finder::Allowed] {
            assert_eq!(Finder::of(ended(finder.code())), Some(finder));
        }
        // It ended without an answer, panicked, and was stopped by a signal.
        for failed in [ended(0), ended(1), ended(101), ExitStatus::from_raw(14)] {
            assert_eq!(Finder::of(failed), None);
        }
    }
}
