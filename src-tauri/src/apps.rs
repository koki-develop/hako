//! The apps the launcher can open: where they are looked for, what they are
//! called, finding them by what was typed, and opening one.

use std::collections::HashSet;
use std::fs;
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

/// A place apps are looked for.
#[derive(Debug)]
enum Location {
    /// The apps in a folder, and in the folders inside it (Utilities, say),
    /// but not further down.
    Folder(PathBuf),
    /// One app.
    App(PathBuf),
}

/// Where apps are looked for: the three Applications folders, the apps macOS
/// keeps in CoreServices, and the Finder. Spotlight is not asked.
fn locations(home: Option<&Path>) -> Vec<Location> {
    let mut locations = vec![
        Location::Folder("/Applications".into()),
        Location::Folder("/System/Applications".into()),
    ];
    if let Some(home) = home {
        locations.push(Location::Folder(home.join("Applications")));
    }
    locations.push(Location::Folder(
        "/System/Library/CoreServices/Applications".into(),
    ));
    locations.push(Location::App(
        "/System/Library/CoreServices/Finder.app".into(),
    ));
    locations
}

/// The apps in `locations`, each once, named by `display_name`. A location
/// that does not exist is skipped.
fn collect(locations: &[Location], display_name: impl Fn(&Path) -> String) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for location in locations {
        let bundles = match location {
            Location::Folder(folder) => bundles_in(folder),
            Location::App(path) if is_bundle(path) => vec![path.clone()],
            Location::App(_) => Vec::new(),
        };
        for path in bundles {
            // Links to the same app, such as /Applications/Safari.app, which
            // macOS points at the copy it keeps elsewhere, count once.
            let Ok(real) = fs::canonicalize(&path) else {
                continue;
            };
            if !seen.insert(real) {
                continue;
            }
            let mut other_names = bundle_names(&path);
            if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                other_names.push(stem.to_owned());
            }
            apps.push(App::new(path.clone(), &display_name(&path), &other_names));
        }
    }
    apps
}

/// The apps in `folder` and in the folders directly inside it. What is inside
/// an app is never looked at.
fn bundles_in(folder: &Path) -> Vec<PathBuf> {
    let mut bundles = Vec::new();
    for path in children(folder) {
        if is_bundle(&path) {
            bundles.push(path);
        } else if path.is_dir() {
            bundles.extend(children(&path).into_iter().filter(|path| is_bundle(path)));
        }
    }
    bundles
}

fn children(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries.flatten().map(|entry| entry.path()).collect()
}

fn is_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "app") && path.is_dir()
}

/// The names the app gives itself in its Info.plist. They are the English
/// names: the Japanese ones live in its localizations.
fn bundle_names(app: &Path) -> Vec<String> {
    let Ok(plist::Value::Dictionary(info)) =
        plist::Value::from_file(app.join("Contents/Info.plist"))
    else {
        return Vec::new();
    };
    ["CFBundleDisplayName", "CFBundleName"]
        .into_iter()
        .filter_map(|key| info.get(key)?.as_string().map(str::to_owned))
        .collect()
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
        let apps =
            platform::with_pool(|| collect(&locations(home.as_deref()), platform::display_name));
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

#[cfg(target_os = "macos")]
mod platform {
    use std::path::Path;

    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSFileManager, NSString, NSURL};

    /// Runs `f` with an autorelease pool, which a thread of Hako's own has
    /// to provide for the objects macOS hands back.
    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        objc2::rc::autoreleasepool(|_| f())
    }

    /// The name the Finder shows, in Hako's language.
    pub fn display_name(path: &Path) -> String {
        NSFileManager::defaultManager()
            .displayNameAtPath(&NSString::from_str(&path.to_string_lossy()))
            .to_string()
    }

    pub fn open(path: &Path) -> Result<(), String> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(format!("macOS could not open {}", path.display()))
        }
    }
}

/// Linux builds are for checking and testing the code, so they name apps by
/// their file and open nothing.
#[cfg(not(target_os = "macos"))]
mod platform {
    use std::path::Path;

    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        f()
    }

    pub fn display_name(path: &Path) -> String {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn open(path: &Path) -> Result<(), String> {
        Err(format!("opening {} works on macOS only", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// A new, empty folder under the system's temporary folder, removed when
    /// dropped.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new() -> TempFolder {
            static COUNT: AtomicUsize = AtomicUsize::new(0);
            let folder = std::env::temp_dir().join(format!(
                "hako-apps-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&folder).unwrap();
            TempFolder(folder)
        }

        fn join(&self, path: &str) -> PathBuf {
            self.0.join(path)
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_app(path: &Path) {
        fs::create_dir_all(path.join("Contents")).unwrap();
    }

    fn file_name(path: &Path) -> String {
        path.file_name().unwrap().to_string_lossy().into_owned()
    }

    /// The file names of what `locations` collects, sorted.
    fn collected(locations: &[Location]) -> Vec<String> {
        let mut names: Vec<String> = collect(locations, file_name)
            .iter()
            .map(|app| file_name(&app.path))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn collects_apps_and_the_apps_one_folder_down() {
        let folder = TempFolder::new();
        make_app(&folder.join("A.app"));
        make_app(&folder.join("Utilities/B.app"));
        make_app(&folder.join("Deep/Deeper/C.app"));
        make_app(&folder.join("A.app/Contents/Inner.app"));
        fs::write(folder.join("Notes.txt"), "").unwrap();

        assert_eq!(
            collected(&[Location::Folder(folder.0.clone())]),
            ["A.app", "B.app"]
        );
    }

    #[test]
    fn takes_one_app_and_skips_locations_that_do_not_exist() {
        let core = TempFolder::new();
        make_app(&core.join("Finder.app"));
        make_app(&core.join("Other.app"));

        let locations = [
            Location::Folder(core.join("missing")),
            Location::App(core.join("Finder.app")),
            Location::App(core.join("Missing.app")),
        ];
        assert_eq!(collected(&locations), ["Finder.app"]);
    }

    #[test]
    fn counts_links_to_the_same_app_once() {
        let folder = TempFolder::new();
        let elsewhere = TempFolder::new();
        make_app(&elsewhere.join("Safari.app"));
        std::os::unix::fs::symlink(elsewhere.join("Safari.app"), folder.join("Safari.app"))
            .unwrap();

        let locations = [
            Location::Folder(folder.0.clone()),
            Location::Folder(elsewhere.0.clone()),
        ];
        assert_eq!(collected(&locations), ["Safari.app"]);
    }

    #[test]
    fn looks_in_the_applications_folders_coreservices_and_the_finder() {
        let paths: Vec<String> = locations(Some(Path::new("/Users/koki")))
            .iter()
            .map(|location| format!("{location:?}"))
            .collect();
        assert_eq!(
            paths,
            [
                r#"Folder("/Applications")"#,
                r#"Folder("/System/Applications")"#,
                r#"Folder("/Users/koki/Applications")"#,
                r#"Folder("/System/Library/CoreServices/Applications")"#,
                r#"App("/System/Library/CoreServices/Finder.app")"#,
            ]
        );
    }

    #[test]
    fn shows_the_display_name_without_app() {
        let app = App::new("/Applications/Safari.app".into(), "Safari.app", &[]);
        assert_eq!(app.name, "Safari");
    }

    #[test]
    fn finds_apps_by_the_names_in_their_info_plist() {
        let folder = TempFolder::new();
        let notes = folder.join("Notes.app");
        make_app(&notes);
        fs::write(
            notes.join("Contents/Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Notes</string>
<key>CFBundleDisplayName</key><string>Notes Display</string>
</dict></plist>"#,
        )
        .unwrap();

        let apps = collect(&[Location::Folder(folder.0.clone())], |_| "メモ".to_owned());
        let catalog = Catalog::default();
        catalog.finish_rebuild(apps);
        for query in ["メモ", "notes", "display", "めも"] {
            let names: Vec<String> = catalog
                .search(query)
                .into_iter()
                .map(|hit| hit.name)
                .collect();
            assert_eq!(names, ["メモ"], "{query}");
        }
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
}
