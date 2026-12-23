//! Which apps the user lets Hako control. macOS goes on giving an app that runs
//! the answer from before the user changed it, so a process of its own asks: the
//! executable of Hako, started with one of the arguments below, which draws
//! nothing and ends once it has asked.

use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Mutex, PoisonError};

use super::platform;

/// Has the process say which apps they are, by what it ends with.
const TELL: &str = "--tell-control";

/// Has the process ask the user for all apps.
const ASK: &str = "--ask-for-control";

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
    fn code(self) -> i32 {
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
    let started = std::time::Instant::now();
    let told = run(TELL);
    log::info!("probe: asking took {} ms", started.elapsed().as_millis());
    match told {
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

/// Has macOS ask the user, which leads them to System Settings.
pub fn ask() {
    std::thread::spawn(|| {
        // For a try: every second time the process that asks stays a while.
        static ASKED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        let time = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let argument = if time.is_multiple_of(2) {
            "--probe-ask-and-stay"
        } else {
            ASK
        };
        log::info!("probe: asks with {argument}");
        if let Err(error) = run(argument) {
            log::error!("could not have macOS ask for a permission: {error}");
        }
    });
}

fn set(control: Control) {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner) = control;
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
    arguments.find_map(|argument| match argument.as_str() {
        TELL => Some(platform::control().code()),
        ASK => {
            platform::ask_to_control_apps();
            Some(0)
        }
        "--probe-ask-and-stay" => {
            platform::ask_to_control_apps();
            std::thread::sleep(std::time::Duration::from_secs(6));
            Some(0)
        }
        _ => None,
    })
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

    #[test]
    fn answers_only_when_it_was_started_for_that() {
        let answer = |arguments: &[&str]| {
            answer_if_asked(arguments.iter().map(|argument| (*argument).to_owned()))
        };
        assert_eq!(answer(&["hako", TELL]), Some(platform::control().code()));
        assert_eq!(answer(&["hako", "--login"]), None);
    }
}
