//! Waiting for the user to give a permission: when the steps show beside System
//! Settings, and when the wait is over. Pure, no Tauri types.

use std::time::Duration;

use crate::support::placement::Frame;

/// How long the steps wait for System Settings to have a window before they
/// show without one to be beside.
const WINDOW_WAIT: Duration = Duration::from_secs(5);

/// System Settings, while it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub window: Option<Frame>,
}

/// What there is to see at a look.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub given: bool,
    /// Whether the window the user asked from is still open.
    pub asker_open: bool,
    pub settings: Option<Settings>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Wait,
    /// Show the steps, beside the window when there is one.
    ShowSteps(Option<Frame>),
    /// The user closed System Settings, and may still answer macOS elsewhere.
    CloseSteps,
    /// The permission is given, and the wait is over.
    Finish,
    /// Nobody waits for it any more.
    Stop,
}

/// Where the steps are.
#[derive(Debug, Default, PartialEq)]
enum Steps {
    #[default]
    BeforeSettings,
    /// System Settings runs without a window, for this long.
    BeforeItsWindow(Duration),
    Shown,
    Closed,
}

#[derive(Debug, Default)]
pub struct Waiting {
    steps: Steps,
}

impl Waiting {
    /// Looks once, `since` the look before.
    pub fn look(&mut self, seen: Seen, since: Duration) -> Do {
        if seen.given {
            return Do::Finish;
        }
        if !seen.asker_open {
            return Do::Stop;
        }
        let waited = match self.steps {
            Steps::BeforeSettings => Duration::ZERO,
            Steps::BeforeItsWindow(waited) => waited + since,
            Steps::Shown if seen.settings.is_none() => {
                self.steps = Steps::Closed;
                return Do::CloseSteps;
            }
            Steps::Shown | Steps::Closed => return Do::Wait,
        };
        let Some(Settings { window }) = seen.settings else {
            return Do::Wait;
        };
        if window.is_none() && waited < WINDOW_WAIT {
            self.steps = Steps::BeforeItsWindow(waited);
            return Do::Wait;
        }
        self.steps = Steps::Shown;
        Do::ShowSteps(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    const WINDOW: Frame = Frame {
        x: 100.0,
        y: 80.0,
        width: 720.0,
        height: 600.0,
    };

    const NOTHING_YET: Seen = Seen {
        given: false,
        asker_open: true,
        settings: None,
    };

    const NO_WINDOW: Seen = Seen {
        settings: Some(Settings { window: None }),
        ..NOTHING_YET
    };

    const OPEN: Seen = Seen {
        settings: Some(Settings {
            window: Some(WINDOW),
        }),
        ..NOTHING_YET
    };

    fn looks<const N: usize>(seen: [Seen; N]) -> [Do; N] {
        let mut waiting = Waiting::default();
        seen.map(|seen| waiting.look(seen, SECOND))
    }

    #[test]
    fn the_steps_show_once_beside_system_settings() {
        assert_eq!(
            looks([NOTHING_YET, NO_WINDOW, OPEN, OPEN]),
            [Do::Wait, Do::Wait, Do::ShowSteps(Some(WINDOW)), Do::Wait]
        );
    }

    #[test]
    fn the_steps_show_without_a_window_to_be_beside_after_five_seconds() {
        let mut waiting = Waiting::default();
        // It takes the user a while to answer macOS, which opens it.
        for _ in 0..20 {
            assert_eq!(waiting.look(NOTHING_YET, SECOND), Do::Wait);
        }
        for _ in 0..5 {
            assert_eq!(waiting.look(NO_WINDOW, SECOND), Do::Wait);
        }
        assert_eq!(waiting.look(NO_WINDOW, SECOND), Do::ShowSteps(None));
        assert_eq!(waiting.look(OPEN, SECOND), Do::Wait);
    }

    #[test]
    fn the_steps_close_with_system_settings_and_stay_closed() {
        let given = Seen {
            given: true,
            ..NOTHING_YET
        };
        assert_eq!(
            looks([OPEN, NO_WINDOW, NOTHING_YET, NOTHING_YET, OPEN, given]),
            [
                Do::ShowSteps(Some(WINDOW)),
                Do::Wait,
                Do::CloseSteps,
                Do::Wait,
                Do::Wait,
                Do::Finish
            ]
        );
    }

    #[test]
    fn it_is_over_once_the_window_that_asked_closed() {
        let gone = Seen {
            asker_open: false,
            ..OPEN
        };
        assert_eq!(looks([OPEN, gone])[1], Do::Stop);
    }
}
