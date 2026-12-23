//! Where a window is on its way to the screen: it is made when it is asked for,
//! and shown once its page has drawn what it has to show. Pure, no Tauri types.

use std::collections::HashMap;
use std::time::Instant;

/// Where each window is, by its label.
#[derive(Debug, Default)]
pub struct Openings(HashMap<String, Opening>);

impl Openings {
    pub fn of(&mut self, label: &str) -> &mut Opening {
        self.0.entry(label.to_owned()).or_default()
    }
}

/// A window, from the first ask for it until it closes.
#[derive(Debug, Default)]
pub struct Opening {
    stage: Stage,
    /// How many windows were made, which tells one from the one before it.
    made: u64,
    /// When the last one was asked for.
    asked: Option<Instant>,
}

#[derive(Debug, Default, PartialEq, Eq)]
enum Stage {
    /// There is no window.
    #[default]
    Closed,
    /// The window is made, out of sight, and its page gets ready and draws.
    Preparing,
    /// The window was shown, and has not closed since.
    Open,
}

/// What to do when the window is asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Ask {
    /// Make the window, which is known by this number.
    Make(u64),
    /// Nothing: the window shows as soon as its page has drawn.
    Wait,
    /// Bring the window forward.
    BringForward,
}

impl Opening {
    /// The window is asked for.
    pub fn ask(&mut self) -> Ask {
        match self.stage {
            Stage::Closed => {
                self.stage = Stage::Preparing;
                self.made += 1;
                self.asked = Some(Instant::now());
                Ask::Make(self.made)
            }
            Stage::Preparing => Ask::Wait,
            Stage::Open => Ask::BringForward,
        }
    }

    /// The number of the last window that was made.
    pub fn window(&self) -> u64 {
        self.made
    }

    /// The page of a window has drawn what it has to show. Says whether to show
    /// that window: not when it shows already, as when its page is loaded again,
    /// and not when it closed meanwhile.
    #[must_use]
    pub fn page_drawn(&mut self, window: u64) -> bool {
        self.show(window)
    }

    /// How long ago the window was asked for, in milliseconds.
    pub fn since_asked(&self) -> Option<u128> {
        self.asked.map(|asked| asked.elapsed().as_millis())
    }

    /// The wait for the page of a window ran out. Says whether to show that
    /// window as it is.
    #[must_use]
    pub fn ran_out(&mut self, window: u64) -> bool {
        self.show(window)
    }

    /// The window closed, or could not be made.
    pub fn closed(&mut self) {
        self.stage = Stage::Closed;
    }

    fn show(&mut self, window: u64) -> bool {
        let show = window == self.made && self.stage == Stage::Preparing;
        if show {
            self.stage = Stage::Open;
        }
        show
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_one_window_however_many_times_it_is_asked_while_the_page_gets_ready() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert_eq!(opening.ask(), Ask::Wait);
        assert_eq!(opening.ask(), Ask::Wait);
        assert!(opening.page_drawn(1));
    }

    #[test]
    fn shows_the_window_once_its_page_has_drawn_and_brings_it_forward_after() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert!(opening.page_drawn(1));
        assert!(!opening.page_drawn(1));
        assert_eq!(opening.ask(), Ask::BringForward);
    }

    #[test]
    fn shows_the_window_as_it_is_when_the_page_does_not_draw_in_time() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert!(opening.ran_out(1));
        // The page draws later: the window shows already.
        assert!(!opening.page_drawn(1));
        assert_eq!(opening.ask(), Ask::BringForward);
    }

    #[test]
    fn the_wait_changes_nothing_once_the_page_has_drawn() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert!(opening.page_drawn(1));
        assert!(!opening.ran_out(1));
    }

    #[test]
    fn makes_a_window_again_after_it_closed() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert!(opening.page_drawn(1));
        opening.closed();
        assert_eq!(opening.ask(), Ask::Make(2));
        // The wait for the page of the window before runs out now.
        assert!(!opening.ran_out(1));
        assert!(opening.page_drawn(2));
    }

    #[test]
    fn a_window_does_not_show_for_the_page_of_the_one_before_it() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        opening.closed();
        assert!(!opening.page_drawn(1));
        assert_eq!(opening.ask(), Ask::Make(2));
        assert_eq!(opening.window(), 2);
        assert!(!opening.page_drawn(1));
        assert!(opening.page_drawn(2));
    }

    #[test]
    fn makes_a_window_again_when_it_could_not_be_made() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        opening.closed();
        assert_eq!(opening.ask(), Ask::Make(2));
    }

    #[test]
    fn a_window_waits_for_its_own_page() {
        let mut openings = Openings::default();
        assert_eq!(openings.of("welcome").ask(), Ask::Make(1));
        assert_eq!(openings.of("settings").ask(), Ask::Make(1));
        assert!(openings.of("settings").page_drawn(1));
        assert_eq!(openings.of("welcome").ask(), Ask::Wait);
        openings.of("settings").closed();
        assert!(openings.of("welcome").page_drawn(1));
        assert_eq!(openings.of("settings").ask(), Ask::Make(2));
    }
}
