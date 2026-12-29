//! What Hako knows about a newer version of itself, what it is doing about it,
//! and what the menu bar and the launcher show of that. Pure, no Tauri types.

use std::time::{Duration, SystemTime};

/// How long after an answer Hako looks again.
const INTERVAL: Duration = Duration::from_secs(3 * 60 * 60);
/// How long after a look that failed: a Mac that has just started or woken
/// often has no network yet.
const RETRY: Duration = Duration::from_secs(15 * 60);
/// How long after an update that failed Hako tries again by itself.
const TRY_AGAIN: Duration = Duration::from_secs(3 * 60 * 60);
/// How long a newer Hako waits for a time to update before the icon is marked.
const PATIENCE: Duration = Duration::from_secs(24 * 60 * 60);

/// A newer Hako: its version, and what it is downloaded with.
#[derive(Clone, Debug, PartialEq)]
pub struct Release<P> {
    pub version: String,
    pub package: P,
}

#[derive(Clone, Debug, PartialEq)]
enum Newer<P, D> {
    /// It can be downloaded.
    Found(Release<P>),
    /// It only has to be put in the place of this Hako.
    Downloaded(Release<P>, D),
    /// It is where this Hako was started from, which only has to be opened.
    InPlace { version: String },
}

impl<P, D> Newer<P, D> {
    fn version(&self) -> &str {
        match self {
            Newer::Found(release) | Newer::Downloaded(release, _) => &release.version,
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

/// What comes next for the newer Hako to run.
#[derive(Debug, PartialEq)]
pub enum Step<P, D> {
    Download(Release<P>),
    Replace(Release<P>, D),
    Open,
    /// The user has Hako restart, whether there is a newer one or not.
    Restart,
}

/// Which step it is, of those that lead to the newer one.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Takes {
    Download,
    Replace,
    Open,
}

impl Takes {
    fn of<P, D>(step: &Step<P, D>) -> Option<Takes> {
        match step {
            Step::Download(_) => Some(Takes::Download),
            Step::Replace(..) => Some(Takes::Replace),
            Step::Open => Some(Takes::Open),
            Step::Restart => None,
        }
    }
}

/// The icon in the menu bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    Plain,
    /// It has a dot: Hako does not update by itself.
    Marked,
    /// It moves: the user waits for the newer Hako.
    Updating,
}

/// What the menu bar shows. The launcher lists the items that can be pressed.
#[derive(Debug, PartialEq)]
pub struct Shown {
    pub icon: Icon,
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

/// Whether a step is being taken, and for whom.
#[derive(Clone, Copy, PartialEq)]
enum Updating {
    No,
    /// Nobody is told of it, also when it fails.
    ByItself,
    /// The user waits for the newer Hako, so every step left is taken.
    ForTheUser,
    /// Hako restarts for the user. A download that is on its way goes on until then.
    Restarting,
}

pub struct Status<P, D> {
    newer: Option<Newer<P, D>>,
    /// When this Hako first found a newer one.
    found_at: SystemTime,
    /// Whether Hako cannot update by itself, or has not for long.
    stuck: bool,
    looking: bool,
    updating: Updating,
    asked: Asked,
    /// Whether the user has Hako restart once the newer one is in place.
    restarts: bool,
    /// The step towards the newer one that is taken now, also while Hako restarts.
    takes: Option<Takes>,
    /// How many dialogs say that an update failed.
    failures_on_screen: usize,
    next_look: SystemTime,
    /// When Hako may take the next step by itself.
    next_try: SystemTime,
}

impl<P: Clone, D: Clone> Status<P, D> {
    /// A Hako that has just started looks at once.
    pub fn new(now: SystemTime) -> Status<P, D> {
        Status {
            newer: None,
            found_at: now,
            stuck: false,
            looking: false,
            updating: Updating::No,
            asked: Asked::No,
            restarts: false,
            takes: None,
            failures_on_screen: 0,
            next_look: now,
            next_try: now,
        }
    }

    /// Whether to look on Hako's own account, which nobody is told of. Hako
    /// looks when this says so.
    pub fn look_when_due(&mut self, now: SystemTime) -> bool {
        let look = is_due(self.next_look, now)
            && !self.looking
            && self.updating != Updating::ForTheUser
            && !self.in_place();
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
        // An update for the user goes on with what it started with, and says
        // itself how it ended.
        if self.updating == Updating::ForTheUser {
            if self.asked == Asked::Waiting {
                self.asked = Asked::No;
            }
            return None;
        }
        let answer = match (found, &self.newer) {
            // It was put in place during the look.
            (_, Some(Newer::InPlace { version })) => Answer::Newer {
                version: version.clone(),
            },
            (Ok(Some(release)), newer) => {
                let version = release.version.clone();
                if newer.is_none() {
                    self.found_at = now;
                }
                let downloaded = matches!(
                    newer,
                    Some(Newer::Downloaded(downloaded, _)) if downloaded.version == version
                );
                if !downloaded {
                    self.newer = Some(Newer::Found(release));
                }
                Answer::Newer { version }
            }
            (Ok(None), _) => {
                self.newer = None;
                self.stuck = false;
                Answer::Latest
            }
            (Err(()), _) => Answer::Failed,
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

    /// Whether a newer Hako is known and not running yet.
    pub fn is_waiting(&self) -> bool {
        self.newer.is_some()
    }

    /// The step to take on Hako's own account, given whether Hako is in use
    /// and whether it can replace the app it runs from without asking for a
    /// password. A dialog of an update counts as in use too.
    pub fn by_itself(
        &mut self,
        now: SystemTime,
        in_use: bool,
        can_replace: bool,
    ) -> Option<Step<P, D>> {
        let newer = self.newer.as_ref()?;
        let barred = !can_replace && !matches!(newer, Newer::InPlace { .. });
        self.stuck = barred || now >= self.found_at + PATIENCE;
        if self.updating != Updating::No || barred || !is_due(self.next_try, now) {
            return None;
        }
        let step = self.step()?;
        let in_use = in_use || self.asked != Asked::No || self.failures_on_screen > 0;
        if in_use && !matches!(step, Step::Download(_)) {
            return None;
        }
        self.updating = Updating::ByItself;
        self.takes = Takes::of(&step);
        Some(step)
    }

    /// The user wants the newer Hako. `None` when the step on its way goes on
    /// for the user, or there is none to take.
    pub fn update(&mut self) -> Option<Step<P, D>> {
        let step = match self.updating {
            Updating::No => self.step()?,
            Updating::ByItself => {
                self.updating = Updating::ForTheUser;
                return None;
            }
            Updating::ForTheUser | Updating::Restarting => return None,
        };
        self.updating = Updating::ForTheUser;
        self.takes = Takes::of(&step);
        Some(step)
    }

    /// The user has Hako restart. `None` when it is about to in any case, or once the app
    /// is not in the middle of being replaced any more.
    pub fn restart(&mut self) -> Option<Step<P, D>> {
        let is_free = match self.updating {
            Updating::No => true,
            Updating::Restarting => false,
            // It is about to.
            _ if self.takes == Some(Takes::Open) => {
                self.updating = Updating::ForTheUser;
                false
            }
            Updating::ByItself if self.takes == Some(Takes::Download) => true,
            // After it, if it does not come to that by itself.
            _ => {
                self.restarts = true;
                false
            }
        };
        if !is_free {
            return None;
        }
        self.updating = Updating::Restarting;
        Some(Step::Restart)
    }

    /// Whether the step on its way is one that Hako takes by itself.
    pub fn is_by_itself(&self) -> bool {
        self.updating == Updating::ByItself
    }

    /// The user got to use Hako just before a step that it was to take by itself. Not when
    /// they want it by now.
    pub fn put_off(&mut self) -> bool {
        let puts_off = self.is_by_itself();
        if puts_off {
            self.updating = Updating::No;
            self.takes = None;
        }
        puts_off
    }

    /// The download is over. What this and `replaced` return is the step that
    /// is left for the user who waits.
    pub fn downloaded(&mut self, version: &str, download: D) -> Option<Step<P, D>> {
        // A look may have found another version meanwhile.
        if let Some(Newer::Found(release)) = &self.newer
            && release.version == version
        {
            self.newer = Some(Newer::Downloaded(release.clone(), download));
        }
        self.go_on()
    }

    /// The newer Hako is where this one was started from.
    pub fn replaced(&mut self, version: String) -> Option<Step<P, D>> {
        self.newer = Some(Newer::InPlace { version });
        self.go_on()
    }

    /// A step did not work out, and says whether the user is to be told, who
    /// can ask for it again.
    pub fn failed(&mut self, now: SystemTime) -> bool {
        self.next_try = now + TRY_AGAIN;
        self.takes = None;
        if self.updating == Updating::Restarting {
            return false;
        }
        let tell = self.updating == Updating::ForTheUser;
        self.updating = Updating::No;
        self.failures_on_screen += usize::from(tell);
        tell
    }

    /// The restart that waited for the step that is over now.
    pub fn restart_if_asked(&mut self) -> Option<Step<P, D>> {
        let restarts = std::mem::take(&mut self.restarts);
        restarts.then(|| self.restart()).flatten()
    }

    /// Hako did not restart, and the user is to be told.
    pub fn restart_failed(&mut self) {
        self.updating = if self.takes.is_some() {
            Updating::ByItself
        } else {
            Updating::No
        };
        self.failures_on_screen += 1;
    }

    /// The dialog that says so has left the screen.
    pub fn failure_read(&mut self) {
        self.failures_on_screen -= 1;
    }

    pub fn shown(&self) -> Shown {
        Shown {
            icon: match self.updating {
                Updating::ForTheUser => Icon::Updating,
                _ if self.stuck => Icon::Marked,
                _ => Icon::Plain,
            },
            update: self.newer.as_ref().map(|newer| {
                if self.updating == Updating::ForTheUser {
                    ("アップデート中…".to_owned(), false)
                } else {
                    // Hako quits for the newer one, and the answer would stay
                    // on the screen with a button that does nothing.
                    let can_update =
                        self.asked != Asked::Answered && self.updating != Updating::Restarting;
                    (format!("アップデート（v{}）", newer.version()), can_update)
                }
            }),
            can_ask: self.can_ask(),
        }
    }

    /// After a step: the next one when the user waits, and otherwise none until
    /// `by_itself` says so.
    fn go_on(&mut self) -> Option<Step<P, D>> {
        let next = match self.updating {
            Updating::Restarting => {
                self.takes = None;
                return None;
            }
            Updating::ForTheUser => self.step(),
            _ => None,
        };
        self.takes = next.as_ref().and_then(Takes::of);
        // That has Hako restart too.
        self.restarts &= self.takes != Some(Takes::Open);
        if next.is_none() {
            self.updating = Updating::No;
        }
        next.or_else(|| self.restart_if_asked())
    }

    fn step(&self) -> Option<Step<P, D>> {
        Some(match self.newer.as_ref()? {
            Newer::Found(release) => Step::Download(release.clone()),
            Newer::Downloaded(release, download) => {
                Step::Replace(release.clone(), download.clone())
            }
            Newer::InPlace { .. } => Step::Open,
        })
    }

    fn can_ask(&self) -> bool {
        self.asked == Asked::No
            && !matches!(self.updating, Updating::ForTheUser | Updating::Restarting)
    }

    fn in_place(&self) -> bool {
        matches!(self.newer, Some(Newer::InPlace { .. }))
    }
}

/// Whether the time has come. Nothing is put off for longer than `INTERVAL`:
/// a time later than that means that the clock was set back.
fn is_due(at: SystemTime, now: SystemTime) -> bool {
    now >= at || at > now + INTERVAL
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

    fn download(version: &str) -> Option<Step<&'static str, &'static str>> {
        Some(Step::Download(release(version)))
    }

    fn replace(version: &str) -> Option<Step<&'static str, &'static str>> {
        Some(Step::Replace(release(version), "download"))
    }

    /// A Hako that started at the time returned.
    fn started() -> (Status<&'static str, &'static str>, SystemTime) {
        let now = SystemTime::now();
        (Status::new(now), now)
    }

    /// A Hako that has found a newer version by itself.
    fn found(version: &str) -> (Status<&'static str, &'static str>, SystemTime) {
        let (mut status, now) = started();
        assert!(status.look_when_due(now));
        assert_eq!(status.looked(Ok(Some(release(version))), now), None);
        (status, now)
    }

    /// One that has downloaded it too.
    fn downloaded(version: &str) -> (Status<&'static str, &'static str>, SystemTime) {
        let (mut status, now) = found(version);
        assert_eq!(status.by_itself(now, true, true), download(version));
        assert_eq!(status.downloaded(version, "download"), None);
        (status, now)
    }

    #[test]
    fn with_nothing_newer_the_menu_bar_has_no_mark_and_only_the_item_that_asks() {
        let (mut status, now) = started();
        let nothing = Shown {
            icon: Icon::Plain,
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
    fn a_newer_version_shows_as_an_item_with_its_number() {
        let (status, _) = found("0.3.0");
        assert_eq!(
            status.shown(),
            Shown {
                icon: Icon::Plain,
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
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", false));
    }

    #[test]
    fn a_later_look_changes_what_is_offered() {
        let (mut status, now) = found("0.3.0");
        status.looked(Err(()), now);
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        status.looked(Ok(Some(release("0.4.0"))), now);
        assert_eq!(status.shown().update, item("アップデート（v0.4.0）", true));
        // The release was taken back.
        status.looked(Ok(None), now);
        assert_eq!(status.shown().update, None);
        assert_eq!(status.update(), None);
    }

    #[test]
    fn an_update_the_user_asks_for_takes_every_step_whatever_is_in_use() {
        let (mut status, now) = found("0.3.0");
        assert_eq!(status.update(), download("0.3.0"));
        assert_eq!(status.update(), None);
        assert_eq!(
            status.shown(),
            Shown {
                icon: Icon::Updating,
                update: item("アップデート中…", false),
                can_ask: false,
            }
        );
        assert_eq!(status.ask(), Look::No);
        assert!(!status.look_when_due(now + INTERVAL));
        assert_eq!(status.by_itself(now, false, true), None);
        assert_eq!(status.downloaded("0.3.0", "download"), replace("0.3.0"));
        assert_eq!(status.replaced("0.3.0".to_owned()), Some(Step::Open));
        assert_eq!(status.shown().update, item("アップデート中…", false));
        assert_eq!(status.shown().icon, Icon::Updating);
    }

    #[test]
    fn a_look_that_ends_during_an_update_for_the_user_leaves_the_menu_as_it_is() {
        let (mut status, now) = found("0.3.0");
        assert!(status.look_when_due(now + INTERVAL));
        status.update();
        status.looked(Ok(None), now + INTERVAL);
        assert_eq!(status.shown().update, item("アップデート中…", false));
    }

    #[test]
    fn an_update_that_failed_for_the_user_is_told_and_can_be_asked_for_again() {
        let (mut status, now) = found("0.3.0");
        status.update();
        assert!(status.failed(now));
        assert_eq!(status.shown().icon, Icon::Plain);
        status.failure_read();
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        let later = now + TRY_AGAIN;
        assert_eq!(status.by_itself(later - MINUTE, false, true), None);
        assert_eq!(status.update(), download("0.3.0"));
    }

    #[test]
    fn a_replaced_hako_that_could_not_be_opened_is_only_opened_again() {
        let (mut status, now) = found("0.3.0");
        status.update();
        status.downloaded("0.3.0", "download");
        status.replaced("0.3.0".to_owned());
        assert!(status.failed(now));
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        // This Hako is still the old one, and would find the same again.
        assert!(!status.look_when_due(now + INTERVAL));
        assert_eq!(status.ask(), Look::Known(newer("0.3.0")));
        status.answered();
        assert_eq!(status.update(), Some(Step::Open));
    }

    #[test]
    fn with_nothing_newer_hako_does_nothing_by_itself() {
        let (mut status, now) = started();
        assert!(!status.is_waiting());
        assert_eq!(status.by_itself(now, false, true), None);
    }

    #[test]
    fn updates_by_itself_once_out_of_use() {
        let (mut status, now) = found("0.3.0");
        assert!(status.is_waiting());
        // The download disturbs nobody.
        assert_eq!(status.by_itself(now, true, true), download("0.3.0"));
        assert_eq!(status.shown().icon, Icon::Plain);
        assert_eq!(status.by_itself(now, false, true), None);
        assert_eq!(status.downloaded("0.3.0", "download"), None);
        assert_eq!(status.by_itself(now, true, true), None);
        assert_eq!(status.by_itself(now, false, true), replace("0.3.0"));
        assert_eq!(status.shown().icon, Icon::Plain);
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        assert_eq!(status.replaced("0.3.0".to_owned()), None);
        assert_eq!(status.by_itself(now, false, true), Some(Step::Open));
        assert_eq!(status.by_itself(now, false, true), None);
        assert_eq!(status.shown().icon, Icon::Plain);
    }

    #[test]
    fn a_hako_used_again_once_replaced_is_opened_when_out_of_use() {
        let (mut status, now) = downloaded("0.3.0");
        status.by_itself(now, false, true);
        status.replaced("0.3.0".to_owned());
        assert_eq!(status.by_itself(now, true, true), None);
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
        assert_eq!(status.by_itself(now, false, true), Some(Step::Open));
    }

    #[test]
    fn a_dialog_of_an_update_counts_as_in_use() {
        let (mut status, now) = downloaded("0.3.0");
        status.ask();
        assert_eq!(status.by_itself(now, false, true), None);
        status.looked(Ok(Some(release("0.3.0"))), now);
        assert_eq!(status.by_itself(now, false, true), None);
        status.answered();
        assert_eq!(status.by_itself(now, false, true), replace("0.3.0"));

        let (mut status, now) = downloaded("0.3.0");
        status.update();
        assert!(status.failed(now));
        let later = now + TRY_AGAIN;
        assert_eq!(status.by_itself(later, false, true), None);
        status.failure_read();
        assert_eq!(status.by_itself(later, false, true), replace("0.3.0"));
    }

    #[test]
    fn a_step_that_failed_by_itself_is_not_told_and_tried_again_after_three_hours() {
        let (mut downloading, now) = found("0.3.0");
        downloading.by_itself(now, false, true);
        let (mut replacing, _) = downloaded("0.3.0");
        replacing.by_itself(now, false, true);
        let (mut opening, _) = downloaded("0.3.0");
        opening.by_itself(now, false, true);
        opening.replaced("0.3.0".to_owned());
        opening.by_itself(now, false, true);

        for (mut status, step) in [
            (downloading, download("0.3.0")),
            (replacing, replace("0.3.0")),
            (opening, Some(Step::Open)),
        ] {
            assert!(!status.failed(now));
            assert_eq!(status.shown().update, item("アップデート（v0.3.0）", true));
            assert_eq!(status.shown().icon, Icon::Plain);
            let later = now + TRY_AGAIN;
            assert_eq!(status.by_itself(later - MINUTE, false, true), None);
            assert_eq!(status.by_itself(later, false, true), step);
            status.failed(later);
            // The user need not wait.
            assert_eq!(status.update(), step);
        }
    }

    #[test]
    fn an_update_asked_for_during_a_step_by_itself_goes_on_for_the_user() {
        let (mut status, now) = found("0.3.0");
        status.by_itself(now, true, true);
        assert_eq!(status.update(), None);
        assert_eq!(status.shown().update, item("アップデート中…", false));
        assert_eq!(status.shown().icon, Icon::Updating);
        assert_eq!(status.downloaded("0.3.0", "download"), replace("0.3.0"));

        let (mut status, now) = found("0.3.0");
        status.by_itself(now, true, true);
        status.update();
        assert!(status.failed(now));
    }

    #[test]
    fn what_was_downloaded_is_kept_for_the_same_version_alone() {
        let (mut status, now) = downloaded("0.3.0");
        status.looked(Ok(Some(release("0.3.0"))), now);
        assert_eq!(status.by_itself(now, true, true), None);
        status.looked(Err(()), now);
        assert_eq!(status.by_itself(now, true, true), None);
        status.looked(Ok(Some(release("0.4.0"))), now);
        assert_eq!(status.by_itself(now, true, true), download("0.4.0"));

        // The release was taken back.
        let (mut status, now) = downloaded("0.3.0");
        status.looked(Ok(None), now);
        assert!(!status.is_waiting());
        assert_eq!(status.by_itself(now, false, true), None);
    }

    #[test]
    fn a_download_of_a_version_no_longer_offered_is_dropped() {
        let (mut status, now) = found("0.3.0");
        status.by_itself(now, true, true);
        status.ask();
        status.looked(Ok(Some(release("0.4.0"))), now);
        assert_eq!(status.downloaded("0.3.0", "download"), None);
        assert_eq!(status.by_itself(now, true, true), download("0.4.0"));

        // The user pressed the item with the later version.
        let (mut status, now) = found("0.3.0");
        status.by_itself(now, true, true);
        status.looked(Ok(Some(release("0.4.0"))), now);
        status.update();
        assert_eq!(status.downloaded("0.3.0", "download"), download("0.4.0"));

        let (mut status, now) = found("0.3.0");
        status.by_itself(now, true, true);
        status.looked(Ok(None), now);
        assert_eq!(status.downloaded("0.3.0", "download"), None);
        assert!(!status.is_waiting());
    }

    #[test]
    fn whoever_asks_while_hako_replaces_itself_is_told_of_what_is_in_place() {
        let (mut status, now) = downloaded("0.3.0");
        status.by_itself(now, false, true);
        assert_eq!(status.ask(), Look::Go);
        status.replaced("0.3.0".to_owned());
        assert_eq!(status.by_itself(now, false, true), None);
        assert_eq!(status.looked(Ok(None), now), Some(newer("0.3.0")));
        assert_eq!(status.shown().update, item("アップデート（v0.3.0）", false));
    }

    #[test]
    fn the_icon_is_marked_at_once_where_hako_cannot_replace_itself() {
        let (mut status, now) = found("0.3.0");
        assert_eq!(status.by_itself(now, false, false), None);
        assert_eq!(status.shown().icon, Icon::Marked);
        // The user can still update, and give the password.
        assert_eq!(status.update(), download("0.3.0"));
        assert_eq!(status.shown().icon, Icon::Updating);
        assert!(status.failed(now));
        assert_eq!(status.by_itself(now + TRY_AGAIN, false, false), None);
        assert_eq!(status.shown().icon, Icon::Marked);
        status.looked(Ok(None), now);
        assert_eq!(status.shown().icon, Icon::Plain);
    }

    #[test]
    fn a_hako_already_in_place_needs_nothing_replaced() {
        let (mut status, now) = downloaded("0.3.0");
        status.by_itself(now, false, true);
        status.replaced("0.3.0".to_owned());
        assert_eq!(status.by_itself(now, false, false), Some(Step::Open));
        assert_eq!(status.shown().icon, Icon::Plain);
    }

    #[test]
    fn the_icon_is_marked_once_a_newer_hako_has_waited_for_a_day() {
        let (mut status, now) = downloaded("0.3.0");
        status.by_itself(now + PATIENCE - MINUTE, true, true);
        assert_eq!(status.shown().icon, Icon::Plain);
        // An even newer version does not start the wait again.
        status.looked(Ok(Some(release("0.4.0"))), now + PATIENCE - MINUTE);
        status.by_itself(now + PATIENCE, true, true);
        assert_eq!(status.shown().icon, Icon::Marked);
    }

    #[test]
    fn a_release_taken_back_starts_the_wait_again() {
        let (mut status, now) = downloaded("0.3.0");
        status.looked(Ok(None), now);
        status.looked(Ok(Some(release("0.4.0"))), now + PATIENCE);
        status.by_itself(now + PATIENCE, true, true);
        assert_eq!(status.shown().icon, Icon::Plain);
    }

    #[test]
    fn restarts_at_once_unless_the_app_is_being_replaced() {
        let now = SystemTime::now();
        let mut status = Status::<(), ()>::new(now);
        assert_eq!(status.restart(), Some(Step::Restart));
        // Only once, and nothing else goes on until then.
        assert_eq!(status.restart(), None);
        assert!(!status.shown().can_ask);
        assert_eq!(status.shown().icon, Icon::Plain);
        status.restart_failed();
        assert!(status.shown().can_ask);

        // A download would only hold it up.
        let release = Release {
            version: "2.0.0".to_owned(),
            package: (),
        };
        status.looked(Ok(Some(release.clone())), now);
        status.failure_read();
        let step = status.by_itself(now, true, true);
        assert_eq!(step, Some(Step::Download(release.clone())));
        assert_eq!(status.restart(), Some(Step::Restart));
        assert_eq!(status.update(), None);
        // It is not begun a second time when Hako stays.
        status.restart_failed();
        status.failure_read();
        assert_eq!(status.by_itself(now, true, true), None);
        assert_eq!(status.restart(), Some(Step::Restart));
        assert_eq!(status.downloaded("2.0.0", ()), None);
        assert_eq!(status.restart(), None);
        status.restart_failed();
        status.failure_read();

        let step = status.by_itself(now, false, true);
        assert_eq!(step, Some(Step::Replace(release, ())));
        assert_eq!(status.restart(), None);
        // It does so also when that did not work out.
        assert!(!status.failed(now));
        assert_eq!(status.restart_if_asked(), Some(Step::Restart));
        assert_eq!(status.restart_if_asked(), None);
    }

    #[test]
    fn restarts_after_an_update_for_the_user_that_failed() {
        let now = SystemTime::now();
        let release = Release {
            version: "2.0.0".to_owned(),
            package: (),
        };
        let mut status = Status::<(), ()>::new(now);
        status.newer = Some(Newer::Found(release.clone()));
        assert_eq!(status.update(), Some(Step::Download(release.clone())));
        assert_eq!(status.restart(), None);
        assert!(status.failed(now));
        assert_eq!(status.restart_if_asked(), Some(Step::Restart));

        // Hako restarts with the newer one, and not once more when that fails.
        let mut status = Status::<(), ()>::new(now);
        status.newer = Some(Newer::Downloaded(release, ()));
        status.update();
        assert_eq!(status.restart(), None);
        assert_eq!(status.replaced("2.0.0".to_owned()), Some(Step::Open));
        assert!(status.failed(now));
        assert_eq!(status.restart_if_asked(), None);
    }

    #[test]
    fn a_step_that_was_put_off_is_taken_once_nobody_uses_hako() {
        let now = SystemTime::now();
        let mut status = Status::<(), ()>::new(now);
        status.newer = Some(Newer::InPlace {
            version: "2.0.0".to_owned(),
        });
        assert_eq!(status.by_itself(now, false, true), Some(Step::Open));
        assert!(status.is_by_itself());
        assert!(status.put_off());
        assert_eq!(status.by_itself(now, true, true), None);
        assert_eq!(status.by_itself(now, false, true), Some(Step::Open));
        // The user wants it by now, whatever they do.
        assert_eq!(status.restart(), None);
        assert!(!status.is_by_itself() && !status.put_off());
        assert_eq!(status.shown().icon, Icon::Updating);
    }
}
