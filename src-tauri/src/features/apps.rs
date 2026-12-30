//! The apps the launcher can open, as one source of its items: having the list
//! of them rebuilt in the look macOS draws their icons in, opening one and
//! quitting or uninstalling one. The list is in `catalog`, looking for the apps
//! on disk is in `scan`, which of the running apps is one of the list is in
//! `running`, the hotkeys of apps are in `hotkeys`, uninstalling one is in `uninstall`, and
//! what only macOS can do is in `platform`.

mod catalog;
mod copies;
pub mod hotkeys;
mod platform;
mod running;
mod scan;
#[cfg(test)]
mod testing;
pub mod uninstall;

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use catalog::Catalog;
use running::{Process, ids};

use crate::base::icons::{Icons, Subject, Wanted};
use crate::base::items::{self, Action, Listed, Outcome, Source};
use crate::base::launcher;
use crate::base::opening::{self, Target};
use crate::support::icon::with_pool;

/// The kind of the items the apps are listed as. An app's key is its path.
pub const KIND: &str = "app";

/// How long an app has to quit before it comes to the front. Most are gone by
/// then, and the user sees nothing. One that is not may ask about what is not
/// saved, and macOS leaves that behind the windows of the app in front.
const TO_QUIT: Duration = Duration::from_secs(1);

/// The apps, as a source of the launcher's items. Clones share one list.
#[derive(Clone)]
pub struct Apps(Arc<Catalog>);

impl Apps {
    pub fn new(icons: Arc<Icons>) -> Apps {
        Apps(Arc::new(Catalog::new(icons)))
    }

    /// The icon of an app in the list, if `subject` is one.
    pub fn icon(&self, subject: &Subject) -> Option<Wanted> {
        self.0.icon(subject)
    }
}

impl Source for Apps {
    fn kind(&self) -> &'static str {
        KIND
    }

    /// The apps of the last rebuild: none before the first has finished.
    fn listed(&self) -> Listed {
        let listing = self.0.listing();
        if listing.rebuilt {
            Listed::complete(Arc::clone(&listing.items))
        } else {
            Listed::not_yet()
        }
    }

    /// Every app is listed when nothing is typed, so the launcher also shows
    /// what is installed.
    fn listed_when_empty(&self) -> bool {
        true
    }

    /// Rebuilds the list of apps in the background, in the look macOS draws
    /// the icons in now, so an app installed since the last time is found
    /// and the icons have the look they have in the Finder. While a rebuild
    /// runs, it starts none: that one is followed by one in the look last
    /// asked for, unless it ends in that look. Called on the main thread,
    /// where the appearance is read.
    fn refresh(&self, app: &AppHandle) {
        let mut look = self.0.icons.look(app);
        let Some(mut number) = self.0.start(look) else {
            return;
        };
        let home = app.path().home_dir().ok();
        let catalog = Arc::clone(&self.0);
        let app = app.clone();
        std::thread::spawn(move || {
            loop {
                let started = Instant::now();
                let found = with_pool(|| {
                    scan::collect(
                        &scan::locations(home.as_deref()),
                        &app.config().identifier,
                        platform::display_name,
                        number,
                    )
                });
                log::info!(
                    "rebuilt the list of apps: {} apps in {} ms, look {number}",
                    found.len(),
                    started.elapsed().as_millis()
                );
                let next = catalog.finish(found, look);
                items::changed(&app);
                match next {
                    Some(asked) => (look, number) = asked,
                    None => break,
                }
            }
        });
    }

    /// Opens the app at `path`, which has to be one the launcher listed.
    fn run(&self, app: &AppHandle, path: &str) -> Outcome {
        opening::open(app, listed(&self.0, path).map(Target::App))
    }

    /// Every app can have a hotkey.
    fn has_actions(&self) -> bool {
        true
    }

    /// An app that runs can be made to quit, and one the user installed can go.
    fn actions(&self, path: &str) -> Vec<Action> {
        match listed(&self.0, path) {
            Ok(path) => {
                let mut actions =
                    running::actions(&path, !running_as(&path, &platform::running()).is_empty());
                if uninstall::is_possible(&path) {
                    actions.push(Action::Uninstall);
                }
                actions
            }
            Err(error) => {
                log::error!("failed to list what can be done with an app: {error}");
                Vec::new()
            }
        }
    }

    /// Shows what goes with the app at `path` when it is uninstalled, or hides the
    /// launcher and asks macOS to quit the app. An app asked to quit can ask the
    /// user about what is not saved and stay, so the outcome does not wait for it
    /// to be gone: it comes to the front later.
    fn act(&self, app: &AppHandle, path: &str, action: Action) -> Outcome {
        let item = self.0.item(path);
        let path = match listed(&self.0, path) {
            Ok(path) => path,
            Err(error) => {
                log::error!("failed to act on an app: {error}");
                return Outcome::now(Err(error));
            }
        };
        let (outcome, report) = Outcome::later();
        let handle = app.clone();
        let asked = app.run_on_main_thread(move || {
            if action == Action::Uninstall {
                let asked = item
                    .map(|item| uninstall::open(&handle, &path, &item))
                    .ok_or_else(|| format!("{} is not listed any more", path.display()));
                return report.send(asked);
            }
            // The app that had the keyboard has it again first, so that what it
            // asks of the user can be answered.
            launcher::hide(&handle);
            let asked = quit(&path, action);
            if let (Ok(processes), Action::Quit) = (&asked, action) {
                bring_forward_what_stays(&handle, processes.clone());
            }
            report.send(asked.map(drop));
        });
        if let Err(error) = asked {
            let error = format!("Hako could not ask to quit an app: {error}");
            log::error!("failed to quit an app: {error}");
            return Outcome::now(Err(error));
        }
        outcome
    }
}

/// Those of the processes that are `running` that are of the app at `path`. Called on the
/// main thread.
fn running_as(path: &Path, running: &[Process]) -> Vec<Process> {
    running::processes(
        path,
        scan::identifier(path).as_deref(),
        &scan::names(path),
        running,
        platform::places,
    )
}

/// Has every process of the app at `path` quit, and says which they were. One that
/// quit by itself since it was listed is what the user wanted.
fn quit(path: &Path, action: Action) -> Result<Vec<i32>, String> {
    let processes = ids(&running_as(path, &platform::running()));
    let refused = processes
        .iter()
        .filter(|&&process| !platform::quit(process, action == Action::ForceQuit))
        .count();
    let shown = path.display();
    if refused > 0 {
        let error = format!("macOS did not take {action:?} for {refused} processes of {shown}");
        log::error!("failed to quit an app: {error}");
        return Err(error);
    }
    log::info!("{action:?} for {} processes of {shown}", processes.len());
    Ok(processes)
}

/// Brings what still runs of `processes` to the front after `TO_QUIT`. Not while
/// the launcher shows again, which would lose the keyboard, but once it is hidden.
/// Not at all when the user went to another app than the one in front now.
fn bring_forward_what_stays(app: &AppHandle, processes: Vec<i32>) {
    let app = app.clone();
    let front = platform::in_front();
    thread::spawn(move || {
        let mut launcher_shows = true;
        while launcher_shows {
            thread::sleep(TO_QUIT);
            let processes = processes.clone();
            let (tell, told) = mpsc::channel();
            // Looked and done in one turn of the main thread, which also shows the
            // launcher and tells of the app in front.
            let asked = app.run_on_main_thread(move || {
                let shows = launcher::is_visible() == Some(true);
                if !shows && platform::in_front() == front {
                    processes.into_iter().for_each(platform::bring_forward);
                }
                // The one who asked waits for it.
                let _ = tell.send(shows);
            });
            if let Err(error) = asked {
                log::error!("failed to look whether an app quit: {error}");
                return;
            }
            launcher_shows = told.recv().unwrap_or(false);
        }
    });
}

/// The path of the app at `path`, if it is in the list. Nothing else is
/// opened.
fn listed(catalog: &Catalog, path: &str) -> Result<PathBuf, String> {
    catalog
        .find(path)
        .map(|app| app.path)
        .ok_or_else(|| format!("{path} is not an app the launcher listed"))
}

#[cfg(test)]
mod tests {
    use super::testing::{app, no_icons};
    use super::*;

    #[test]
    fn has_listed_the_apps_once_the_first_rebuild_has_finished() {
        let apps = Apps(Arc::new(Catalog::new(no_icons())));
        let before = apps.listed();
        assert!(!before.complete);
        assert!(before.items.is_empty());

        apps.0.list(vec![app("/Applications/Slack.app", 0)]);
        let after = apps.listed();
        assert!(after.complete);
        assert_eq!(after.items.len(), 1);
    }

    #[test]
    fn has_listed_the_apps_when_a_rebuild_finds_none() {
        let apps = Apps(Arc::new(Catalog::new(no_icons())));
        apps.0.list(vec![]);
        assert!(apps.listed().complete);
    }

    #[test]
    fn opens_only_apps_in_the_list() {
        let catalog = Catalog::new(no_icons());
        catalog.list(vec![app("/Applications/Slack.app", 0)]);

        assert_eq!(
            listed(&catalog, "/Applications/Slack.app"),
            Ok(PathBuf::from("/Applications/Slack.app"))
        );
        assert!(listed(&catalog, "/tmp/Other.app").is_err());
    }

    #[test]
    fn opens_an_app_by_the_key_in_the_id_a_search_returned() {
        // A name whose voiced mark is kept apart, as macOS writes file names.
        let path = "/Applications/ク\u{3099}ラフ.app";
        let apps = Apps(Arc::new(Catalog::new(no_icons())));
        apps.0.list(vec![app(path, 0)]);
        let found = apps.0.search("グラフ");
        let (kind, key) = items::parse(found[0].id()).unwrap();
        assert_eq!(kind, apps.kind());

        assert_eq!(listed(&apps.0, key), Ok(PathBuf::from(path)));
    }
}
