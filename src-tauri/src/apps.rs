//! The apps the launcher can open: the list of them, finding them by what was
//! typed, and opening one. Looking for them on disk is in `scan`, and what
//! only macOS can do is in `platform`.

mod platform;
mod scan;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::launcher;
use crate::search::{self, Searchable};

/// Tells the webview the list of apps has been rebuilt, so it searches again
/// with what is typed.
const CHANGED_EVENT: &str = "apps-changed";

/// An app the launcher can open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// The name shown for it: what the Finder shows, without ".app".
    name: String,
    path: PathBuf,
    /// The names it is found by, made with [`search::key`].
    keys: Vec<String>,
}

impl App {
    /// An app shown as `display_name` and also found by `other_names`.
    fn new(path: PathBuf, display_name: &str, other_names: &[String]) -> App {
        let name = display_name
            .strip_suffix(".app")
            .unwrap_or(display_name)
            .to_owned();
        let mut keys = Vec::new();
        for key in std::iter::once(&name)
            .chain(other_names)
            .map(|name| search::key(name))
        {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        App { name, path, keys }
    }
}

impl Searchable for App {
    fn name(&self) -> &str {
        &self.name
    }
    fn keys(&self) -> &[String] {
        &self.keys
    }
}

/// An app as the webview gets it.
#[derive(Debug, Serialize)]
pub struct Hit {
    name: String,
    path: String,
}

/// The list of apps, rebuilt in the background while the launcher is used.
#[derive(Default)]
pub struct Catalog {
    apps: Mutex<Arc<Vec<App>>>,
    rebuilding: AtomicBool,
}

impl Catalog {
    fn apps(&self) -> Arc<Vec<App>> {
        Arc::clone(
            &self
                .apps
                .lock()
                .expect("the list of apps is never poisoned"),
        )
    }

    /// Marks a rebuild as started. False when one is already running.
    fn start_rebuild(&self) -> bool {
        !self.rebuilding.swap(true, Ordering::AcqRel)
    }

    /// Puts the rebuilt list in place and marks the rebuild as done.
    fn finish_rebuild(&self, apps: Vec<App>) {
        *self
            .apps
            .lock()
            .expect("the list of apps is never poisoned") = Arc::new(apps);
        self.rebuilding.store(false, Ordering::Release);
    }

    fn search(&self, query: &str) -> Vec<Hit> {
        search::search(&self.apps(), query)
            .into_iter()
            .map(|app| Hit {
                name: app.name.clone(),
                path: app.path.to_string_lossy().into_owned(),
            })
            .collect()
    }

    /// The app at `path`, if it is in the list. Nothing else is opened.
    fn find(&self, path: &str) -> Option<PathBuf> {
        self.apps()
            .iter()
            .find(|app| app.path.as_os_str() == path)
            .map(|app| app.path.clone())
    }
}

/// Rebuilds the list of apps in the background, unless a rebuild is already
/// running, and tells the webview when it is done.
pub fn rebuild(app: &AppHandle) {
    if !app.state::<Catalog>().start_rebuild() {
        return;
    }
    let home = app.path().home_dir().ok();
    let app = app.clone();
    std::thread::spawn(move || {
        let apps = platform::with_pool(|| {
            scan::collect(&scan::locations(home.as_deref()), platform::display_name)
        });
        app.state::<Catalog>().finish_rebuild(apps);
        if let Err(error) = app.emit(CHANGED_EVENT, ()) {
            eprintln!("failed to tell the webview the apps changed: {error}");
        }
    });
}

/// The apps `query` finds, best first.
#[tauri::command]
pub fn search_apps(catalog: State<Catalog>, query: String) -> Vec<Hit> {
    catalog.search(&query)
}

/// Opens the app at `path`, which has to be one the launcher listed, then
/// hides the launcher. The opened app takes the keyboard, so this hides the
/// window alone.
#[tauri::command]
pub fn open_app(app: AppHandle, catalog: State<Catalog>, path: String) -> Result<(), String> {
    // Asked while Hako is in front: since macOS 14 an app opened at the
    // request of one that is not in front may stay behind.
    open_listed(&catalog, &path, platform::open)?;
    launcher::hide_window(&app);
    Ok(())
}

/// Opens the app at `path` with `open`, if it is in the list.
fn open_listed(
    catalog: &Catalog,
    path: &str,
    open: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let Some(path) = catalog.find(path) else {
        return Err(format!("{path} is not an app the launcher listed"));
    };
    open(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_display_name_without_app() {
        let app = App::new("/Applications/Safari.app".into(), "Safari.app", &[]);
        assert_eq!(app.name, "Safari");
    }

    #[test]
    fn does_not_start_a_rebuild_while_one_is_running() {
        let catalog = Catalog::default();
        assert!(catalog.start_rebuild());
        assert!(!catalog.start_rebuild());

        catalog.finish_rebuild(vec![App::new(
            "/Applications/Slack.app".into(),
            "Slack",
            &[],
        )]);
        assert_eq!(catalog.apps().len(), 1);
        assert!(catalog.start_rebuild());
    }

    #[test]
    fn opens_only_apps_in_the_list() {
        let catalog = Catalog::default();
        catalog.finish_rebuild(vec![App::new(
            "/Applications/Slack.app".into(),
            "Slack",
            &[],
        )]);
        let mut opened = Vec::new();
        let mut open = |path: &Path| {
            opened.push(path.to_path_buf());
            Ok(())
        };

        assert_eq!(
            open_listed(&catalog, "/Applications/Slack.app", &mut open),
            Ok(())
        );
        assert!(open_listed(&catalog, "/tmp/Other.app", &mut open).is_err());
        assert_eq!(opened, [PathBuf::from("/Applications/Slack.app")]);
    }

    #[test]
    fn opens_an_app_by_the_path_a_search_returned() {
        // A name whose voiced mark is kept apart, as macOS writes file names.
        let path = "/Applications/ク\u{3099}ラフ.app";
        let catalog = Catalog::default();
        catalog.finish_rebuild(vec![App::new(path.into(), "ク\u{3099}ラフ", &[])]);
        let hits = catalog.search("グラフ");
        let mut opened = Vec::new();

        let result = open_listed(&catalog, &hits[0].path, |path| {
            opened.push(path.to_path_buf());
            Ok(())
        });

        assert_eq!(result, Ok(()));
        assert_eq!(opened, [PathBuf::from(path)]);
    }
}
