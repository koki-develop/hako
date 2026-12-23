//! Where the user is in the window of the first start, and what the hotkey of
//! the launcher does there. Pure, no Tauri types.

#[derive(Debug, Default)]
pub struct Flow {
    stage: Stage,
}

#[derive(Debug, Default, PartialEq, Eq)]
enum Stage {
    /// The window never opened, or it closed.
    #[default]
    Over,
    /// The window shows what comes before the hotkey.
    Before,
    /// The window asks for the hotkey, which ends the flow.
    Asking,
    /// The hotkey was pressed, and the page shows so before the window closes.
    Finishing,
}

/// What pressing the hotkey does.
#[derive(Debug, PartialEq, Eq)]
pub enum Press {
    /// What it does at any other time.
    Usual,
    /// The page shows that it was pressed, and says when it has.
    Finish,
    /// The window closes at once.
    Close,
    Nothing,
}

impl Flow {
    pub fn start(&mut self) {
        self.stage = Stage::Before;
    }

    /// The page shows another screen, which asks for the hotkey or not.
    pub fn shows(&mut self, asks_for_hotkey: bool) {
        if matches!(self.stage, Stage::Before | Stage::Asking) {
            self.stage = if asks_for_hotkey {
                Stage::Asking
            } else {
                Stage::Before
            };
        }
    }

    /// The hotkey was pressed. Without the keyboard the window may be out of
    /// sight, and macOS holds up the page of one that is.
    pub fn pressed(&mut self, has_keyboard: bool) -> Press {
        match self.stage {
            Stage::Over | Stage::Before => Press::Usual,
            Stage::Asking => {
                self.stage = Stage::Finishing;
                if has_keyboard {
                    Press::Finish
                } else {
                    Press::Close
                }
            }
            Stage::Finishing => Press::Nothing,
        }
    }

    /// Whether the hotkey was pressed and the window is about to close.
    pub fn is_finishing(&self) -> bool {
        self.stage == Stage::Finishing
    }

    /// The window closed. Says whether the launcher is to show now.
    #[must_use]
    pub fn closed(&mut self) -> bool {
        std::mem::take(&mut self.stage) == Stage::Finishing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking() -> Flow {
        let mut flow = Flow::default();
        flow.start();
        flow.shows(false);
        flow.shows(true);
        flow
    }

    #[test]
    fn the_hotkey_does_as_ever_when_the_window_never_opened() {
        assert_eq!(Flow::default().pressed(true), Press::Usual);
    }

    /// It works there once the user chose it in the settings.
    #[test]
    fn the_hotkey_does_as_ever_before_it_is_asked_for() {
        let mut flow = Flow::default();
        flow.start();
        flow.shows(false);
        assert_eq!(flow.pressed(true), Press::Usual);
        assert!(!flow.closed());
    }

    #[test]
    fn the_hotkey_ends_the_flow_and_then_the_launcher_shows() {
        let mut flow = asking();
        assert_eq!(flow.pressed(true), Press::Finish);
        assert!(flow.is_finishing());
        assert!(flow.closed());
        assert_eq!(flow.pressed(true), Press::Usual);
    }

    #[test]
    fn the_hotkey_closes_a_window_without_the_keyboard_at_once() {
        let mut flow = asking();
        assert_eq!(flow.pressed(false), Press::Close);
        assert!(flow.closed());
    }

    #[test]
    fn pressed_again_while_it_finishes_the_hotkey_does_nothing() {
        let mut flow = asking();
        assert_eq!(flow.pressed(true), Press::Finish);
        assert_eq!(flow.pressed(true), Press::Nothing);
        assert_eq!(flow.pressed(false), Press::Nothing);
        assert!(flow.closed());
    }

    #[test]
    fn closed_by_the_user_it_ends_without_the_launcher() {
        let mut flow = asking();
        assert!(!flow.is_finishing());
        assert!(!flow.closed());
        assert_eq!(flow.pressed(true), Press::Usual);
    }

    #[test]
    fn a_page_that_says_what_it_shows_late_starts_nothing_again() {
        let mut flow = asking();
        assert_eq!(flow.pressed(true), Press::Finish);
        flow.shows(true);
        assert!(flow.is_finishing());
        assert!(flow.closed());
        flow.shows(true);
        assert_eq!(flow.pressed(true), Press::Usual);
    }
}
