//! Where a notice is on its way: it waits for its page to draw, shows, and fades away. Each
//! wait that ends says which notice it was for, as another may have taken its place since.
//! Pure, no Tauri types.

#[derive(Debug, Default)]
pub struct Showing {
    /// Whether the page has what to show. It has soon after the launcher's page has drawn.
    page_ready: bool,
    /// The number of the last notice.
    last: u64,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Gone,
    Drawing,
    Shown,
    Fading,
}

/// What ended for a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The page has drawn.
    Drawing,
    /// The page had the time it has to draw.
    Patience,
    /// The notice showed for as long as it does.
    Time,
    /// The notice has faded away.
    Fading,
}

/// What is to be done with the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    FadeIn,
    FadeOut,
    /// The page did not draw in time, and nothing was seen.
    GiveUp,
    Hide,
}

impl Showing {
    pub fn page_ready(&mut self) {
        self.page_ready = true;
    }

    /// There is something to say, in the place of what showed. Gives the number of the
    /// notice, or `None` when the page has nothing to show yet.
    pub fn begin(&mut self) -> Option<u64> {
        if !self.page_ready {
            return None;
        }
        self.last += 1;
        self.stage = Stage::Drawing;
        Some(self.last)
    }

    pub fn ended(&mut self, what: Ended, notice: u64) -> Option<Do> {
        if notice != self.last {
            return None;
        }
        let (stage, act) = match (self.stage, what) {
            (Stage::Drawing, Ended::Drawing) => (Stage::Shown, Do::FadeIn),
            (Stage::Drawing, Ended::Patience) => (Stage::Gone, Do::GiveUp),
            (Stage::Shown, Ended::Time) => (Stage::Fading, Do::FadeOut),
            (Stage::Fading, Ended::Fading) => (Stage::Gone, Do::Hide),
            _ => return None,
        };
        self.stage = stage;
        Some(act)
    }

    /// Something else takes its place at once. Says whether there was a notice.
    pub fn stop(&mut self) -> bool {
        std::mem::take(&mut self.stage) != Stage::Gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Showing {
        let mut showing = Showing::default();
        showing.page_ready();
        showing
    }

    fn shown() -> (Showing, u64) {
        let mut showing = ready();
        let notice = showing.begin().unwrap();
        assert_eq!(showing.ended(Ended::Drawing, notice), Some(Do::FadeIn));
        (showing, notice)
    }

    fn fading() -> (Showing, u64) {
        let (mut showing, notice) = shown();
        assert_eq!(showing.ended(Ended::Time, notice), Some(Do::FadeOut));
        (showing, notice)
    }

    #[test]
    fn shows_nothing_until_the_page_is_ready() {
        assert_eq!(Showing::default().begin(), None);
    }

    #[test]
    fn shows_once_the_page_has_drawn_and_fades_away() {
        let (mut showing, notice) = fading();
        assert_eq!(showing.ended(Ended::Fading, notice), Some(Do::Hide));
        assert!(!showing.stop());
    }

    #[test]
    fn gives_up_on_a_page_that_does_not_draw_in_time() {
        let mut showing = ready();
        let notice = showing.begin().unwrap();
        assert_eq!(showing.ended(Ended::Patience, notice), Some(Do::GiveUp));
        assert_eq!(showing.ended(Ended::Drawing, notice), None);
        assert!(!showing.stop());
    }

    #[test]
    fn stays_when_the_time_to_draw_ends_after_the_page_has_drawn() {
        let (mut showing, notice) = shown();
        assert_eq!(showing.ended(Ended::Patience, notice), None);
        assert_eq!(showing.ended(Ended::Time, notice), Some(Do::FadeOut));
    }

    #[test]
    fn is_gone_at_once_when_the_launcher_opens() {
        let mut drawing = ready();
        let notice = drawing.begin().unwrap();
        for (mut showing, notice) in [(drawing, notice), shown(), fading()] {
            assert!(showing.stop());
            for ended in [Ended::Drawing, Ended::Patience, Ended::Time, Ended::Fading] {
                assert_eq!(showing.ended(ended, notice), None, "{ended:?}");
            }
        }
    }

    #[test]
    fn begins_anew_and_does_not_end_with_the_notice_before() {
        for (mut showing, before) in [shown(), fading()] {
            let notice = showing.begin().unwrap();
            for ended in [Ended::Drawing, Ended::Patience, Ended::Time, Ended::Fading] {
                assert_eq!(showing.ended(ended, before), None, "{ended:?}");
            }
            assert_eq!(showing.ended(Ended::Drawing, notice), Some(Do::FadeIn));
            assert_eq!(showing.ended(Ended::Time, before), None);
            assert_eq!(showing.ended(Ended::Time, notice), Some(Do::FadeOut));
        }
    }
}
