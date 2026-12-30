//! Extensions: what someone adds to Hako as a folder in `~/.hako/extensions`, called like
//! the extension. It is one of the launcher's items, and has a screen of its own there. It
//! has a script that is started with what was typed on that screen and answers with what to
//! show. Which extensions there are is in `listing`, what the folder of one says is read in
//! `manifest`, the script is run in `running`, what it answers is read in `answer`, and one
//! comes in `install`, out of a `package`, and goes to the Trash in `uninstall`.
//!
//! A search is stopped once nobody waits for it: when something else is typed, when its
//! screen is left and when Hako quits. What an action runs is not, as it could be left half
//! done: it goes on after the launcher, and after Hako.
//!
//! What was typed, what a script answers and what it says when it fails are never recorded.

mod answer;
pub mod install;
mod listing;
mod manifest;
mod package;
mod platform;
mod running;
pub mod uninstall;

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::base::items::Outcome;
use crate::base::launcher;
use crate::base::opening::{self, Target};
use crate::support::keyboard;
use crate::support::system::on_main_thread;
use answer::Screen;
use install::Installing;
pub use listing::{Extensions, serve_icon};
use manifest::Extension;
use platform::Stays;
use running::{Failure, Stop};
use uninstall::Uninstalling;

/// Where the extensions are, in the home folder.
const FOLDER: &str = ".hako/extensions";

/// How long a search may take.
const LIMIT: Duration = Duration::from_secs(10);

/// The extension whose screen the page shows, and the search that is on its way.
#[derive(Default)]
pub struct State {
    opened: Mutex<Option<Extension>>,
    searching: Mutex<Searching>,
    acting: Acting,
    /// The one the user is asked whether to uninstall.
    uninstalling: Mutex<Option<Uninstalling>>,
    installing: Installing,
}

/// Which search it is: the number of the turn to its screen, and the number the page gives
/// it there, higher with each. A search can come here after what the page asked for next, or
/// after the page turned: the newest counts.
type Round = (u64, u64);

#[derive(Default)]
struct Searching {
    newest: Round,
    stop: Stop,
}

impl Searching {
    /// Stops the search there is for what the page asked for in this round, and gives what
    /// stops the next one. When something newer was asked for, it does neither.
    fn next(&mut self, round: Round) -> Option<Stop> {
        if round <= self.newest {
            return None;
        }
        self.newest = round;
        self.stop.stop();
        self.stop = Stop::default();
        Some(self.stop.clone())
    }
}

/// What an action runs: the extension, and its script with what that is started with.
type Action = (String, Vec<String>);

/// The scripts of actions that run. The user can leave the screen and choose the same again
/// while it does, and it can be what must not be done twice.
#[derive(Default)]
struct Acting(Mutex<HashMap<Action, Arc<Mutex<Option<Came>>>>>);

impl Acting {
    /// Runs the action, or while it runs already waits for what comes of that.
    fn run(&self, action: Action, run: impl FnOnce() -> Came) -> Came {
        let shared = Arc::clone(lock(&self.0).entry(action.clone()).or_default());
        let mut came = lock(&shared);
        if let Some(came) = came.as_ref() {
            return came.clone();
        }
        let ended = came.insert(run()).clone();
        lock(&self.0).remove(&action);
        ended
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What came of a script, as the page gets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "came", rename_all = "camelCase")]
pub enum Came {
    Screen {
        screen: Screen,
    },
    /// The script had nothing to show.
    Nothing,
    /// With what the script says about it, if it does.
    Failed {
        said: Option<String>,
    },
    TimedOut,
    /// Something else was asked for, or the screen was left.
    Stopped,
}

/// Becomes the script this process was started to become, if it was: see `running`.
pub fn become_script_if_asked(arguments: impl Iterator<Item = OsString>) {
    if let Some(code) = running::become_if_asked(arguments) {
        std::process::exit(code);
    }
}

/// The user chose the extension in the launcher, which turns to its screen.
fn open(app: &AppHandle, extension: Extension) -> Outcome {
    turn_to(app, launcher::Screen::Extension, move |app| {
        *opened(app) = Some(extension);
    })
}

/// Turns the launcher to a screen for one of the items, which `have` puts in place. The user
/// goes back from it to what they typed. Nothing shows when they have left the items since.
fn turn_to(
    app: &AppHandle,
    screen: launcher::Screen,
    have: impl FnOnce(&AppHandle) + Send + 'static,
) -> Outcome {
    let (outcome, report) = Outcome::later();
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        if !launcher::shows(&handle, launcher::Screen::Items) {
            return report.send_nothing();
        }
        have(&handle);
        launcher::show_from_items(&handle, screen);
        report.send(Ok(()));
    });
    if let Err(error) = asked {
        let error = format!("failed to turn to an extension: {error}");
        log::error!("{error}");
        return Outcome::now(Err(error));
    }
    outcome
}

fn opened(app: &AppHandle) -> MutexGuard<'_, Option<Extension>> {
    lock(&app.state::<State>().inner().opened)
}

/// The screens of the launcher for an extension that was chosen.
pub struct InTheLauncher;

impl launcher::Part for InTheLauncher {
    fn turns(&self, app: &AppHandle, to: launcher::Screen, round: u64) {
        if to != launcher::Screen::Extension {
            *opened(app) = None;
        }
        if to != launcher::Screen::UninstallExtension {
            uninstall::turn_away(app);
        }
        next_search(app, (round, 0));
    }
}

/// An extension as its screen has it.
#[derive(Debug, Serialize)]
pub struct Opened {
    name: String,
    title: String,
}

/// The extension whose screen the page is to show, or nothing when it is not to any more.
#[tauri::command]
pub fn read_extension(app: AppHandle) -> Option<Opened> {
    opened(&app).as_ref().map(|extension| Opened {
        name: extension.name.clone(),
        title: extension.title.clone(),
    })
}

/// The user goes back from the extension to the items they chose it in.
#[tauri::command]
pub fn leave_extension(app: AppHandle) {
    if launcher::is_at(&app, launcher::Screen::Extension) == Some(true) {
        launcher::show(&app, launcher::Screen::Items);
    }
}

/// Runs the script of the extension with what was typed, in the place of the search before.
/// On a screen that an action opened it is what the action ran, with what was typed last, and
/// as the action ran it while nothing is.
#[tauri::command]
pub async fn search_extension(
    app: AppHandle,
    name: String,
    run: Option<Vec<String>>,
    text: String,
    round: Round,
) -> Result<Came, String> {
    let Some(stop) = next_search(&app, round) else {
        return Ok(Came::Stopped);
    };
    let (script, arguments) = searched(run, text);
    in_the_background(app, move |folder| {
        run_as_hako(
            &folder,
            &name,
            script.as_deref(),
            &arguments,
            Some(LIMIT),
            &stop,
        )
    })
    .await
}

/// The script that a search runs, unless it is the one the extension starts with, and what it
/// is started with.
fn searched(run: Option<Vec<String>>, text: String) -> (Option<String>, Vec<String>) {
    let Some(mut arguments) = run.filter(|run| !run.is_empty()) else {
        return (None, vec![text]);
    };
    let script = arguments.remove(0);
    if !text.is_empty() {
        arguments.push(text);
    }
    (Some(script), arguments)
}

/// Runs what an action of the extension says, to its end, also once the launcher hides.
#[tauri::command]
pub async fn run_extension_action(
    app: AppHandle,
    name: String,
    run: Vec<String>,
) -> Result<Came, String> {
    let handle = app.clone();
    in_the_background(app, move |folder| {
        let (script, arguments) = run.split_first().ok_or("an action without a script")?;
        let acting = &handle.state::<State>().inner().acting;
        Ok(acting.run((name.clone(), run.clone()), || {
            let stop = Stop::default();
            run_as_hako(&folder, &name, Some(script), arguments, None, &stop)
        }))
    })
    .await?
}

/// An action was done with nothing to show: hides the launcher once Enter is up, unless it
/// left the screen of the turn `turn` first.
#[tauri::command]
pub fn hide_after_extension(app: AppHandle, turn: u64) {
    tauri::async_runtime::spawn_blocking(move || hide_after(&app, turn));
}

fn hide_after(app: &AppHandle, turn: u64) {
    let is_there = move |app: &AppHandle| searching(app).newest.0 == turn;
    if !keyboard::wait_for_enter_to_be_up(|| is_there(app)) {
        return;
    }
    let handle = app.clone();
    // Nothing hides any more when Hako is quitting.
    on_main_thread(app, move || {
        if is_there(&handle) {
            launcher::hide(&handle);
        }
    });
}

/// Nobody waits for the search before this round any more.
#[tauri::command]
pub fn stop_extension_search(app: AppHandle, round: Round) {
    next_search(&app, round);
}

/// Opens a page of the web that an extension found, which hides the launcher.
#[tauri::command]
pub fn open_from_extension(app: AppHandle, name: String, address: String) {
    let page = answer::address(&address).map(|address| Target::Page { address, of: name });
    // It records how it ended.
    drop(opening::open(
        &app,
        page.ok_or_else(|| "no address of the web".to_owned()),
    ));
}

/// Hako quits: no search goes on or starts any more.
pub fn stop_searching(app: &AppHandle) {
    next_search(app, (u64::MAX, u64::MAX));
}

fn next_search(app: &AppHandle, round: Round) -> Option<Stop> {
    searching(app).next(round)
}

fn searching(app: &AppHandle) -> MutexGuard<'_, Searching> {
    lock(&app.state::<State>().inner().searching)
}

/// Where the extensions are.
fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    let home = app.path().home_dir().map_err(|error| error.to_string())?;
    Ok(home.join(FOLDER))
}

async fn in_the_background<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(PathBuf) -> T + Send + 'static,
) -> Result<T, String> {
    let folder = folder(&app)?;
    tauri::async_runtime::spawn_blocking(move || work(folder))
        .await
        .map_err(|error| format!("no script could be run: {error}"))
}

fn run_as_hako(
    folder: &Path,
    name: &str,
    script: Option<&str>,
    arguments: &[String],
    limit: Option<Duration>,
    stop: &Stop,
) -> Came {
    match std::env::current_exe() {
        Ok(hako) => came_of(&hako, folder, name, script, arguments, limit, stop),
        Err(error) => told(name, Err(Failure::NotRun(error))),
    }
}

/// Has `hako` run a script of the extension called `name` in `folder`: the one at `script`,
/// or the one the extension starts with.
fn came_of(
    hako: &Path,
    folder: &Path,
    name: &str,
    script: Option<&str>,
    arguments: &[String],
    limit: Option<Duration>,
    stop: &Stop,
) -> Came {
    match found(folder, name, script) {
        Ok((folder, script)) => {
            let command = running::command(hako, &folder, &script, arguments);
            told(name, running::run(command, limit, stop))
        }
        Err(error) => {
            log::error!("an extension cannot run: {error}");
            Came::Failed { said: None }
        }
    }
}

/// The folder of the extension, and the path of the script in it.
fn found(folder: &Path, name: &str, script: Option<&str>) -> Result<(PathBuf, PathBuf), String> {
    if !manifest::is_name(name) {
        return Err("none has a name like that".to_owned());
    }
    let extension =
        manifest::read(&folder.join(name)).map_err(|error| format!("{name}: {error}"))?;
    let script = match script {
        None => extension.script,
        Some(path) => manifest::file(&extension.folder, path)
            .ok_or_else(|| format!("{name}: an action runs a script that is not in its folder"))?,
    };
    let script = script
        .strip_prefix(&extension.folder)
        .map_err(|error| format!("{name}: {error}"))?
        .to_owned();
    Ok((extension.folder, script))
}

/// What the page is told of a script that ended, and what goes in the record.
fn told(name: &str, written: Result<Vec<u8>, Failure>) -> Came {
    let said = match written {
        Ok(written) => match answer::read(&written) {
            Ok(Some(screen)) => return Came::Screen { screen },
            Ok(None) => return Came::Nothing,
            Err(answer::Unreadable) => {
                log::error!("the extension {name} answered with nothing that Hako can show");
                None
            }
        },
        Err(Failure::Stopped) => return Came::Stopped,
        Err(Failure::TimedOut) => {
            log::error!("the extension {name} took too long");
            return Came::TimedOut;
        }
        Err(Failure::NotRun(error)) => {
            log::error!("the extension {name} could not be run: {error}");
            None
        }
        Err(Failure::NotStarted(Stays::NotStarted)) => {
            log::error!("the script of the extension {name} cannot be started");
            None
        }
        Err(Failure::NotStarted(Stays::CannotLetGo)) => {
            log::error!("macOS lets no script go without the permissions of Hako");
            None
        }
        Err(Failure::Failed(status, said)) => {
            log::error!("the extension {name} failed, with {status}");
            said
        }
    };
    Came::Failed { said }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc;
    use std::thread;

    use super::running::testing::{hako, write_script};
    use super::*;
    use crate::testing::Folder;

    /// An extension called `npm` with this script, and `more.sh`, which answers with what
    /// it is started with.
    fn npm(folder: &Folder, script: &str) {
        let npm = folder.join("npm");
        fs::create_dir(&npm).unwrap();
        fs::write(npm.join("icon.svg"), "").unwrap();
        fs::write(
            npm.join("extension.json"),
            r#"{ "name": "npm", "title": "npm", "icon": "icon.svg", "run": "search.sh" }"#,
        )
        .unwrap();
        write_script(&npm.join("search.sh"), script);
        write_script(&npm.join("more.sh"), &answers_with("$*"));
    }

    fn answers_with(title: &str) -> String {
        format!(r#"printf '{{"type":"list","rows":[{{"title":"%s"}}]}}' "{title}""#)
    }

    fn came(folder: &Folder, name: &str, script: Option<&str>, arguments: &[&str]) -> Came {
        let arguments: Vec<_> = arguments.iter().copied().map(str::to_owned).collect();
        let stop = Stop::default();
        came_of(
            &hako(folder),
            folder.path(),
            name,
            script,
            &arguments,
            Some(LIMIT),
            &stop,
        )
    }

    fn list_of(title: &str) -> Came {
        let written = format!(r#"{{ "type": "list", "rows": [{{ "title": "{title}" }}] }}"#);
        Came::Screen {
            screen: answer::read(written.as_bytes()).unwrap().unwrap(),
        }
    }

    #[test]
    fn a_new_search_stops_the_one_before() {
        let mut searching = Searching::default();
        let first = searching.next((1, 1)).unwrap();
        assert!(!first.is_stopped());
        let second = searching.next((1, 2)).unwrap();
        assert!(first.is_stopped());
        assert!(!second.is_stopped());
        // The page turned.
        let third = searching.next((2, 1)).unwrap();
        assert!(second.is_stopped());
        assert!(!third.is_stopped());
    }

    #[test]
    fn a_search_that_comes_late_does_not_start() {
        let mut searching = Searching::default();
        let second = searching.next((2, 2)).unwrap();
        assert!(searching.next((2, 1)).is_none());
        assert!(searching.next((1, 9)).is_none());
        assert!(!second.is_stopped());
        // Hako quits.
        searching.next((u64::MAX, u64::MAX));
        assert!(second.is_stopped());
        assert!(searching.next((3, 1)).is_none());
    }

    #[test]
    fn an_action_chosen_again_while_it_runs_is_run_once() {
        let acting = Acting::default();
        let action = |to: &str| ("npm".to_owned(), vec!["./add.sh".to_owned(), to.to_owned()]);
        thread::scope(|scope| {
            let (started, wait_for_start) = mpsc::channel();
            let (end, ended) = mpsc::channel();
            let first = scope.spawn(|| {
                acting.run(action("zod"), move || {
                    started.send(()).unwrap();
                    ended.recv().unwrap();
                    failed(Some("once"))
                })
            });
            wait_for_start.recv().unwrap();
            let again = scope.spawn(|| acting.run(action("zod"), || panic!("it runs again")));
            // Another goes on meanwhile.
            assert_eq!(acting.run(action("ky"), || Came::Nothing), Came::Nothing);
            // The one that waits is told apart by nothing before it waits.
            while Arc::strong_count(&lock(&acting.0)[&action("zod")]) < 3 {
                thread::yield_now();
            }
            end.send(()).unwrap();
            assert_eq!(first.join().unwrap(), failed(Some("once")));
            assert_eq!(again.join().unwrap(), failed(Some("once")));
        });
        // Once it is done, it can be done again.
        assert_eq!(acting.run(action("zod"), || Came::Nothing), Came::Nothing);
    }

    #[test]
    fn what_was_typed_is_the_last_thing_a_script_is_started_with() {
        let run = |run: &[&str]| Some(run.iter().copied().map(str::to_owned).collect());
        let strings = |all: &[&str]| all.iter().copied().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(searched(None, String::new()), (None, strings(&[""])));
        assert_eq!(searched(None, "zod".to_owned()), (None, strings(&["zod"])));
        let next = Some("./next.sh".to_owned());
        assert_eq!(
            searched(run(&["./next.sh", "zod"]), "4".to_owned()),
            (next.clone(), strings(&["zod", "4"]))
        );
        assert_eq!(
            searched(run(&["./next.sh", "zod"]), String::new()),
            (next, strings(&["zod"]))
        );
    }

    fn failed(said: Option<&str>) -> Came {
        Came::Failed {
            said: said.map(str::to_owned),
        }
    }

    #[test]
    fn a_search_gives_what_the_script_answers_to_what_was_typed() {
        let folder = Folder::new();
        npm(&folder, &answers_with("$1"));
        assert_eq!(
            came(&folder, "npm", None, &["react query"]),
            list_of("react query")
        );
    }

    #[test]
    fn an_action_runs_another_script_with_what_it_says() {
        let folder = Folder::new();
        npm(&folder, "");
        assert_eq!(
            came(&folder, "npm", Some("./more.sh"), &["zod", "4"]),
            list_of("zod 4")
        );
    }

    #[test]
    fn a_script_without_an_answer_has_nothing_to_show() {
        let folder = Folder::new();
        npm(&folder, "echo");
        assert_eq!(came(&folder, "npm", None, &[""]), Came::Nothing);
    }

    #[test]
    fn a_script_that_fails_says_why_itself() {
        let folder = Folder::new();
        npm(&folder, "echo 'npm につながりません' >&2; exit 1");
        assert_eq!(
            came(&folder, "npm", None, &["zod"]),
            failed(Some("npm につながりません"))
        );
    }

    #[test]
    fn an_answer_that_is_none_is_a_failure_without_words() {
        let folder = Folder::new();
        npm(&folder, "echo '{'; echo 'a warning' >&2");
        assert_eq!(came(&folder, "npm", None, &["zod"]), failed(None));
    }

    #[test]
    fn runs_nothing_from_outside_the_folder_of_the_extension() {
        let folder = Folder::new();
        npm(&folder, &answers_with("$1"));
        write_script(&folder.join("outside.sh"), &answers_with("outside"));
        for (name, script) in [
            ("../npm", None),
            ("", None),
            ("gone", None),
            ("npm", Some("../outside.sh")),
            ("npm", Some("/bin/echo")),
            ("npm", Some("gone.sh")),
            ("npm", Some("")),
        ] {
            assert_eq!(
                came(&folder, name, script, &["zod"]),
                failed(None),
                "{name} {script:?}"
            );
        }
    }

    #[test]
    fn a_script_that_nobody_may_start_is_a_failure() {
        let folder = Folder::new();
        npm(&folder, "");
        fs::write(folder.join("npm/plain.sh"), "#!/bin/sh\n").unwrap();
        assert!(matches!(
            came(&folder, "npm", Some("plain.sh"), &[]),
            Came::Failed { .. }
        ));
    }
}
