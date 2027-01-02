//! Whether the card is in sight, and when it closes. Pure, no Tauri types.

use std::time::{Duration, Instant};

/// How long the card is out of sight before it closes: the user is done with it by then.
pub const KEPT_FOR: Duration = Duration::from_secs(10 * 60);

/// What is to be done with the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Show,
    Hide,
    Close,
}

/// Where the text is that the card is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    InSight,
    /// Scrolled away, behind another tab, or nobody tells where it is.
    OutOfSight,
    /// Another text is selected, or none, or what it was in is gone.
    Gone,
}

pub struct Showing {
    /// The page has what the card shows first.
    is_drawn: bool,
    /// The app with the text is in front.
    in_front: bool,
    is_text_in_sight: bool,
    /// The user pressed outside while the card waits for them somewhere else, as in the
    /// browser. It is back once they are back in the app.
    is_put_aside: bool,
    is_seen: bool,
    /// Since when it is not.
    hidden: Option<Instant>,
    /// Whether it was as the user pressed something outside, which can bring another app to
    /// the front before they let go.
    was_seen: bool,
}

impl Showing {
    /// For a card whose page is still to come, on a text whose app can have gone behind another
    /// while it was asked.
    pub fn new(in_front: bool, now: Instant) -> Showing {
        Showing {
            is_drawn: false,
            in_front,
            is_text_in_sight: true,
            is_put_aside: false,
            is_seen: false,
            hidden: Some(now),
            was_seen: false,
        }
    }

    pub fn is_seen(&self) -> bool {
        self.is_seen
    }

    pub fn page_drew(&mut self, now: Instant) -> Option<Do> {
        self.is_drawn = true;
        self.follow(now)
    }

    /// An app came to the front.
    pub fn app_came(&mut self, is_of_the_text: bool, now: Instant) -> Option<Do> {
        if is_of_the_text && !self.in_front {
            self.is_put_aside = false;
        }
        self.in_front = is_of_the_text;
        self.follow(now)
    }

    pub fn text_is(&mut self, text: Text, now: Instant) -> Option<Do> {
        if text == Text::Gone {
            return Some(Do::Close);
        }
        self.is_text_in_sight = text == Text::InSight;
        self.follow(now)
    }

    /// The user holds something down outside the card.
    pub fn press_began(&mut self) {
        self.was_seen = self.is_seen;
    }

    /// The user pressed something outside the card, and let go. It `waits` for a download or for them to sign in,
    /// which takes them elsewhere.
    pub fn pressed_outside(&mut self, waits: bool, now: Instant) -> Option<Do> {
        if !self.was_seen {
            return None;
        }
        if !waits {
            return Some(Do::Close);
        }
        self.is_put_aside = true;
        self.follow(now)
    }

    /// The user typed in an app that does not tell of what is selected in it. What was gives way
    /// to that, but for what they type to sign in, which can be in the same app.
    pub fn typed(&mut self, waits: bool, now: Instant) -> Option<Do> {
        if !waits {
            return Some(Do::Close);
        }
        self.is_put_aside = true;
        self.follow(now)
    }

    /// What it waited for is there.
    pub fn waited(&mut self, now: Instant) -> Option<Do> {
        self.is_put_aside = false;
        self.follow(now)
    }

    /// Whether it was out of sight for so long that it closes.
    pub fn is_over(&self, now: Instant) -> bool {
        self.hidden
            .is_some_and(|hidden| now.duration_since(hidden) >= KEPT_FOR)
    }

    fn follow(&mut self, now: Instant) -> Option<Do> {
        let is_seen = self.is_drawn && self.in_front && self.is_text_in_sight && !self.is_put_aside;
        if is_seen == self.is_seen {
            return None;
        }
        self.is_seen = is_seen;
        self.hidden = (!is_seen).then_some(now);
        Some(if is_seen { Do::Show } else { Do::Hide })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(now: Instant) -> Showing {
        let mut showing = Showing::new(true, now);
        assert_eq!(showing.page_drew(now), Some(Do::Show));
        showing
    }

    #[test]
    fn shows_once_its_page_drew_while_the_user_is_still_there() {
        let now = Instant::now();
        let mut showing = Showing::new(true, now);
        assert_eq!(showing.app_came(false, now), None);
        assert_eq!(showing.page_drew(now), None);
        assert_eq!(showing.app_came(true, now), Some(Do::Show));
    }

    #[test]
    fn goes_with_the_text_and_with_its_app_and_comes_back() {
        let now = Instant::now();
        let mut showing = shown(now);
        assert_eq!(showing.text_is(Text::OutOfSight, now), Some(Do::Hide));
        assert_eq!(showing.app_came(false, now), None);
        assert_eq!(showing.text_is(Text::InSight, now), None);
        assert_eq!(showing.app_came(true, now), Some(Do::Show));
        assert_eq!(showing.text_is(Text::InSight, now), None);
        assert_eq!(showing.text_is(Text::Gone, now), Some(Do::Close));
    }

    #[test]
    fn closes_when_the_user_presses_outside_it_and_not_while_it_is_away() {
        let now = Instant::now();
        let mut showing = shown(now);
        showing.press_began();
        // The press was on a window of another app.
        assert_eq!(showing.app_came(false, now), Some(Do::Hide));
        assert_eq!(showing.pressed_outside(false, now), Some(Do::Close));
        showing.press_began();
        assert_eq!(showing.pressed_outside(false, now), None);
    }

    #[test]
    fn a_press_outside_puts_it_aside_while_it_waits_for_the_user_elsewhere() {
        let now = Instant::now();
        let mut showing = shown(now);
        showing.press_began();
        assert_eq!(showing.pressed_outside(true, now), Some(Do::Hide));
        // The text is read on, and does not bring it back.
        assert_eq!(showing.text_is(Text::InSight, now), None);
        assert_eq!(showing.app_came(false, now), None);
        assert_eq!(showing.app_came(true, now), Some(Do::Show));
    }

    #[test]
    fn a_key_closes_it_but_while_the_user_signs_in() {
        let now = Instant::now();
        let mut showing = shown(now);
        assert_eq!(showing.typed(true, now), Some(Do::Hide));
        assert_eq!(showing.waited(now), Some(Do::Show));
        assert_eq!(showing.typed(false, now), Some(Do::Close));
    }

    #[test]
    fn is_over_once_it_was_out_of_sight_for_long() {
        let now = Instant::now();
        // Also when its page never drew.
        assert!(Showing::new(true, now).is_over(now + KEPT_FOR));
        let mut showing = shown(now);
        assert!(!showing.is_over(now + KEPT_FOR * 2));
        showing.app_came(false, now);
        assert!(!showing.is_over(now + KEPT_FOR / 2));
        assert!(showing.is_over(now + KEPT_FOR));
    }
}
