//! Asking macOS about a permission from a process of its own: the executable of
//! Hako, started with one argument, which draws nothing and ends once it has asked.

use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use super::{control, finder, platform};
use crate::system::end_this_process_after;

/// The process ends by itself this long after it started, done or not.
const LIMIT: Duration = Duration::from_secs(5);

/// Starts the process, and waits until it ends.
pub fn run(argument: &str) -> std::io::Result<ExitStatus> {
    Command::new(std::env::current_exe()?)
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
}

/// Does what this process was started for, if it was for one of these, and gives
/// what it is to end with.
pub fn answer_if_asked(arguments: impl Iterator<Item = String>) -> Option<i32> {
    let answer: fn() -> i32 =
        arguments
            .into_iter()
            .find_map(|argument| match argument.as_str() {
                control::TELL => Some((|| platform::control().code()) as fn() -> i32),
                control::ASK => Some(|| {
                    platform::ask_to_control_apps();
                    0
                }),
                "--tell-control-2" => Some(|| {
                    if platform::probe("cg") == 1 {
                        platform::control().code()
                    } else {
                        control::Control::None.code()
                    }
                }),
                "--probe-trusted" => Some(|| platform::probe("trusted")),
                "--probe-options" => Some(|| platform::probe("options")),
                "--probe-cg" => Some(|| platform::probe("cg")),
                "--probe-tcc" => Some(|| platform::probe("tcc")),
                "--probe-both" => Some(|| platform::control().code()),
                finder::TELL => {
                    Some(|| platform::control_finder(false).map_or(1, |told| told.code()))
                }
                _ => None,
            })?;
    end_this_process_after(LIMIT);
    Some(answer())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_only_when_it_was_started_for_that() {
        let arguments = ["hako", "--login"].map(str::to_owned);
        assert_eq!(answer_if_asked(arguments.into_iter()), None);
    }
}
