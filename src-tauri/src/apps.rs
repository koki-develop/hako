//! The apps the launcher can open, as one source of its items: having the list
//! of them rebuilt in the look macOS draws their icons in, opening one and
//! quitting one. The list is in `catalog`, looking for the apps on disk is in
//! `scan`, making and keeping their icons is in `icons`, which of the running
//! apps is one of the list is in `running`, and what only macOS can do is in
//! `platform`.

mod catalog;
mod icons;
mod platform;
mod running;
mod scan;
#[cfg(test)]
mod testing;

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use tauri::http::Request;
use tauri::{AppHandle, Manager, UriSchemeResponder};

use catalog::Catalog;
use icons::Look;
pub use icons::SCHEME as ICON_SCHEME;

use crate::icon::with_pool;
use crate::items::{self, Action, Listed, Outcome, Source};
use crate::launcher;

/// The kind of the items the apps are listed as. An app's key is its path.
const KIND: &str = "app";

/// How long an app has to quit before it comes to the front. Most are gone by
/// then, and the user sees nothing. One that is not may ask about what is not
/// saved, and macOS leaves that behind the windows of the app in front.
const TO_QUIT: Duration = Duration::from_secs(1);

/// The apps, as a source of the launcher's items. Clones share one list.
#[derive(Clone, Default)]
pub struct Apps(Arc<Catalog>);

impl Apps {
    /// Rebuilds the list in the new look each time macOS says the icon style
    /// changed. Called once, on the main thread.
    pub fn watch_icon_style(&self, app: &AppHandle) {
        let catalog = Arc::clone(&self.0);
        let app = app.clone();
        platform::on_icon_style_change(move || {
            log::info!("macOS says the icon style changed");
            catalog.style_changes.fetch_add(1, Ordering::Relaxed);
            items::refresh(&app);
        });
    }

    /// The look macOS draws the icons in now: the appearance of the launcher,
    /// and the icon style. When the appearance cannot be read, the one of
    /// the list stays.
    fn look(&self, app: &AppHandle) -> Look {
        let appearance = match launcher::theme(app) {
            Ok(theme) => theme.into(),
            Err(error) => {
                log::error!("failed to read the appearance: {error}");
                self.0.listing().look.appearance
            }
        };
        Look {
            appearance,
            style_changes: self.0.style_changes.load(Ordering::Relaxed),
        }
    }

    /// Answers the page asking for an icon at an address a search returned.
    pub fn serve_icon(&self, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
        self.0.answer_icon(request.uri().path(), move |response| {
            // The answer may go out from the thread that makes the icons.
            with_pool(|| responder.respond(response));
        });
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
        let mut look = self.look(app);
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

    /// Opens the app at `path`, which has to be one the launcher listed, and
    /// hides the launcher. macOS says later whether the app opened: that is
    /// the outcome, and what the record keeps.
    fn run(&self, app: &AppHandle, path: &str) -> Outcome {
        let path = match listed(&self.0, path) {
            Ok(path) => path,
            Err(error) => {
                log::error!("failed to open an app: {error}");
                return Outcome::now(Err(error));
            }
        };
        let (outcome, report) = Outcome::later();
        let handle = app.clone();
        // On the main thread, which shows and hides the launcher, and while
        // the launcher has the keyboard. macOS brings the app to the front
        // then, though Hako is not there itself.
        let asked = app.run_on_main_thread(move || {
            let app = handle.clone();
            let opened = path.clone();
            platform::open(&path, move |result| {
                record_opening(&app, &opened, &result);
                report.send(result);
            });
            // The opened app takes the keyboard, so this hides the window
            // alone.
            launcher::hide_window(&handle);
        });
        if let Err(error) = asked {
            let error = format!("Hako could not ask to open an app: {error}");
            log::error!("failed to open an app: {error}");
            return Outcome::now(Err(error));
        }
        outcome
    }

    /// An app that runs can be made to quit.
    fn actions(&self, path: &str) -> Vec<Action> {
        match listed(&self.0, path) {
            Ok(path) => running::actions(&path, !running_as(&path).is_empty()),
            Err(error) => {
                log::error!("failed to list what can be done with an app: {error}");
                Vec::new()
            }
        }
    }

    /// Hides the launcher and asks macOS to quit the app at `path`. An app asked
    /// to quit can ask the user about what is not saved and stay, so the outcome
    /// does not wait for it to be gone: it comes to the front later.
    fn act(&self, app: &AppHandle, path: &str, action: Action) -> Outcome {
        let path = match listed(&self.0, path) {
            Ok(path) => path,
            Err(error) => {
                log::error!("failed to quit an app: {error}");
                return Outcome::now(Err(error));
            }
        };
        let (outcome, report) = Outcome::later();
        let handle = app.clone();
        let asked = app.run_on_main_thread(move || {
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

/// The processes of the app at `path`. Called on the main thread.
fn running_as(path: &Path) -> Vec<i32> {
    running::processes(
        path,
        scan::identifier(path).as_deref(),
        &platform::running(),
        platform::places,
    )
}

/// Has every process of the app at `path` quit, and says which they were. One that
/// quit by itself since it was listed is what the user wanted.
fn quit(path: &Path, action: Action) -> Result<Vec<i32>, String> {
    let processes = running_as(path);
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

/// Records how opening the app at `path` ended. When it failed, no app took
/// the keyboard the launcher gave up, so it goes back to the app that had it.
fn record_opening(app: &AppHandle, path: &Path, result: &Result<(), String>) {
    match result {
        Ok(()) => log::info!("opened {}", path.display()),
        Err(error) => {
            log::error!("failed to open an app: {error}");
            launcher::return_keyboard(app);
        }
    }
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
    use super::testing::app;
    use super::*;

    #[test]
    fn has_listed_the_apps_once_the_first_rebuild_has_finished() {
        let apps = Apps(Arc::new(Catalog::new(|_, _| None)));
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
        let apps = Apps(Arc::new(Catalog::new(|_, _| None)));
        apps.0.list(vec![]);
        assert!(apps.listed().complete);
    }

    #[test]
    fn opens_only_apps_in_the_list() {
        let catalog = Catalog::new(|_, _| None);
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
        let apps = Apps(Arc::new(Catalog::new(|_, _| None)));
        apps.0.list(vec![app(path, 0)]);
        let found = apps.0.search("グラフ");
        let (kind, key) = items::parse(found[0].id()).unwrap();
        assert_eq!(kind, apps.kind());

        assert_eq!(listed(&apps.0, key), Ok(PathBuf::from(path)));
    }
}
