//! Putting the translation in the place of its text, as the card offers it. Pure, no Tauri
//! types.

use std::time::{Duration, Instant};

use serde::Serialize;

/// How long Enter is kept from an app that does not say whether the text can be written in: it
/// would send a message with what is still to be translated.
pub const WAITS_FOR: Duration = Duration::from_secs(3);

/// What the card has for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Offer {
    /// The text is only to be read, or nobody knows yet.
    Nothing,
    Replace,
    Undo,
    /// It did not get there.
    Failed,
}

pub struct Replacing {
    since: Instant,
    /// Whether the text is where the user can write. None while the app is still to say.
    in_field: Option<bool>,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Before,
    OnItsWay,
    Done,
    Failed,
}

impl Replacing {
    pub fn new(since: Instant) -> Replacing {
        Replacing {
            since,
            in_field: None,
            stage: Stage::Before,
        }
    }

    pub fn is_in_field(&mut self, is: bool) {
        self.in_field = Some(is);
    }

    pub fn offer(&self) -> Offer {
        match self.stage {
            Stage::Done => Offer::Undo,
            Stage::Failed => Offer::Failed,
            Stage::Before | Stage::OnItsWay if self.in_field == Some(true) => Offer::Replace,
            Stage::Before | Stage::OnItsWay => Offer::Nothing,
        }
    }

    /// Whether Enter is for the card, which has all of a translation or `is_translating`.
    pub fn has_enter(&self, is_translating: bool, is_whole: bool, now: Instant) -> bool {
        match (self.stage, self.in_field) {
            (Stage::Before, Some(true)) => is_translating || is_whole,
            (Stage::Before, None) => is_translating && now.duration_since(self.since) < WAITS_FOR,
            (Stage::OnItsWay, _) => true,
            (Stage::Before, Some(false)) | (Stage::Done | Stage::Failed, _) => false,
        }
    }

    /// The user wants it. Says whether it is to begin.
    pub fn begin(&mut self) -> bool {
        let begins = self.stage == Stage::Before && self.in_field == Some(true);
        if begins {
            self.stage = Stage::OnItsWay;
        }
        begins
    }

    pub fn ended(&mut self, is_there: bool) {
        self.stage = if is_there { Stage::Done } else { Stage::Failed };
    }

    pub fn is_done(&self) -> bool {
        self.stage == Stage::Done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_enter_while_it_is_translated_and_once_it_can_be_replaced() {
        let now = Instant::now();
        let mut replacing = Replacing::new(now);
        // The app is still to say whether the text can be written in.
        assert!(replacing.has_enter(true, false, now));
        assert!(!replacing.has_enter(false, true, now));
        assert!(!replacing.has_enter(true, false, now + WAITS_FOR));
        replacing.is_in_field(true);
        assert!(replacing.has_enter(true, false, now + WAITS_FOR));
        assert!(replacing.has_enter(false, true, now));
        // It could not be translated.
        assert!(!replacing.has_enter(false, false, now));
        replacing.is_in_field(false);
        assert!(!replacing.has_enter(true, false, now));
    }

    #[test]
    fn replaces_once_and_offers_to_undo_that() {
        let now = Instant::now();
        let mut replacing = Replacing::new(now);
        assert_eq!(replacing.offer(), Offer::Nothing);
        assert!(!replacing.begin());
        replacing.is_in_field(true);
        assert_eq!(replacing.offer(), Offer::Replace);
        assert!(replacing.begin());
        // Pressed twice, the second one is not for the app.
        assert!(!replacing.begin() && replacing.has_enter(false, true, now));
        replacing.ended(true);
        assert_eq!(replacing.offer(), Offer::Undo);
        assert!(!replacing.has_enter(false, true, now));
    }

    #[test]
    fn offers_nothing_more_once_it_failed() {
        let now = Instant::now();
        let mut replacing = Replacing::new(now);
        replacing.is_in_field(true);
        assert!(replacing.begin());
        replacing.ended(false);
        assert_eq!(replacing.offer(), Offer::Failed);
        assert!(!replacing.begin() && !replacing.has_enter(false, true, now));
    }
}
