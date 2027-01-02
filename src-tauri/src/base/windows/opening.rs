//! Where a window is on its way to the screen: it is made when it is asked for,
//! and shown once its page has drawn what it has to show. Pure, no Tauri types.

use std::collections::HashMap;
use std::time::Instant;

use super::stood::Among;

/// Where each window is, by its label.
#[derive(Debug, Default)]
pub struct Openings(HashMap<String, Opening>);

impl Openings {
    pub fn of(&mut self, label: &str) -> &mut Opening {
        self.0.entry(label.to_owned()).or_default()
    }

    /// Whether a window with the label was ever to be made here. There is an [`Opening`] of
    /// any other window too, as all of them tell of their pages and of their end.
    pub fn has_made(&self, label: &str) -> bool {
        self.0.get(label).is_some_and(|opening| opening.made > 0)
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
    /// Where it shows among the windows of the other apps.
    among: Among,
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
    /// The window is asked for by the user, who is to have it in front.
    pub fn ask(&mut self) -> Ask {
        self.among = Among::InFront;
        match self.stage {
            Stage::Closed => Ask::Make(self.make()),
            Stage::Preparing => Ask::Wait,
            Stage::Open => Ask::BringForward,
        }
    }

    /// The window was open in the Hako before, and is to be again. Gives the number of the
    /// one to make, unless the user asked for it already.
    #[cfg(any(feature = "claude-code", test))]
    pub fn reopen(&mut self, among: Among) -> Option<u64> {
        if self.stage != Stage::Closed {
            return None;
        }
        self.among = among;
        Some(self.make())
    }

    /// Where the window shows once its page has drawn, while it waits for that.
    #[cfg(any(feature = "claude-code", test))]
    pub fn about_to_show(&self) -> Option<Among> {
        self.is_preparing().then_some(self.among)
    }

    /// Whether the window is made and waits out of sight for its page.
    pub fn is_preparing(&self) -> bool {
        self.stage == Stage::Preparing
    }

    fn make(&mut self) -> u64 {
        self.stage = Stage::Preparing;
        self.made += 1;
        self.asked = Some(Instant::now());
        self.made
    }

    /// The number of the last window that was made.
    pub fn window(&self) -> u64 {
        self.made
    }

    /// The page of a window has drawn what it has to show. Says where to show
    /// that window: nowhere when it shows already, as when its page is loaded again,
    /// and when it closed meanwhile.
    #[must_use]
    pub fn page_drawn(&mut self, window: u64) -> Option<Among> {
        self.show(window)
    }

    /// How long ago the window was asked for, in milliseconds.
    pub fn since_asked(&self) -> Option<u128> {
        self.asked.map(|asked| asked.elapsed().as_millis())
    }

    /// The wait for the page of a window ran out. Says where to show that
    /// window as it is, if it is to show.
    #[must_use]
    pub fn ran_out(&mut self, window: u64) -> Option<Among> {
        self.show(window)
    }

    /// The window closed, or could not be made.
    pub fn closed(&mut self) {
        self.stage = Stage::Closed;
    }

    fn show(&mut self, window: u64) -> Option<Among> {
        if window != self.made || !self.is_preparing() {
            return None;
        }
        self.stage = Stage::Open;
        Some(self.among)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IN_FRONT: Option<Among> = Some(Among::InFront);
    const UNDER: Among = Among::Under(1);

    #[test]
    fn makes_one_window_however_many_times_it_is_asked_while_the_page_gets_ready() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert_eq!(opening.ask(), Ask::Wait);
        assert_eq!(opening.ask(), Ask::Wait);
        assert_eq!(opening.page_drawn(1), IN_FRONT);
    }

    #[test]
    fn shows_the_window_once_its_page_has_drawn_and_brings_it_forward_after() {
        let mut opening = Opening::default();
        assert!(!opening.is_preparing());
        assert_eq!(opening.ask(), Ask::Make(1));
        assert!(opening.is_preparing());
        assert_eq!(opening.page_drawn(1), IN_FRONT);
        assert!(!opening.is_preparing());
        assert_eq!(opening.page_drawn(1), None);
        assert_eq!(opening.ask(), Ask::BringForward);
    }

    #[test]
    fn shows_the_window_as_it_is_when_the_page_does_not_draw_in_time() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert_eq!(opening.ran_out(1), IN_FRONT);
        // The page draws later: the window shows already.
        assert_eq!(opening.page_drawn(1), None);
        assert_eq!(opening.ask(), Ask::BringForward);
    }

    #[test]
    fn the_wait_changes_nothing_once_the_page_has_drawn() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert_eq!(opening.page_drawn(1), IN_FRONT);
        assert_eq!(opening.ran_out(1), None);
    }

    #[test]
    fn makes_a_window_again_after_it_closed() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert_eq!(opening.page_drawn(1), IN_FRONT);
        opening.closed();
        assert_eq!(opening.ask(), Ask::Make(2));
        // The wait for the page of the window before runs out now.
        assert_eq!(opening.ran_out(1), None);
        assert_eq!(opening.page_drawn(2), IN_FRONT);
    }

    #[test]
    fn a_window_does_not_show_for_the_page_of_the_one_before_it() {
        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        opening.closed();
        assert_eq!(opening.page_drawn(1), None);
        assert_eq!(opening.ask(), Ask::Make(2));
        assert_eq!(opening.window(), 2);
        assert_eq!(opening.page_drawn(1), None);
        assert_eq!(opening.page_drawn(2), IN_FRONT);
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
        assert_eq!(openings.of("settings").page_drawn(1), IN_FRONT);
        assert_eq!(openings.of("welcome").ask(), Ask::Wait);
        openings.of("settings").closed();
        assert_eq!(openings.of("welcome").page_drawn(1), IN_FRONT);
        assert_eq!(openings.of("settings").ask(), Ask::Make(2));
    }

    #[test]
    fn only_a_window_that_was_made_here_counts() {
        let mut openings = Openings::default();
        assert!(!openings.has_made("settings"));
        assert_eq!(openings.of("settings").ask(), Ask::Make(1));
        assert_eq!(openings.of("bots").reopen(UNDER), Some(1));
        assert!(openings.has_made("settings") && openings.has_made("bots"));
        for panel in ["launcher", "over", "switcher", "steps", "toast"] {
            openings.of(panel).closed();
            assert!(!openings.has_made(panel), "{panel}");
        }
        openings.of("settings").closed();
        assert!(openings.has_made("settings"));
    }

    #[test]
    fn a_window_that_was_open_before_shows_where_it_was() {
        let mut opening = Opening::default();
        assert_eq!(opening.reopen(UNDER), Some(1));
        assert_eq!(opening.about_to_show(), Some(UNDER));
        assert_eq!(opening.page_drawn(1), Some(UNDER));
        assert_eq!(opening.about_to_show(), None);
        assert_eq!(opening.ask(), Ask::BringForward);
        opening.closed();
        assert_eq!(opening.ask(), Ask::Make(2));
        assert_eq!(opening.page_drawn(2), IN_FRONT);
    }

    #[test]
    fn a_window_that_the_user_asks_for_too_is_one_and_shows_in_front() {
        let mut opening = Opening::default();
        assert_eq!(opening.reopen(UNDER), Some(1));
        assert_eq!(opening.ask(), Ask::Wait);
        assert_eq!(opening.page_drawn(1), IN_FRONT);

        let mut opening = Opening::default();
        assert_eq!(opening.ask(), Ask::Make(1));
        assert_eq!(opening.reopen(UNDER), None);
        assert_eq!(opening.page_drawn(1), IN_FRONT);
    }
}
