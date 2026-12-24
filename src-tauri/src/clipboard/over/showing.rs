//! Where the history over the launcher is: asked for, it waits for its page to have what
//! it shows and to draw it, and shows then. Each answer of the page says which time it was
//! for, as the history may have closed since, and opened again. Pure, no Tauri types.

#[derive(Debug, Default)]
pub struct Showing {
    /// Whether the page listens. It does soon after the launcher first shows.
    page_ready: bool,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Closed,
    /// Out of sight, until its page has drawn. The launcher is as it always is.
    Opening { round: u64 },
    /// Over the launcher, with the keyboard.
    Open { round: u64 },
}

/// Where the history was as it closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Was {
    Closed,
    Opening,
    Open,
}

/// What pressing the hotkey of the history does, when it is not in the launcher's own
/// window already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Opens the window with the permissions.
    Ask,
    /// Closes the history over the launcher, or does not open it any more.
    Close,
    /// Closes the window with the permissions, and shows the history in the launcher.
    AfterPermissions,
    /// Opens the history over the launcher, which stays with what is typed in it.
    Over,
    /// Shows the history in the launcher's window.
    InTheLauncher,
}

/// What Hako knows as the hotkey is pressed.
#[derive(Clone, Copy, Debug)]
pub struct Pressed {
    /// Whether Hako has the permissions the history needs.
    pub permitted: bool,
    /// Whether the history is over the launcher, or about to be.
    pub over: bool,
    /// Whether the window with the permissions is open.
    pub asking: bool,
    /// Whether the user sees the launcher with an input to paste into, and the page is not
    /// turning.
    pub at_an_input: bool,
}

pub fn way(pressed: Pressed) -> Way {
    match pressed {
        Pressed {
            permitted: false, ..
        } => Way::Ask,
        Pressed { over: true, .. } => Way::Close,
        Pressed { asking: true, .. } => Way::AfterPermissions,
        Pressed {
            at_an_input: true, ..
        } => Way::Over,
        Pressed { .. } => Way::InTheLauncher,
    }
}

impl Showing {
    /// The page listens from now on. Gives the time to ask it for, when the history was
    /// asked for before that.
    pub fn page_ready(&mut self) -> Option<u64> {
        self.page_ready = true;
        match self.stage {
            Stage::Opening { round } => Some(round),
            Stage::Closed | Stage::Open { .. } => None,
        }
    }

    /// The history is asked for, as `round`. Says whether the page can be asked now: one
    /// that does not listen yet is asked once it does.
    pub fn open(&mut self, round: u64) -> bool {
        self.stage = Stage::Opening { round };
        self.page_ready
    }

    /// Whether the history is over the launcher, or about to be.
    pub fn is_up(&self) -> bool {
        self.stage != Stage::Closed
    }

    /// Whether the history is still on its way for this time.
    pub fn is_opening(&self, round: u64) -> bool {
        self.stage == Stage::Opening { round }
    }

    /// The page has drawn for `round`. Says whether the history shows now.
    pub fn show(&mut self, round: u64) -> bool {
        let shows = self.is_opening(round);
        if shows {
            self.stage = Stage::Open { round };
        }
        shows
    }

    /// The time the history is over the launcher for, if it is. The launcher has lost the
    /// keyboard to it then, and not to an app.
    pub fn covers(&self) -> Option<u64> {
        match self.stage {
            Stage::Open { round } => Some(round),
            Stage::Closed | Stage::Opening { .. } => None,
        }
    }

    pub fn close(&mut self) -> Was {
        match std::mem::take(&mut self.stage) {
            Stage::Closed => Was::Closed,
            Stage::Opening { .. } => Was::Opening,
            Stage::Open { .. } => Was::Open,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Showing {
        let mut showing = Showing::default();
        assert_eq!(showing.page_ready(), None);
        showing
    }

    fn open(round: u64) -> Showing {
        let mut showing = ready();
        assert!(showing.open(round));
        assert!(showing.show(round));
        showing
    }

    const SEEN: Pressed = Pressed {
        permitted: true,
        over: false,
        asking: false,
        at_an_input: true,
    };

    #[test]
    fn opens_over_the_input_the_user_sees() {
        assert_eq!(way(SEEN), Way::Over);
    }

    #[test]
    fn shows_in_the_launcher_when_the_user_sees_no_input_there() {
        // Hidden, starting, turning, or uninstalling an app.
        let pressed = Pressed {
            at_an_input: false,
            ..SEEN
        };
        assert_eq!(way(pressed), Way::InTheLauncher);
    }

    #[test]
    fn pressed_again_it_closes_also_before_it_shows() {
        let pressed = Pressed { over: true, ..SEEN };
        assert_eq!(way(pressed), Way::Close);
    }

    #[test]
    fn asks_for_the_permissions_before_anything_else() {
        for (over, asking, at_an_input) in [
            (true, false, true),
            (false, true, true),
            (false, false, false),
        ] {
            let pressed = Pressed {
                permitted: false,
                over,
                asking,
                at_an_input,
            };
            assert_eq!(way(pressed), Way::Ask);
        }
    }

    #[test]
    fn goes_where_it_did_while_the_window_with_the_permissions_is_open() {
        let pressed = Pressed {
            asking: true,
            ..SEEN
        };
        assert_eq!(way(pressed), Way::AfterPermissions);
    }

    #[test]
    fn shows_once_its_page_has_drawn() {
        let mut showing = ready();
        assert!(showing.open(3));
        assert!(showing.is_up());
        assert!(showing.is_opening(3));
        assert_eq!(showing.covers(), None);
        assert!(showing.show(3));
        assert_eq!(showing.covers(), Some(3));
        // Said again, it shows nothing again.
        assert!(!showing.show(3));
    }

    #[test]
    fn asks_a_page_that_was_not_listening_once_it_does() {
        let mut showing = Showing::default();
        assert!(!showing.open(1));
        assert_eq!(showing.page_ready(), Some(1));
        assert!(showing.show(1));
        assert_eq!(showing.page_ready(), None);
    }

    #[test]
    fn asks_a_late_page_for_nothing_that_was_called_off() {
        let mut showing = Showing::default();
        assert!(!showing.open(1));
        assert_eq!(showing.close(), Was::Opening);
        assert_eq!(showing.page_ready(), None);
    }

    #[test]
    fn does_not_show_what_closed_while_its_page_was_drawing() {
        let mut showing = ready();
        assert!(showing.open(1));
        assert_eq!(showing.close(), Was::Opening);
        assert!(!showing.is_up());
        assert!(!showing.is_opening(1));
        assert!(!showing.show(1));
        assert_eq!(showing.covers(), None);
    }

    #[test]
    fn does_not_show_for_the_page_of_the_time_before() {
        let mut showing = ready();
        assert!(showing.open(1));
        assert_eq!(showing.close(), Was::Opening);
        assert!(showing.open(2));
        assert!(!showing.is_opening(1));
        assert!(!showing.show(1));
        assert!(showing.show(2));
    }

    #[test]
    fn covers_the_launcher_only_while_it_shows() {
        let mut showing = open(1);
        assert_eq!(showing.covers(), Some(1));
        assert_eq!(showing.close(), Was::Open);
        assert_eq!(showing.covers(), None);
        assert_eq!(showing.close(), Was::Closed);
    }

    #[test]
    fn what_closed_is_not_the_one_that_shows_next() {
        let mut showing = open(1);
        assert_eq!(showing.close(), Was::Open);
        assert!(showing.open(2));
        assert!(showing.show(2));
        assert_ne!(showing.covers(), Some(1));
    }
}
