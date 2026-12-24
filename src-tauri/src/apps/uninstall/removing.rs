//! In which order an app and its files go to the Trash, and where that stops.
//! What macOS does is behind [`Mac`], so that the order is tested without one.
//! No Tauri types.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long an app gets to quit before it comes to the front. Most are gone by then. One
/// that is not may ask about what is not saved, which macOS leaves behind the windows of
/// the app in front, and the user is not to force it before they saw that.
const TO_QUIT_UNSEEN: Duration = Duration::from_secs(1);
/// How long it gets while the launcher shows it, and then says that it did not quit.
pub const TO_QUIT: Duration = Duration::from_secs(10);
/// How long it gets once the launcher made way for it, and the user may be answering it.
/// After that they have gone on with it, so it stays, also when it quits later.
pub const TO_ANSWER: Duration = Duration::from_secs(60);
/// How often it is looked whether it did.
pub const LOOK_EVERY: Duration = Duration::from_millis(100);

/// What the order asks of macOS.
pub trait Mac {
    /// The processes of the app at `app` and of the helpers inside it.
    fn processes(&self, app: &Path) -> Vec<i32>;
    /// Asks `processes` to quit, or stops them at once.
    fn quit(&self, processes: &[i32], by_force: bool);
    /// Brings what still runs of `processes` to the front, unless the user went to another
    /// app. The launcher makes way for it once it is there. Whether that is over: it is to
    /// be asked again while the user types in the launcher.
    fn bring_forward(&self, processes: &[i32]) -> bool;
    /// Whether the user sees in the launcher how far it is.
    fn is_watched(&self) -> bool;
    /// Whether any of `processes` still runs.
    fn runs(&self, processes: &[i32]) -> bool;
    /// Waits for `time`.
    fn wait(&self, time: Duration);
    /// Has what is started at login from `agents` stop.
    fn unload(&self, agents: &[PathBuf]);
    /// Moves `places` to the Trash. Answers once that is over, however long the
    /// user takes to type the password of the Mac.
    fn trash(&self, places: &[PathBuf]) -> Result<(), Refusal>;
}

/// Why macOS moved something, or all of it, not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The user did not type the password.
    Cancelled,
    Failed(String),
}

/// What the user was shown and agreed to.
#[derive(Debug, Clone)]
pub struct Shown {
    pub app: PathBuf,
    /// Which file the app was then, to tell it from another one there later.
    pub identity: Option<Identity>,
    /// The files that start something of the app at login.
    pub agents: Vec<PathBuf>,
    pub others: Vec<PathBuf>,
}

/// How it ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// The app did not quit in time. Nothing was moved.
    StillRuns,
    /// The user does not let Hako have the Finder move files. Nothing was done.
    Forbidden,
    /// The user called it off while the app was to quit. Nothing was moved.
    CalledOff,
    /// The user did not type the password for the app. Nothing was moved.
    Cancelled,
    /// The app is not there any more, as when it was uninstalled twice. Nothing was moved.
    Gone,
    /// macOS did not move the app, nor was anything else moved.
    AppStays(String),
    /// The app is in the Trash. `left` is what was to go there too and did not.
    Moved { left: Vec<PathBuf> },
}

/// Quits the app and moves it to the Trash, and then its files. Nothing of it is
/// touched before the app itself is gone, as an app that stays needs them.
///
/// `moves` is asked once nothing but the moving is left, and says whether the user still
/// wants it: from then on it is not called off any more. `ours` says, once the app is gone, whether a file is still of this app alone:
/// another app may have been installed since the list was shown. Nothing that was
/// not shown is added.
pub fn remove(
    mac: &impl Mac,
    shown: &Shown,
    by_force: bool,
    called_off: impl Fn() -> bool,
    moves: impl FnOnce() -> bool,
    ours: impl Fn(&Path) -> bool,
) -> Ended {
    // Another app may have been waited for before this one.
    if called_off() {
        return Ended::CalledOff;
    }
    // Not to quit another one for nothing.
    if let Err(ended) = is_shown_one(shown) {
        return ended;
    }
    // Only the processes there are now: an app that starts itself again has quit.
    let processes = mac.processes(&shown.app);
    if !processes.is_empty() {
        mac.quit(&processes, by_force);
        let mut waited = Duration::ZERO;
        // One that is forced asks nothing.
        let mut came_forward = by_force;
        while mac.runs(&processes) {
            if called_off() {
                return Ended::CalledOff;
            }
            if waited >= TO_ANSWER || waited >= TO_QUIT && (by_force || mac.is_watched()) {
                return Ended::StillRuns;
            }
            if waited >= TO_QUIT_UNSEEN && !came_forward {
                came_forward = mac.bring_forward(&processes);
            }
            mac.wait(LOOK_EVERY);
            waited += LOOK_EVERY;
        }
    }
    if !moves() {
        return Ended::CalledOff;
    }

    // The user may have moved it meanwhile, or it may have put its next version there
    // as it quit, which its files are for.
    let app = match is_shown_one(shown) {
        Ok(app) => app,
        Err(ended) => return ended,
    };
    let moved = mac.trash(&paths(&app));
    // What is at the place tells, not the answer: it may tell of an error after
    // the app was moved.
    if !still_there(&app).is_empty() {
        return match moved {
            Err(Refusal::Cancelled) => Ended::Cancelled,
            Err(Refusal::Failed(why)) => Ended::AppStays(why),
            Ok(()) => Ended::AppStays("macOS said it was moved".to_owned()),
        };
    }

    // One that updates itself as it quits puts the new version there, which needs them.
    if !there([&shown.app]).is_empty() {
        return Ended::AppStays("another one came in its place".to_owned());
    }

    let agents = paths(&there(shown.agents.iter().filter(|place| ours(place))));
    if !agents.is_empty() {
        mac.unload(&agents);
    }
    let files = there(
        shown
            .agents
            .iter()
            .chain(&shown.others)
            .filter(|place| ours(place)),
    );
    Ended::Moved {
        left: trash_all(mac, files),
    }
}

/// The app when it is still the one that was shown, or how it ends when it is not.
fn is_shown_one(shown: &Shown) -> Result<Vec<Found>, Ended> {
    let app = there([&shown.app]);
    match app.first() {
        None => Err(Ended::Gone),
        Some(found) if Some(found.identity) == shown.identity => Ok(app),
        Some(_) => Err(Ended::AppStays(
            "it is not the one that was shown".to_owned(),
        )),
    }
}

/// Moves `files` to the Trash and answers with those that stay. The Finder moves
/// none when it refuses one, so they are then asked for one by one. A password
/// that was not typed is not asked for again.
fn trash_all(mac: &impl Mac, files: Vec<Found>) -> Vec<PathBuf> {
    if files.is_empty() {
        return Vec::new();
    }
    if let Err(Refusal::Failed(_)) = mac.trash(&paths(&files)) {
        for file in still_there(&files) {
            if mac.trash(&[file]) == Err(Refusal::Cancelled) {
                break;
            }
        }
    }
    still_there(&files)
}

/// The disk of a file, and its number there.
pub type Identity = (u64, u64);

/// A file as it was when it was to be moved.
#[derive(Debug)]
struct Found {
    place: PathBuf,
    identity: Identity,
}

/// The ones of `places` that exist. The Finder refuses all when one does not.
fn there<'a>(places: impl IntoIterator<Item = &'a PathBuf>) -> Vec<Found> {
    places
        .into_iter()
        .filter_map(|place| {
            identity(place).map(|identity| Found {
                place: place.clone(),
                identity,
            })
        })
        .collect()
}

/// The places of `files` where the same file still is. macOS writes some settings
/// again under the same name, which is a new file.
fn still_there(files: &[Found]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|file| identity(&file.place) == Some(file.identity))
        .map(|file| file.place.clone())
        .collect()
}

fn paths(files: &[Found]) -> Vec<PathBuf> {
    files.iter().map(|file| file.place.clone()).collect()
}

/// What tells the file at `place` from another one there later. A link is itself
/// and not what it leads to.
pub fn identity(place: &Path) -> Option<Identity> {
    fs::symlink_metadata(place)
        .ok()
        .map(|data| (data.dev(), data.ino()))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::testing::Folder;

    /// A Mac with real files, whose Finder and apps do as a test says.
    struct Pretend {
        folder: Folder,
        trash: Folder,
        shown: Shown,
        /// How long the app takes to quit, or that it does not run.
        quits_after: Option<Duration>,
        /// The names the Finder refuses, and why.
        refuses: Vec<(&'static str, Refusal)>,
        /// Whether something new is at each place as soon as the old is gone.
        updates: bool,
        clock: Cell<Duration>,
        forced: Cell<bool>,
        /// Whether it comes to the front when asked to, which the launcher makes way for.
        comes_forward: bool,
        /// Until when the user types in the launcher.
        types_until: Duration,
        watched: Cell<bool>,
        /// What was asked, in order.
        asked: RefCell<Vec<String>>,
    }

    impl Pretend {
        fn new() -> Pretend {
            let folder = Folder::new();
            let place = |name: &str| {
                let place = folder.join(name);
                fs::write(&place, name).unwrap();
                place
            };
            let app = place("Tool.app");
            let shown = Shown {
                identity: identity(&app),
                app,
                agents: vec![place("agent.plist")],
                others: vec![place("support"), place("caches")],
            };
            Pretend {
                folder,
                trash: Folder::new(),
                shown,
                quits_after: None,
                refuses: Vec::new(),
                updates: false,
                clock: Cell::default(),
                forced: Cell::default(),
                comes_forward: false,
                types_until: Duration::ZERO,
                watched: Cell::new(true),
                asked: RefCell::default(),
            }
        }

        fn remove(&self) -> Ended {
            remove(self, &self.shown, false, || false, || true, |_| true)
        }

        fn ask(&self, what: &str, places: &[PathBuf]) {
            let names: Vec<_> = places.iter().map(|place| name(place)).collect();
            self.asked
                .borrow_mut()
                .push(format!("{what} {}", names.join(" ")));
        }

        fn asked(&self) -> Vec<String> {
            self.asked.borrow().clone()
        }

        /// The names of the files that are still at their places.
        fn stay(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(self.folder.path())
                .unwrap()
                .map(|entry| name(&entry.unwrap().path()))
                .collect();
            names.sort();
            names
        }
    }

    fn name(place: &Path) -> String {
        place.file_name().unwrap().to_string_lossy().into_owned()
    }

    const EVERYTHING: [&str; 4] = ["Tool.app", "agent.plist", "caches", "support"];

    impl Mac for Pretend {
        fn processes(&self, _app: &Path) -> Vec<i32> {
            self.quits_after.map_or(Vec::new(), |_| vec![1, 2])
        }
        fn quit(&self, processes: &[i32], by_force: bool) {
            assert_eq!(processes, [1, 2]);
            self.forced.set(by_force);
            self.ask("quit", &[]);
        }
        fn bring_forward(&self, _processes: &[i32]) -> bool {
            if self.clock.get() < self.types_until {
                return false;
            }
            self.ask("bring forward", &[]);
            if self.comes_forward {
                self.watched.set(false);
            }
            true
        }
        fn is_watched(&self) -> bool {
            self.watched.get()
        }
        fn runs(&self, _processes: &[i32]) -> bool {
            !self.forced.get() && self.quits_after.is_some_and(|time| self.clock.get() < time)
        }
        fn wait(&self, time: Duration) {
            self.clock.set(self.clock.get() + time);
        }
        fn unload(&self, agents: &[PathBuf]) {
            self.ask("unload", agents);
        }
        /// Moves all or none, as the Finder does.
        fn trash(&self, places: &[PathBuf]) -> Result<(), Refusal> {
            self.ask("trash", places);
            if places.iter().any(|place| !place.exists()) {
                return Err(Refusal::Failed("one is not there".to_owned()));
            }
            for (refused, why) in &self.refuses {
                if places.iter().any(|place| name(place) == *refused) {
                    return Err(why.clone());
                }
            }
            for place in places {
                // As the Trash does, which keeps the number of the old one in use.
                let kept = format!("{}.trashed", name(place));
                fs::rename(place, self.trash.join(kept)).unwrap();
                if self.updates {
                    fs::write(place, "new").unwrap();
                }
            }
            Ok(())
        }
    }

    fn failed() -> Refusal {
        Refusal::Failed("no".to_owned())
    }

    #[test]
    fn moves_the_app_first_and_its_files_once_it_is_gone() {
        let mac = Pretend::new();
        assert_eq!(mac.remove(), Ended::Moved { left: Vec::new() });
        assert_eq!(
            mac.asked(),
            [
                "trash Tool.app",
                "unload agent.plist",
                "trash agent.plist support caches"
            ]
        );
        assert!(mac.stay().is_empty());
    }

    #[test]
    fn waits_for_an_app_that_runs_to_quit() {
        let mut mac = Pretend::new();
        mac.quits_after = Some(TO_QUIT);
        assert_eq!(mac.remove(), Ended::Moved { left: Vec::new() });
        assert_eq!(
            mac.asked()[..3],
            ["quit ", "bring forward ", "trash Tool.app"]
        );

        // One that quits as most do is not seen again.
        let mut mac = Pretend::new();
        mac.quits_after = Some(TO_QUIT_UNSEEN);
        assert_eq!(mac.remove(), Ended::Moved { left: Vec::new() });
        assert_eq!(mac.asked()[..2], ["quit ", "trash Tool.app"]);
    }

    #[test]
    fn waits_for_the_answer_to_an_app_that_came_to_the_front() {
        let mut mac = Pretend::new();
        mac.comes_forward = true;
        mac.quits_after = Some(TO_ANSWER);
        assert_eq!(mac.remove(), Ended::Moved { left: Vec::new() });

        // Which it does not under the keys of the user.
        let mut mac = Pretend::new();
        mac.watched.set(false);
        mac.types_until = Duration::from_secs(20);
        mac.quits_after = Some(Duration::from_secs(19));
        assert_eq!(mac.remove(), Ended::Moved { left: Vec::new() });
        assert_eq!(mac.asked()[..2], ["quit ", "trash Tool.app"]);
        mac = Pretend::new();
        mac.watched.set(false);
        mac.types_until = Duration::from_secs(20);
        mac.quits_after = Some(Duration::from_secs(21));
        assert_eq!(mac.remove(), Ended::Moved { left: Vec::new() });
        assert_eq!(mac.asked()[..2], ["quit ", "bring forward "]);
    }

    #[test]
    fn leaves_an_app_whose_user_saves_and_quits_it_later() {
        let mut mac = Pretend::new();
        mac.comes_forward = true;
        mac.quits_after = Some(TO_ANSWER + LOOK_EVERY);
        assert_eq!(mac.remove(), Ended::StillRuns);
        assert_eq!(mac.asked(), ["quit ", "bring forward "]);

        // It quits, and nothing goes on for it.
        mac.clock.set(TO_ANSWER * 2);
        assert!(!mac.runs(&[1, 2]));
        assert_eq!(mac.stay(), EVERYTHING);
    }

    #[test]
    fn moves_nothing_of_an_app_that_does_not_quit_until_it_is_forced_to() {
        let mut mac = Pretend::new();
        mac.quits_after = Some(TO_QUIT + LOOK_EVERY);
        assert_eq!(mac.remove(), Ended::StillRuns);
        assert_eq!(mac.stay(), EVERYTHING);

        mac.clock.set(Duration::ZERO);
        let forced = remove(&mac, &mac.shown, true, || false, || true, |_| true);
        assert_eq!(forced, Ended::Moved { left: Vec::new() });
    }

    #[test]
    fn moves_nothing_once_it_is_called_off() {
        let mut mac = Pretend::new();
        mac.quits_after = Some(Duration::from_secs(5));
        let after = |time| {
            let is_after = || mac.clock.get() >= time;
            remove(&mac, &mac.shown, false, is_after, || !is_after(), |_| true)
        };
        // While it waited for another app.
        assert_eq!(after(Duration::ZERO), Ended::CalledOff);
        assert!(mac.asked().is_empty());

        assert_eq!(after(Duration::from_secs(2)), Ended::CalledOff);

        // At the moment the app quit.
        mac.clock.set(Duration::ZERO);
        assert_eq!(after(Duration::from_secs(5)), Ended::CalledOff);
        assert_eq!(mac.stay(), EVERYTHING);
    }

    #[test]
    fn touches_no_file_while_the_app_stays() {
        for (why, ended) in [
            (Refusal::Cancelled, Ended::Cancelled),
            (failed(), Ended::AppStays("no".to_owned())),
        ] {
            let mut mac = Pretend::new();
            mac.refuses = vec![("Tool.app", why)];
            assert_eq!(mac.remove(), ended);
            assert_eq!(mac.asked(), ["trash Tool.app"]);
            assert_eq!(mac.stay(), EVERYTHING);
        }
    }

    #[test]
    fn touches_no_file_when_another_app_comes_in_the_place_of_the_one_moved() {
        let mut mac = Pretend::new();
        mac.updates = true;
        assert!(matches!(mac.remove(), Ended::AppStays(_)));
        assert_eq!(mac.asked(), ["trash Tool.app"]);
        assert_eq!(mac.stay(), EVERYTHING);
    }

    #[test]
    fn asks_one_by_one_when_the_finder_refuses_them_together() {
        let mut mac = Pretend::new();
        mac.refuses = vec![("support", failed())];
        let left = vec![mac.folder.join("support")];
        assert_eq!(mac.remove(), Ended::Moved { left });
        assert_eq!(mac.stay(), ["support"]);
    }

    #[test]
    fn does_not_ask_for_the_password_again() {
        let mut mac = Pretend::new();
        mac.refuses = vec![("agent.plist", Refusal::Cancelled)];
        let left = ["agent.plist", "support", "caches"].map(|name| mac.folder.join(name));
        assert_eq!(
            mac.remove(),
            Ended::Moved {
                left: left.to_vec()
            }
        );
        assert_eq!(mac.asked().len(), 3);

        // Nor when it is not typed for the first of several.
        let mut mac = Pretend::new();
        mac.refuses = vec![("caches", failed()), ("agent.plist", Refusal::Cancelled)];
        mac.remove();
        assert_eq!(mac.asked().last().unwrap(), "trash agent.plist");
        assert_eq!(mac.stay(), ["agent.plist", "caches", "support"]);
    }

    #[test]
    fn touches_nothing_when_the_app_is_not_the_one_that_was_shown() {
        let mut mac = Pretend::new();
        mac.quits_after = Some(LOOK_EVERY);
        fs::rename(&mac.shown.app, mac.trash.join("moved")).unwrap();
        assert_eq!(mac.remove(), Ended::Gone);

        fs::write(&mac.shown.app, "another").unwrap();
        assert!(matches!(mac.remove(), Ended::AppStays(_)));
        assert!(mac.asked().is_empty());
        assert_eq!(mac.stay(), EVERYTHING);
    }

    #[test]
    fn moves_the_others_when_one_is_gone_already() {
        let mac = Pretend::new();
        fs::remove_file(mac.folder.join("support")).unwrap();
        assert_eq!(mac.remove(), Ended::Moved { left: Vec::new() });
        assert_eq!(mac.asked().last().unwrap(), "trash agent.plist caches");
    }

    #[test]
    fn leaves_what_another_app_uses_by_now_and_what_was_not_shown() {
        let mac = Pretend::new();
        fs::write(mac.folder.join("new"), "").unwrap();
        let ours = |place: &Path| !["agent.plist", "support"].contains(&name(place).as_str());
        // It is no failure, so it is not among what is left.
        assert_eq!(
            remove(&mac, &mac.shown, false, || false, || true, ours),
            Ended::Moved { left: Vec::new() }
        );
        assert_eq!(mac.asked(), ["trash Tool.app", "trash caches"]);
        assert_eq!(mac.stay(), ["agent.plist", "new", "support"]);
    }

    #[test]
    fn does_not_take_a_file_written_again_for_one_that_stays() {
        let folder = Folder::new();
        let place = folder.join("settings.plist");
        fs::write(&place, "old").unwrap();
        let files = there([&place]);
        assert_eq!(still_there(&files), std::slice::from_ref(&place));

        // The old one is kept, as the Trash does, so its number is not used again.
        fs::rename(&place, folder.join("in the Trash")).unwrap();
        fs::write(&place, "new").unwrap();
        assert!(still_there(&files).is_empty());
    }

    #[test]
    fn moves_a_link_and_not_what_it_leads_to() {
        let folder = Folder::new();
        let link = folder.join("link");
        std::os::unix::fs::symlink(folder.join("nowhere"), &link).unwrap();
        assert_eq!(paths(&there([&link])), [link]);
    }
}
