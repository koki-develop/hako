//! Which apps the user lets Hako control. macOS goes on giving an app that runs
//! the answer from before the user changed it, so a process of its own asks
//! (`asking.rs`).

use std::process::ExitStatus;
use std::sync::{Mutex, PoisonError};

use super::{asking, platform};

/// Has the process say which apps they are, by what it ends with.
pub const TELL: &str = "--tell-control";

/// Has the process ask the user for all apps.
pub const ASK: &str = "--ask-for-control";

/// The apps the user lets Hako control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Control {
    None,
    /// Some alone, which macOS allows from 27.3 on. Hako pastes into any, so it
    /// does with that as with none.
    Some,
    All,
}

impl Control {
    /// What the process ends with. Others mean that it failed.
    pub fn code(self) -> i32 {
        match self {
            Self::None => 10,
            Self::Some => 11,
            Self::All => 12,
        }
    }

    fn of(status: ExitStatus) -> Option<Self> {
        [Self::None, Self::Some, Self::All]
            .into_iter()
            .find(|control| status.code() == Some(control.code()))
    }
}

/// What macOS said last.
static KNOWN: Mutex<Control> = Mutex::new(Control::None);

pub fn known() -> Control {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks macOS from this process, which has the right answer as it starts.
pub fn start() -> Control {
    let control = platform::control();
    set(control);
    control
}

/// Asks macOS anew, which takes a moment, so not on the main thread.
pub fn look() {
    // One at a time, so that an answer from before does not come last.
    static LOOKING: Mutex<()> = Mutex::new(());
    let _looking = LOOKING.lock().unwrap_or_else(PoisonError::into_inner);
    let tell = if std::env::args().any(|argument| argument == "--probe-safe") {
        "--tell-control-2"
    } else {
        TELL
    };
    match asking::run(tell) {
        Ok(status) => match Control::of(status) {
            Some(control) if control != known() => {
                log::info!("the apps Hako may control are others now: {control:?}");
                set(control);
            }
            Some(_) => {}
            None => log::error!("did not find out which apps Hako may control: {status}"),
        },
        Err(error) => log::error!("could not ask which apps Hako may control: {error}"),
    }
}

/// Asks in each way, and says when, for the log of macOS to be read beside it.
pub fn probe() {
    if !std::env::args().any(|argument| argument == "--probe-apis") {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        for way in ["trusted", "options", "cg", "tcc", "both"] {
            let begin = super::now_ms();
            let mut codes = Vec::new();
            for _ in 0..5 {
                let code = asking::run(&format!("--probe-{way}")).map(|status| status.code());
                codes.push(code.ok().flatten());
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
            log::info!("probe-way {way} {begin} {} {codes:?}", super::now_ms());
        }
        log::info!("probe-ways done");
    });
}

/// Has macOS ask the user, which leads them to System Settings.
pub fn ask() {
    std::thread::spawn(|| {
        if let Err(error) = asking::run(ASK) {
            log::error!("could not have macOS ask for a permission: {error}");
        }
    });
}

fn set(control: Control) {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner) = control;
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    use super::*;

    #[test]
    fn tells_what_the_process_said_from_its_failures() {
        // The code a process ends with is in the second byte.
        let ended = |code: i32| ExitStatus::from_raw(code << 8);
        for control in [Control::None, Control::Some, Control::All] {
            assert_eq!(Control::of(ended(control.code())), Some(control));
        }
        // It ended without an answer, panicked, and was stopped by a signal.
        for failed in [ended(0), ended(101), ExitStatus::from_raw(9)] {
            assert_eq!(Control::of(failed), None);
        }
    }
}
