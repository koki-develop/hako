//! What Hako knows about a newer version of itself, what it is doing about it,
//! and what the menu bar shows of that. Pure, no Tauri types.

use std::time::{Duration, SystemTime};

/// How long after an answer Hako looks again.
const INTERVAL: Duration = Duration::from_secs(3 * 60 * 60);
/// How long after a look that failed: a Mac that has just started or woken
/// often has no network yet.
const RETRY: Duration = Duration::from_secs(15 * 60);

/// A newer Hako: its version, and what it is replaced with.
#[derive(Clone, Debug, PartialEq)]
pub struct Release<P> {
    pub version: String,
    pub package: P,
}

#[derive(Clone, Debug, PartialEq)]
enum Newer<P> {
    /// It can be downloaded.
    Found(Release<P>),
    /// It is where this Hako was started from, which only has to be opened.
    InPlace { version: String },
}

impl<P> Newer<P> {
    fn version(&self) -> &str {
        match self {
            Newer::Found(release) => &release.version,
            Newer::InPlace { version } => version,
        }
    }
}

/// What to tell the user who asked whether there is a newer Hako.
#[derive(Debug, PartialEq)]
pub enum Answer {
    Newer { version: String },
    Latest,
    Failed,
}

/// What comes of asking for a look.
#[derive(Debug, PartialEq)]
pub enum Look {
    Go,
    /// The answer is known without one.
    Known(Answer),
    /// Another is on its way, or it is not the time.
    No,
}

/// What is left to do for the newer Hako to run.
#[derive(Debug, PartialEq)]
pub enum Step<P> {
    Replace(Release<P>),
    Open,
}

/// What the menu bar shows.
#[derive(Debug, PartialEq)]
pub struct Shown {
    /// Whether the icon has the mark.
    pub marked: bool,
    /// The item that updates Hako: its text, and whether it can be pressed.
    pub update: Option<(String, bool)>,
    /// Whether the item that asks for a look can be pressed.
    pub can_ask: bool,
}

/// Where the look the user asked for is.
#[derive(Clone, Copy, PartialEq)]
enum Asked {
    No,
    Waiting,
    /// The answer is on the screen.
    Answered,
}

pub struct Status<P> {
    newer: Option<Newer<P>>,
    looking: bool,
    updating: bool,
    asked: Asked,
    next_look: SystemTime,
}

impl<P: Clone> Status<P> {
    /// A Hako that has just started looks at once.
    pub fn new(now: SystemTime) -> Status<P> {
        Status {
            newer: None,
            looking: false,
            updating: false,
            asked: Asked::No,
            next_look: now,
        }
    }

    /// Whether to look on Hako's own account, which nobody is told of. Hako
    /// looks when this says so.
    pub fn look_when_due(&mut self, now: SystemTime) -> bool {
        // Later than any look is put off to: the clock was set back.
        let due = now >= self.next_look || self.next_look > now + INTERVAL;
        let look = due && !self.looking && !self.updating && !self.in_place();
        self.looking |= look;
        look
    }

    /// The user asks for a look, and is to be told what came of it.
    pub fn ask(&mut self) -> Look {
        if !self.can_ask() {
            return Look::No;
        }
        if let Some(Newer::InPlace { version }) = &self.newer {
            self.asked = Asked::Answered;
            return Look::Known(Answer::Newer {
                version: version.clone(),
            });
        }
        self.asked = Asked::Waiting;
        if self.looking {
            return Look::No;
        }
        self.looking = true;
        Look::Go
    }

    /// A look is over: `Ok(None)` when no version is newer. What it returns is
    /// for the user who asked.
    pub fn looked(
        &mut self,
        found: Result<Option<Release<P>>, ()>,
        now: SystemTime,
    ) -> Option<Answer> {
        self.looking = false;
        self.next_look = now + if found.is_ok() { INTERVAL } else { RETRY };
        // An update goes on with what it started with, and says itself how it
        // ended.
        if self.updating || self.in_place() {
            if self.asked == Asked::Waiting {
                self.asked = Asked::No;
            }
            return None;
        }
        let answer = match found {
            Ok(Some(release)) => {
                let version = release.version.clone();
                self.newer = Some(Newer::Found(release));
                Answer::Newer { version }
            }
            Ok(None) => {
                self.newer = None;
                Answer::Latest
            }
            Err(()) => Answer::Failed,
        };
        if self.asked != Asked::Waiting {
            return None;
        }
        self.asked = Asked::Answered;
        Some(answer)
    }

    /// The answer has left the screen.
    pub fn answered(&mut self) {
        self.asked = Asked::No;
    }

    /// The user wants the newer Hako. `None` when it is already on its way.
    pub fn update(&mut self) -> Option<Step<P>> {
        if self.updating {
            return None;
        }
        let step = match self.newer.as_ref()? {
            Newer::Found(release) => Step::Replace(release.clone()),
            Newer::InPlace { .. } => Step::Open,
        };
        self.updating = true;
        Some(step)
    }

    /// The newer Hako is where this one was started from.
    pub fn replaced(&mut self, version: String) {
        self.newer = Some(Newer::InPlace { version });
    }

    /// The step the user asked for did not work out: it can be asked for again.
    pub fn update_failed(&mut self) {
        self.updating = false;
    }

    pub fn shown(&self) -> Shown {
        Shown {
            marked: self.newer.is_some(),
            update: self.newer.as_ref().map(|newer| {
                if self.updating {
                    ("アップデート中…".to_owned(), false)
                } else {
                    // Hako quits for the newer one, and the answer would stay
                    // on the screen with a button that does nothing.
                    let can_update = self.asked != Asked::Answered;
                    (format!("アップデート（v{}）", newer.version()), can_update)
                }
            }),
            can_ask: self.can_ask(),
        }
    }

    fn can_ask(&self) -> bool {
        self.asked == Asked::No && !self.updating
    }

    fn in_place(&self) -> bool {
        matches!(self.newer, Some(Newer::InPlace { .. }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    fn release(version: &str) -> Release<&'static str> {
        Release {
            version: version.to_owned(),
            package: "package",
        }
    }

    fn newer(version: &str) -> Answer {
        Answer::Newer {
            version: version.to_owned(),
        }
    }

    fn item(text: &str, enabled: bool) -> Option<(String, bool)> {
        Some((text.to_owned(), enabled))
    }

    /// A Hako that started at the time returned.
    fn started() -> (Status<&'static str>, SystemTime) {
        let now = SystemTime::now();
        (Status::new(now), now)
    }

    /// A Hako that has found a newer version by itself.
    fn found(version: &str) -> (Status<&'static str>, SystemTime) {
        let (mut status, now) = started();
        assert!(status.look_when_due(now));
        assert_eq!(status.looked(Ok(Some(release(version))), now), None);
        (status, now)
    }

    #[test]
    fn with_nothing_newer_the_menu_bar_has_no_mark_and_only_the_item_that_asks() {
        let (mut status, now) = started();
        let nothing = Shown {
            marked: false,
            update: None,
            can_ask: true,
        };
        assert_eq!(status.shown(), nothing);
        status.look_when_due(now);
        assert_eq!(status.shown(), nothing);
        status.looked(Ok(None), now);
        assert_eq!(status.shown(), nothing);
    }

    #[test]
    fn a_newer_version_shows_as_a_mark_and_an_item_with_its_number() {
        let (status, _) = found("0.3.0");
        assert_eq!(
            status.shown(),
            Shown {
                marked: true,
                update: item("アップデート（v0.3.0）", true),
                can_ask: true,
            }
        );
    }

    #[test]
    fn looks_at_the_start_and_every_three_hours() {
        let (mut status, now) = started();
        assert!(status.look_when_due(now));
        status.looked(Ok(None), now);
        assert!(!status.look_when_due(now + INTERVAL - MINUTE));
        assert!(status.look_when_due(now + INTERVAL));
    }

    #[test]
    fn looks_again_fifteen_minutes_after_a_look_that_failed_and_tells_nobody() {
        let (mut status, now) = started();
        status.look_when_due(now);
        assert_eq!(status.looked(Err(()), now), None);
        assert!(!status.shown().marked);
        assert!(!status.look_when_due(now + RETRY - MINUTE));
        assert!(status.look_when_due(now + RETRY));
    }

    #[test]
    fn a_clock_set_back_does_not_put_the_next_look_off() {
        let (mut status, now) = started();
        status.look_when_due(now);
        status.looked(Ok(None), now);
        assert!(status.look_when_due(now - 24 * INTERVAL));
    }

    #[test]
    fn one_look_runs_at_a_time() {
        let (mut status, now) = started();
        assert!(status.look_when_due(now));
        assert!(!status.look_when_due(now + 2 * INTERVAL));
        // Asked meanwhile, the look on its way answers.
        assert_eq!(status.ask(), Look::No);
        assert_eq!(status.looked(Ok(None), now), Some(Answer::Latest));
    }

    #[test]
    fn whoever_asks_is_told_what_came_of_it() {
        for (found, answer) in [
            (Ok(Some(release("0.3.0"))), newer("0.3.0")),
            (Ok(None), Answer::Latest),
            (Err(()), Answer::Failed),
        ] {
            let (mut status, now) = started();
            assert_eq!(status.ask(), Look::Go);
            assert_eq!(status.looked(found, now), Some(answer));
        }
    }

    #[test]
    fn asking_again_waits_for_the_answer_to_leave_the_screen() {
        let (mut status, now) = started();
        status.ask();
        assert!(!status.shown().can_ask);
        assert_eq!(status.ask(), Look::No);
        status.looked(Ok(None), now);
        assert!(!status.shown().can_ask);
        assert_eq!(status.ask(), Look::No);
        status.answered();
        assert!(status.shown().can_ask);
        assert_eq!(status.ask(), Look::Go);
    }

    #[test]
    fn the_item_that_updates_waits_for_the_answer_to_leave_the_screen() {
        let (mut status, now) = found("0.3.0");
        status.ask();
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        status.looked(Ok(Some(release("0.3.0"))), now);
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", false));
        status.answered();
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
    }

    #[test]
    fn a_look_by_itself_goes_on_while_an_answer_is_on_the_screen() {
        let (mut status, now) = started();
        status.ask();
        status.looked(Ok(None), now);
        assert!(status.look_when_due(now + INTERVAL));
        // The answer on the screen is to the look before.
        assert_eq!(
            status.looked(Ok(Some(release("0.3.0"))), now + INTERVAL),
            None
        );
        assert!(status.shown().marked);
    }

    #[test]
    fn a_later_look_changes_what_is_offered() {
        let (mut status, now) = found("0.3.0");
        status.looked(Err(()), now);
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        status.looked(Ok(Some(release("0.4.0"))), now);
        assert_eq!(status.shown().update, item("アップデート（v0.4.0）", true));
        assert_eq!(status.update(), Some(Step::Replace(release("0.4.0"))));
        status.update_failed();
        // The release was taken back.
        status.looked(Ok(None), now);
        assert_eq!(status.shown().update, None);
        assert!(!status.shown().marked);
        assert_eq!(status.update(), None);
    }

    #[test]
    fn updates_once_however_many_times_it_is_asked_to() {
        let (mut status, now) = found("0.3.0");
        assert_eq!(status.update(), Some(Step::Replace(release("0.3.0"))));
        assert_eq!(status.update(), None);
        assert_eq!(
            status.shown(),
            Shown {
                marked: true,
                update: item("アップデート中…", false),
                can_ask: false,
            }
        );
        assert_eq!(status.ask(), Look::No);
        assert!(!status.look_when_due(now + INTERVAL));
    }

    #[test]
    fn a_look_that_ends_during_an_update_leaves_the_menu_as_it_is() {
        let (mut status, now) = found("0.3.0");
        assert!(status.look_when_due(now + INTERVAL));
        status.update();
        status.looked(Ok(None), now + INTERVAL);
        assert_eq!(status.shown().update, item("アップデート中…", false));
        assert!(status.shown().marked);
    }

    #[test]
    fn an_update_that_failed_can_be_asked_for_again() {
        let (mut status, _) = found("0.3.0");
        status.update();
        status.update_failed();
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        assert_eq!(status.update(), Some(Step::Replace(release("0.3.0"))));
    }

    #[test]
    fn a_replaced_hako_that_could_not_be_opened_is_only_opened_again() {
        let (mut status, now) = found("0.3.0");
        status.update();
        status.replaced("0.3.0".to_owned());
        assert_eq!(status.shown().update, item("アップデート中…", false));
        status.update_failed();
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        // This Hako is still the old one, and would find the same again.
        assert!(!status.look_when_due(now + INTERVAL));
        assert_eq!(status.ask(), Look::Known(newer("0.3.0")));
        status.answered();
        assert_eq!(status.update(), Some(Step::Open));
    }
}
