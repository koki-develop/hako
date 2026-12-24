//! Extensions: what someone adds to Hako as a folder in `~/.hako/extensions`, called like
//! the extension. It has a script that is started with what was typed and answers with the
//! screen to show. What the folder says is read in `manifest`, the script is run in
//! `running`, and what it answers is read in `answer`.
//!
//! A search is stopped once nobody waits for it: when something else is typed, when its
//! screen is left and when Hako quits. What an action runs is not, as it could be left half
//! done: it goes on after the launcher, and after Hako.
//!
//! What was typed, what a script answers and what it says when it fails are never recorded.

mod answer;
mod manifest;
mod platform;
mod running;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use answer::Screen;
use platform::Stays;
use running::{Failure, Stop};

/// Where the extensions are, in the home folder.
const FOLDER: &str = ".hako/extensions";

/// How long a search may take.
const LIMIT: Duration = Duration::from_secs(10);

/// The search that is on its way.
#[derive(Default)]
pub struct State(Mutex<Searching>);

/// The page counts what it asks for, as a search can come here after what the page asked for
/// next: the newest counts.
#[derive(Default)]
struct Searching {
    newest: u64,
    stop: Stop,
}

impl Searching {
    /// Stops the search there is for what the page asked for in this round, and gives what
    /// stops the next one. When something newer was asked for, it does neither.
    fn next(&mut self, round: u64) -> Option<Stop> {
        if round <= self.newest {
            return None;
        }
        self.newest = round;
        self.stop.stop();
        self.stop = Stop::default();
        Some(self.stop.clone())
    }
}

/// What came of a script, as the page gets it.
#[derive(Debug, PartialEq, Eq, Serialize)]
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

/// Runs the script of the extension with what was typed, in the place of the search before.
/// On a screen that an action opened it is what the action ran, with what was typed last.
/// `round` is higher with each search, and each time the screen is left.
#[tauri::command]
pub async fn search_extension(
    app: AppHandle,
    name: String,
    run: Option<Vec<String>>,
    text: String,
    round: u64,
) -> Result<Came, String> {
    let Some(stop) = next_search(&app, round) else {
        return Ok(Came::Stopped);
    };
    let mut arguments = run.unwrap_or_default();
    let script = (!arguments.is_empty()).then(|| arguments.remove(0));
    arguments.push(text);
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

/// Runs what an action of the extension says, to its end.
#[tauri::command]
pub async fn run_extension_action(
    app: AppHandle,
    name: String,
    run: Vec<String>,
) -> Result<Came, String> {
    in_the_background(app, move |folder| {
        let (script, arguments) = run.split_first().ok_or("an action without a script")?;
        Ok(run_as_hako(
            &folder,
            &name,
            Some(script),
            arguments,
            None,
            &Stop::default(),
        ))
    })
    .await?
}

/// The screen of an extension was left.
#[tauri::command]
pub fn leave_extension(app: AppHandle, round: u64) {
    next_search(&app, round);
}

/// Hako quits: no search goes on or starts any more.
pub fn stop_searching(app: &AppHandle) {
    next_search(app, u64::MAX);
}

fn next_search(app: &AppHandle, round: u64) -> Option<Stop> {
    let state = app.state::<State>();
    let mut searching = state.0.lock().unwrap_or_else(PoisonError::into_inner);
    searching.next(round)
}

async fn in_the_background<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(PathBuf) -> T + Send + 'static,
) -> Result<T, String> {
    let home = app.path().home_dir().map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || work(home.join(FOLDER)))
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
        let first = searching.next(1).unwrap();
        assert!(!first.is_stopped());
        let second = searching.next(2).unwrap();
        assert!(first.is_stopped());
        assert!(!second.is_stopped());
    }

    #[test]
    fn a_search_that_comes_late_does_not_start() {
        let mut searching = Searching::default();
        let second = searching.next(2).unwrap();
        assert!(searching.next(1).is_none());
        assert!(!second.is_stopped());
        // Hako quits.
        searching.next(u64::MAX);
        assert!(second.is_stopped());
        assert!(searching.next(3).is_none());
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
