//! Whether the launcher can be shown yet. A window whose webview has never
//! been on the screen shows nothing until it draws, and the page only has its
//! list some time after Hako starts. So the launcher is shown once the page
//! says it is ready and has drawn once, out of sight; until then, a request to
//! show it is kept for later. Pure, no Tauri types.

/// How far the launcher is from being shown with its page drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The page is loading, or waiting for its first full list.
    Loading,
    /// The page is ready, and draws once out of sight.
    Drawing,
    /// The page has drawn: the launcher is shown as it comes.
    Ready,
}

/// What to do with a request to show the launcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    Now,
    /// Kept: the launcher is shown once the page has drawn.
    Later,
}

#[derive(Debug)]
pub struct Readiness {
    stage: Stage,
    /// Whether the launcher was asked to show before it was ready, and not
    /// asked to hide since.
    wanted: bool,
}

impl Default for Readiness {
    fn default() -> Readiness {
        Readiness {
            stage: Stage::Loading,
            wanted: false,
        }
    }
}

impl Readiness {
    pub fn is_ready(&self) -> bool {
        self.stage == Stage::Ready
    }

    /// A request to show the launcher: at once when it is ready, otherwise
    /// kept, however many times it comes, as nothing is on the screen to hide.
    pub fn show(&mut self) -> Show {
        if self.is_ready() {
            return Show::Now;
        }
        self.wanted = true;
        Show::Later
    }

    /// A request to hide the launcher, which drops a request to show it kept
    /// until it is ready. Gives whether it is ready, and so whether there can
    /// be anything on the screen to hide.
    pub fn hide(&mut self) -> bool {
        self.wanted = false;
        self.is_ready()
    }

    /// The page has its list and says it is ready. True the first time, when
    /// it is to draw once out of sight; a page that says so again changes
    /// nothing.
    pub fn page_ready(&mut self) -> bool {
        if self.stage != Stage::Loading {
            return false;
        }
        self.stage = Stage::Drawing;
        true
    }

    /// The page has drawn out of sight, or stopped waiting for it to. Gives
    /// whether to show the launcher now, the first time it comes while the
    /// page draws; None at any other time, when it changes nothing.
    pub fn drawn(&mut self) -> Option<bool> {
        if self.stage != Stage::Drawing {
            return None;
        }
        self.stage = Stage::Ready;
        Some(std::mem::take(&mut self.wanted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Readiness {
        let mut readiness = Readiness::default();
        assert!(readiness.page_ready());
        assert_eq!(readiness.drawn(), Some(false));
        readiness
    }

    #[test]
    fn keeps_a_request_to_show_until_the_page_has_drawn() {
        let mut readiness = Readiness::default();
        assert_eq!(readiness.show(), Show::Later);
        assert!(readiness.page_ready());
        // Drawing out of sight is not showing.
        assert_eq!(readiness.show(), Show::Later);
        assert_eq!(readiness.drawn(), Some(true));
        assert!(readiness.is_ready());
    }

    #[test]
    fn shows_once_however_many_times_it_was_asked_before() {
        let mut readiness = Readiness::default();
        for _ in 0..3 {
            assert_eq!(readiness.show(), Show::Later);
        }
        assert!(readiness.page_ready());
        assert_eq!(readiness.drawn(), Some(true));
    }

    #[test]
    fn does_not_show_when_asked_to_hide_after_asked_to_show() {
        let mut readiness = Readiness::default();
        assert_eq!(readiness.show(), Show::Later);
        readiness.hide();
        assert!(readiness.page_ready());
        assert_eq!(readiness.drawn(), Some(false));
    }

    #[test]
    fn has_nothing_to_hide_until_it_is_ready() {
        let mut readiness = Readiness::default();
        assert!(!readiness.hide());
        assert!(readiness.page_ready());
        // The page still draws out of sight.
        assert!(!readiness.hide());
        assert_eq!(readiness.drawn(), Some(false));
        assert!(readiness.hide());
    }

    #[test]
    fn does_not_show_when_nothing_asked_it_to() {
        let mut readiness = Readiness::default();
        assert!(readiness.page_ready());
        assert_eq!(readiness.drawn(), Some(false));
        assert!(readiness.is_ready());
    }

    #[test]
    fn draws_out_of_sight_once() {
        let mut readiness = Readiness::default();
        assert!(readiness.page_ready());
        assert!(!readiness.page_ready());
        assert_eq!(readiness.drawn(), Some(false));
        assert!(!readiness.page_ready());
    }

    #[test]
    fn ignores_drawn_before_the_page_is_ready() {
        let mut readiness = Readiness::default();
        assert_eq!(readiness.show(), Show::Later);
        assert_eq!(readiness.drawn(), None);
        assert!(!readiness.is_ready());
        assert!(readiness.page_ready());
        assert_eq!(readiness.drawn(), Some(true));
    }

    #[test]
    fn ignores_drawn_after_it_has_drawn() {
        // As when the wait for the page to draw ran out, and the page drew
        // later.
        let mut readiness = ready();
        assert_eq!(readiness.drawn(), None);
        assert!(readiness.is_ready());
    }

    #[test]
    fn shows_at_once_when_ready() {
        let mut readiness = ready();
        assert_eq!(readiness.show(), Show::Now);
        readiness.hide();
        assert_eq!(readiness.show(), Show::Now);
    }
}
