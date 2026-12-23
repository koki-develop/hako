//! Which apps the user lets Hako control, and whether it may see the screen. macOS goes on giving an app that runs
//! the answer from before the user changed it, so a process of its own asks: the
//! executable of Hako, started with one of the arguments below, which draws
//! nothing and ends once it has asked.

use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use super::platform;
use crate::system::end_this_process_after;

/// Has the process say both, by what it ends with.
const TELL: &str = "--tell-control";

/// Has the process ask the user for all apps.
const ASK: &str = "--ask-for-control";

/// The process ends by itself this long after it started, done or not.
const LIMIT: Duration = Duration::from_secs(5);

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
    const EACH: [Self; 3] = [Self::None, Self::Some, Self::All];
}

/// What the user lets Hako do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Allowed {
    pub control: Control,
    pub sees_screen: bool,
}

impl Allowed {
    fn now() -> Self {
        Self {
            control: platform::control(),
            sees_screen: platform::sees_screen(),
        }
    }

    /// What the process ends with. Others mean that it failed.
    fn code(self) -> i32 {
        let control = match self.control {
            Control::None => 10,
            Control::Some => 11,
            Control::All => 12,
        };
        control + if self.sees_screen { 10 } else { 0 }
    }

    fn of(status: ExitStatus) -> Option<Self> {
        Self::each().find(|allowed| status.code() == Some(allowed.code()))
    }

    fn each() -> impl Iterator<Item = Self> {
        Control::EACH.into_iter().flat_map(|control| {
            [false, true].map(|sees_screen| Self {
                control,
                sees_screen,
            })
        })
    }
}

/// What macOS said last.
static KNOWN: Mutex<Allowed> = Mutex::new(Allowed {
    control: Control::None,
    sees_screen: false,
});

pub fn known() -> Control {
    all_known().control
}

pub fn sees_screen() -> bool {
    all_known().sees_screen
}

fn all_known() -> Allowed {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks macOS from this process, which has the right answer as it starts.
pub fn start() -> Allowed {
    let allowed = Allowed::now();
    set(allowed);
    allowed
}

/// Asks macOS anew, which takes a moment, so not on the main thread.
pub fn look() {
    // One at a time, so that an answer from before does not come last.
    static LOOKING: Mutex<()> = Mutex::new(());
    let _looking = LOOKING.lock().unwrap_or_else(PoisonError::into_inner);
    match run(TELL) {
        Ok(status) => match Allowed::of(status) {
            Some(allowed) if allowed != all_known() => {
                log::info!("the user lets Hako do something else now: {allowed:?}");
                set(allowed);
            }
            Some(_) => {}
            None => log::error!("did not find out what the user lets Hako do: {status}"),
        },
        Err(error) => log::error!("could not ask what the user lets Hako do: {error}"),
    }
}

/// Has macOS ask the user, which leads them to System Settings.
pub fn ask() {
    std::thread::spawn(|| {
        if let Err(error) = run(ASK) {
            log::error!("could not have macOS ask for a permission: {error}");
        }
    });
}

fn set(allowed: Allowed) {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner) = allowed;
}

fn run(argument: &str) -> std::io::Result<ExitStatus> {
    Command::new(std::env::current_exe()?)
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
}

/// Does what this process was started for, if it was for one of these, and gives
/// what it is to end with.
pub fn answer_if_asked(mut arguments: impl Iterator<Item = String>) -> Option<i32> {
    let asked = arguments.find(|argument| argument == TELL || argument == ASK)?;
    end_this_process_after(LIMIT);
    if asked == TELL {
        return Some(Allowed::now().code());
    }
    platform::ask_to_control_apps();
    Some(0)
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    use super::*;

    #[test]
    fn tells_what_the_process_said_from_its_failures() {
        // The code a process ends with is in the second byte.
        let ended = |code: i32| ExitStatus::from_raw(code << 8);
        for allowed in Allowed::each() {
            assert_eq!(Allowed::of(ended(allowed.code())), Some(allowed));
        }
        // It ended without an answer, panicked, and was stopped by a signal.
        for failed in [ended(0), ended(101), ExitStatus::from_raw(9)] {
            assert_eq!(Allowed::of(failed), None);
        }
    }

    #[test]
    fn answers_only_when_it_was_started_for_that() {
        let arguments = ["hako", "--login"].map(str::to_owned);
        assert_eq!(answer_if_asked(arguments.into_iter()), None);
    }
}
