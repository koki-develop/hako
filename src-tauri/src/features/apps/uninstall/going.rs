//! The app that is being uninstalled, as the page shows it: which files go with it, how
//! far that has got, and what comes next as each step ends. No Tauri types.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::leftovers::{Known, Leftover};
use super::removing::{Ended, Identity, Shown};

/// Where it has got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    /// The files are shown, and nothing was done yet.
    Asking,
    /// The app is to quit, after which its files go.
    Quitting,
    /// The app and its files go, which cannot be called off any more.
    Moving,
    /// The app did not quit.
    Stuck,
    /// These files stayed.
    Left,
}

/// An app to uninstall, as the launcher lists it, and what was read from it.
#[derive(Debug, Clone, Default)]
pub struct App {
    pub known: Known,
    /// Which file it is.
    pub identity: Option<Identity>,
    /// What the launcher calls it, and the address of its icon there.
    pub name: String,
    pub icon: String,
    /// Whether it ran when that was last looked at.
    pub runs: bool,
}

/// What goes to the Trash with an app.
#[derive(Debug, Clone, Default)]
pub struct Files {
    /// The app itself first.
    pub all: Vec<Leftover>,
    /// Which of them start something of the app at login.
    pub agents: Vec<PathBuf>,
    /// Whether what they take was looked at.
    pub measured: bool,
}

#[derive(Debug, Clone)]
pub struct Going {
    number: u64,
    pub app: App,
    pub files: Files,
    stage: Stage,
    called_off: Arc<AtomicBool>,
}

impl Going {
    /// What the user was shown and agreed to.
    pub fn shown(&self) -> Shown {
        let app = &self.app.known.path;
        let others = self.files.all.iter().map(|file| &file.place);
        Shown {
            app: app.clone(),
            identity: self.app.identity,
            agents: self.files.agents.clone(),
            others: others
                .filter(|place| *place != app && !self.files.agents.contains(place))
                .cloned()
                .collect(),
        }
    }

    pub fn number(&self) -> u64 {
        self.number
    }

    pub fn is_called_off(&self) -> bool {
        self.called_off.load(Ordering::Relaxed)
    }
}

/// Where the launcher is as something ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launcher {
    Hidden,
    /// It shows this app.
    AtIt,
    /// It shows something else.
    Elsewhere,
}

/// What to do once something has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// The page has something else to show.
    Tell,
    HideLauncher,
    ShowLauncher,
}

/// The app that the page shows, and one whose files stayed, which waits to be shown.
/// What goes on for an app that the page shows no more goes on without this.
#[derive(Debug, Default)]
pub struct Desk {
    count: u64,
    now: Option<Going>,
    later: Option<Going>,
}

impl Desk {
    /// The user asks for an app, whose files are now looked for. Gives its number.
    pub fn ask(&mut self) -> u64 {
        self.count += 1;
        self.count
    }

    /// Takes up the app that was asked for as `number`, now that its files are found.
    /// Whether it does: it does not once the user asked for another one, or for none.
    pub fn open(&mut self, number: u64, app: App, files: Files) -> bool {
        if number != self.count {
            return false;
        }
        self.now = Some(Going {
            number,
            app,
            files,
            stage: Stage::Asking,
            called_off: Arc::default(),
        });
        true
    }

    /// The files have been looked at: some may have to stay after all. Whether the page
    /// shows them.
    pub fn measured(&mut self, number: u64, mut files: Files) -> bool {
        // The app, and then what takes the most, or may.
        if let Some(others) = files.all.get_mut(1..) {
            others.sort_by_key(|file| (file.size.is_some(), Reverse(file.size)));
        }
        let Some(going) = self.now.as_mut().filter(|going| going.number == number) else {
            return false;
        };
        going.files = files;
        true
    }

    /// Whether the user still waits for the files of the app asked for as `number`.
    pub fn is_asked(&self, number: u64) -> bool {
        self.count == number
    }

    pub fn is_at(&self, number: u64) -> bool {
        self.now
            .as_ref()
            .is_some_and(|going| going.number == number)
    }

    pub fn now(&self) -> Option<&Going> {
        self.now.as_ref()
    }

    /// Whether the app runs now, which may have changed since the files were shown.
    pub fn runs(&mut self, is_running: impl FnOnce(&Path) -> bool) {
        if let Some(going) = &mut self.now {
            going.app.runs = is_running(&going.app.known.path);
        }
    }

    /// The user goes on, once what the files take is known to them, with the app forced
    /// to quit only after it did not by itself.
    pub fn go_on(&mut self, by_force: bool) -> Option<Going> {
        let going = self.now.as_mut()?;
        let expected = if by_force {
            Stage::Stuck
        } else {
            Stage::Asking
        };
        if going.stage != expected || !going.files.measured {
            return None;
        }
        going.stage = match going.app.runs {
            true => Stage::Quitting,
            false => Stage::Moving,
        };
        Some(going.clone())
    }

    /// The user goes back, which calls off what is still to come, and an app whose files
    /// are still looked for.
    pub fn call_off(&mut self) {
        self.count += 1;
        if let Some(going) = self.now.take() {
            going.called_off.store(true, Ordering::Relaxed);
        }
    }

    /// Nothing but the moving is left. Whether the user still wants it.
    pub fn moves(&mut self, going: &Going) -> bool {
        if going.is_called_off() {
            return false;
        }
        if let Some(now) = self.now.as_mut().filter(|now| now.number == going.number) {
            now.stage = Stage::Moving;
        }
        true
    }

    /// The page shows it no more.
    pub fn turn_away(&mut self) {
        self.now = None;
    }

    /// The launcher was hidden. Whether something waited for that, which is now to be
    /// shown.
    pub fn take_later(&mut self) -> bool {
        // An app that was asked for is not wanted any more.
        self.count += 1;
        let Some(later) = self.later.take() else {
            return false;
        };
        self.now = Some(later);
        true
    }

    /// What was going on has ended.
    pub fn end(&mut self, mut going: Going, ended: Ended, launcher: Launcher) -> Next {
        let is_shown = launcher == Launcher::AtIt && self.is_at(going.number);
        going.stage = match ended {
            Ended::StillRuns => Stage::Stuck,
            // The app is there as before, and can be asked for again.
            Ended::Cancelled => {
                going.app.runs = false;
                Stage::Asking
            }
            Ended::AppStays(_) => Stage::Left,
            Ended::Moved { left } if !left.is_empty() => {
                going.files.all.retain(|file| left.contains(&file.place));
                Stage::Left
            }
            Ended::Moved { .. } | Ended::Gone if is_shown => return Next::HideLauncher,
            Ended::Moved { .. } | Ended::Gone | Ended::CalledOff | Ended::Forbidden => {
                return Next::Nothing;
            }
        };
        if is_shown {
            self.now = Some(going);
            return Next::Tell;
        }
        match launcher {
            // The user went on to something else, and the app is still there.
            _ if going.stage != Stage::Left => Next::Nothing,
            Launcher::Hidden => {
                self.now = Some(going);
                Next::ShowLauncher
            }
            _ => {
                self.later = Some(going);
                Next::Nothing
            }
        }
    }
}

/// What the page gets.
#[derive(Debug, PartialEq, Serialize)]
pub struct View {
    name: String,
    icon: String,
    stage: Stage,
    runs: bool,
    measured: bool,
    files: Vec<File>,
}

#[derive(Debug, PartialEq, Serialize)]
struct File {
    name: String,
    folder: String,
    size: Option<u64>,
}

impl View {
    /// The app as the page shows it to someone who is at home in `home`.
    pub fn of(going: &Going, home: &Path) -> View {
        View {
            name: going.app.name.clone(),
            icon: going.app.icon.clone(),
            stage: going.stage,
            runs: going.app.runs,
            measured: going.files.measured,
            files: going
                .files
                .all
                .iter()
                .map(|file| File {
                    name: text(file.place.file_name().map(Path::new)),
                    folder: folder(&file.place, home),
                    size: file.size,
                })
                .collect(),
        }
    }
}

fn folder(place: &Path, home: &Path) -> String {
    let folder = place.parent();
    match folder.and_then(|folder| folder.strip_prefix(home).ok()) {
        Some(inside) if inside.as_os_str().is_empty() => "~".to_owned(),
        Some(inside) => format!("~/{}", inside.display()),
        None => text(folder),
    }
}

fn text(path: Option<&Path>) -> String {
    path.map(|path| path.display().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "/Applications/Tool.app";
    const CACHES: &str = "/Users/koki/Library/Caches/com.tool";
    const AGENT: &str = "/Users/koki/Library/LaunchAgents/com.tool.plist";

    fn app(runs: bool) -> App {
        App {
            known: Known {
                path: APP.into(),
                ..Known::default()
            },
            name: "Tool".to_owned(),
            icon: "icon://tool".to_owned(),
            runs,
            ..App::default()
        }
    }

    fn files(sizes: &[(&str, Option<u64>)], measured: bool) -> Files {
        Files {
            all: sizes
                .iter()
                .map(|(place, size)| Leftover {
                    place: place.into(),
                    size: *size,
                })
                .collect(),
            agents: vec![AGENT.into()],
            measured,
        }
    }

    fn all() -> Files {
        files(&[(APP, Some(1)), (CACHES, Some(9)), (AGENT, Some(4))], true)
    }

    /// A desk with an app that runs, or not.
    fn desk(runs: bool) -> (Desk, u64) {
        let mut desk = Desk::default();
        let number = opened(&mut desk, app(runs), all());
        (desk, number)
    }

    fn opened(desk: &mut Desk, app: App, files: Files) -> u64 {
        let number = desk.ask();
        assert!(desk.open(number, app, files));
        number
    }

    fn stage(desk: &Desk) -> Option<Stage> {
        desk.now().map(|going| going.stage)
    }

    fn places(desk: &Desk) -> Vec<&str> {
        let going = desk.now().unwrap();
        let all = going.files.all.iter();
        all.map(|file| file.place.to_str().unwrap()).collect()
    }

    fn left(places: &[&str]) -> Ended {
        Ended::Moved {
            left: places.iter().map(PathBuf::from).collect(),
        }
    }

    #[test]
    fn hides_the_launcher_once_everything_is_in_the_trash() {
        for (runs, goes_on) in [(true, Stage::Quitting), (false, Stage::Moving)] {
            let (mut desk, _) = desk(runs);
            let going = desk.go_on(false).unwrap();
            assert_eq!(stage(&desk), Some(goes_on));
            assert_eq!(
                desk.end(going, left(&[]), Launcher::AtIt),
                Next::HideLauncher
            );
        }
    }

    #[test]
    fn asks_for_what_was_shown_and_nothing_twice() {
        let (mut desk, _) = desk(true);
        let shown = desk.go_on(false).unwrap().shown();
        assert_eq!(shown.app, Path::new(APP));
        assert_eq!(shown.agents, [Path::new(AGENT)]);
        assert_eq!(shown.others, [Path::new(CACHES)]);
        // A key pressed again.
        assert!(desk.go_on(false).is_none());
        assert!(desk.go_on(true).is_none());
    }

    #[test]
    fn forces_an_app_to_quit_only_after_it_did_not() {
        let (mut desk, _) = desk(true);
        assert!(desk.go_on(true).is_none());
        let going = desk.go_on(false).unwrap();
        assert_eq!(
            desk.end(going, Ended::StillRuns, Launcher::AtIt),
            Next::Tell
        );
        assert_eq!(stage(&desk), Some(Stage::Stuck));
        assert!(desk.go_on(false).is_none());
        assert!(desk.go_on(true).is_some());
        assert_eq!(stage(&desk), Some(Stage::Quitting));
    }

    #[test]
    fn says_nothing_of_an_app_that_stays_once_the_user_is_elsewhere() {
        for launcher in [Launcher::Hidden, Launcher::Elsewhere] {
            for ended in [Ended::StillRuns, Ended::Cancelled] {
                let (mut desk, _) = desk(true);
                let going = desk.go_on(false).unwrap();
                desk.turn_away();
                assert_eq!(desk.end(going, ended, launcher), Next::Nothing);
                assert!(!desk.take_later());
                assert!(desk.now().is_none());
            }
        }
    }

    #[test]
    fn quits_an_app_that_was_opened_since_and_not_one_that_ended() {
        for runs in [true, false] {
            let (mut desk, _) = desk(!runs);
            desk.runs(|app| {
                assert_eq!(app, Path::new(APP));
                runs
            });
            desk.go_on(false).unwrap();
            let expected = if runs { Stage::Quitting } else { Stage::Moving };
            assert_eq!(stage(&desk), Some(expected));
        }
    }

    #[test]
    fn does_nothing_more_without_the_permission() {
        let (mut desk, _) = desk(false);
        let going = desk.go_on(false).unwrap();
        desk.turn_away();
        let next = desk.end(going, Ended::Forbidden, Launcher::Hidden);
        assert_eq!(next, Next::Nothing);
        assert_eq!(stage(&desk), None);
    }

    #[test]
    fn asks_again_after_the_password_was_not_typed() {
        // It has quit by then.
        let (mut desk, _) = desk(true);
        let going = desk.go_on(false).unwrap();
        assert_eq!(
            desk.end(going, Ended::Cancelled, Launcher::AtIt),
            Next::Tell
        );
        assert_eq!(stage(&desk), Some(Stage::Asking));
        assert!(!desk.now().unwrap().app.runs);
        assert!(desk.go_on(false).is_some());
    }

    #[test]
    fn shows_what_stayed_wherever_the_launcher_is() {
        let ended = || left(&[CACHES]);

        let (mut at_it, _) = desk(true);
        let going = at_it.go_on(false).unwrap();
        assert_eq!(at_it.end(going, ended(), Launcher::AtIt), Next::Tell);
        assert_eq!(places(&at_it), [CACHES]);

        // The password of the Mac was asked for, which hides the launcher.
        let (mut hidden, _) = desk(true);
        let going = hidden.go_on(false).unwrap();
        hidden.turn_away();
        assert_eq!(
            hidden.end(going, ended(), Launcher::Hidden),
            Next::ShowLauncher
        );
        assert_eq!(stage(&hidden), Some(Stage::Left));
        assert_eq!(places(&hidden), [CACHES]);

        // It is not taken from under the user's hands.
        let (mut elsewhere, _) = desk(true);
        let going = elsewhere.go_on(false).unwrap();
        elsewhere.turn_away();
        assert_eq!(
            elsewhere.end(going, ended(), Launcher::Elsewhere),
            Next::Nothing
        );
        assert!(elsewhere.now().is_none());
        assert!(elsewhere.take_later());
        assert_eq!(places(&elsewhere), [CACHES]);
        elsewhere.turn_away();
        assert!(!elsewhere.take_later());
    }

    #[test]
    fn shows_everything_when_the_app_could_not_be_moved() {
        let (mut desk, _) = desk(false);
        let going = desk.go_on(false).unwrap();
        desk.end(going, Ended::AppStays("no".to_owned()), Launcher::AtIt);
        assert_eq!(stage(&desk), Some(Stage::Left));
        assert_eq!(places(&desk), [APP, CACHES, AGENT]);
    }

    #[test]
    fn keeps_what_ends_apart_from_an_app_opened_since() {
        let (mut desk, first) = desk(true);
        let going = desk.go_on(false).unwrap();
        desk.turn_away();
        let second = opened(&mut desk, app(false), all());
        assert_ne!(first, second);
        assert_eq!(
            desk.end(going.clone(), left(&[]), Launcher::AtIt),
            Next::Nothing
        );
        assert_eq!(
            desk.end(going, left(&[CACHES]), Launcher::AtIt),
            Next::Nothing
        );
        assert!(desk.is_at(second));
        assert_eq!(stage(&desk), Some(Stage::Asking));
        desk.turn_away();
        assert!(desk.take_later());
        assert!(desk.is_at(first));
    }

    #[test]
    fn calls_it_off_only_when_the_user_goes_back() {
        let (mut desk, _) = desk(true);
        let going = desk.go_on(false).unwrap();
        desk.turn_away();
        assert!(!going.is_called_off());

        opened(&mut desk, app(true), all());
        let going = desk.go_on(false).unwrap();
        desk.call_off();
        assert!(going.is_called_off());
        assert_eq!(
            desk.end(going, Ended::CalledOff, Launcher::Elsewhere),
            Next::Nothing
        );
    }

    #[test]
    fn lists_the_largest_first_once_they_are_measured_after_the_app_and_the_unknown() {
        let (mut desk, number) = desk(true);
        let unknown = "/Users/koki/Library/Containers/com.tool";
        let measured = [
            (APP, Some(1)),
            (AGENT, Some(4)),
            (CACHES, Some(9)),
            (unknown, None),
        ];
        assert!(!desk.measured(number + 1, files(&measured, true)));
        assert!(desk.measured(number, files(&measured, true)));
        assert_eq!(places(&desk), [APP, unknown, CACHES, AGENT]);
    }

    #[test]
    fn goes_on_only_once_the_sizes_are_there_to_see() {
        let mut desk = Desk::default();
        let unmeasured = files(&[(APP, None), (CACHES, None)], false);
        let number = opened(&mut desk, app(true), unmeasured);
        assert!(desk.go_on(false).is_none());
        assert!(desk.measured(number, all()));
        assert!(desk.go_on(false).is_some());
    }

    #[test]
    fn takes_up_the_app_asked_for_last_and_none_the_user_does_not_want_any_more() {
        let mut desk = Desk::default();
        let slow = desk.ask();
        let number = opened(&mut desk, app(true), all());
        assert!(!desk.open(slow, app(false), all()));
        assert!(!desk.measured(slow, all()));
        assert!(desk.is_at(number));

        let mut desk = Desk::default();
        let back = desk.ask();
        desk.call_off();
        assert!(!desk.open(back, app(true), all()));
        let hidden = desk.ask();
        assert!(!desk.take_later());
        assert!(!desk.open(hidden, app(true), all()));
        assert!(desk.now().is_none());
    }

    #[test]
    fn cannot_be_called_off_once_the_files_go() {
        let (mut called_off, _) = desk(true);
        let going = called_off.go_on(false).unwrap();
        called_off.call_off();
        assert!(!called_off.moves(&going));

        let (mut gone_on, _) = desk(true);
        let going = gone_on.go_on(false).unwrap();
        assert!(gone_on.moves(&going));
        assert_eq!(stage(&gone_on), Some(Stage::Moving));
        // The page shows another app meanwhile.
        opened(&mut gone_on, app(true), all());
        assert!(gone_on.moves(&going));
        assert_eq!(stage(&gone_on), Some(Stage::Asking));
    }

    #[test]
    fn writes_folders_as_someone_at_home_does() {
        let (mut desk, _) = desk(true);
        desk.now.as_mut().unwrap().files = files(
            &[(APP, Some(1)), (CACHES, None), ("/Users/koki/x", None)],
            true,
        );
        let view = View::of(desk.now().unwrap(), Path::new("/Users/koki"));
        assert_eq!(
            serde_json::to_value(view).unwrap(),
            serde_json::json!({
                "name": "Tool",
                "icon": "icon://tool",
                "stage": "asking",
                "runs": true,
                "measured": true,
                "files": [
                    { "name": "Tool.app", "folder": "/Applications", "size": 1 },
                    { "name": "com.tool", "folder": "~/Library/Caches", "size": null },
                    { "name": "x", "folder": "~", "size": null },
                ],
            })
        );
    }
}
