//! The apps the launcher can open: the list of them, finding them by what was
//! typed, their icons, and opening one. Looking for them on disk is in `scan`,
//! making and keeping their icons is in `icons`, and what only macOS can do is
//! in `platform`.

mod icons;
mod platform;
mod scan;
#[cfg(test)]
mod testing;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

use serde::Serialize;
use tauri::http::header::CONTENT_TYPE;
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, UriSchemeContext, UriSchemeResponder};

pub use icons::SCHEME as ICON_SCHEME;
use icons::{Icons, Png};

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
    /// When it last changed, which is when its icon may have.
    modified: SystemTime,
}

impl App {
    /// An app shown as `display_name` and also found by `other_names`, which
    /// last changed at `modified`.
    fn new(path: PathBuf, display_name: &str, other_names: &[String], modified: SystemTime) -> App {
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
        App {
            name,
            path,
            keys,
            modified,
        }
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
    /// The address its icon is asked for at.
    icon: String,
}

/// The list of apps, rebuilt in the background while the launcher is used,
/// and their icons.
pub struct Catalog {
    apps: Mutex<Arc<Vec<App>>>,
    rebuilding: AtomicBool,
    icons: Icons,
}

impl Default for Catalog {
    fn default() -> Catalog {
        Catalog::new(|path| platform::with_pool(|| platform::icon_png(path)))
    }
}

impl Catalog {
    /// An empty list, whose icons `render` makes from the path of an app.
    fn new(render: impl Fn(&Path) -> Option<Vec<u8>> + Send + 'static) -> Catalog {
        Catalog {
            apps: Mutex::default(),
            rebuilding: AtomicBool::default(),
            icons: Icons::new(render),
        }
    }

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

    /// Puts the rebuilt list in place and marks the rebuild as done. The
    /// icons of its apps are made ahead, so that a row does not wait for one.
    fn finish_rebuild(&self, apps: Vec<App>) {
        let listed = apps
            .iter()
            .map(|app| (app.path.clone(), app.modified))
            .collect();
        *self
            .apps
            .lock()
            .expect("the list of apps is never poisoned") = Arc::new(apps);
        self.rebuilding.store(false, Ordering::Release);
        self.icons.make_ahead(listed);
    }

    fn search(&self, query: &str) -> Vec<Hit> {
        search::search(&self.apps(), query)
            .into_iter()
            .map(|app| Hit {
                name: app.name.clone(),
                path: app.path.to_string_lossy().into_owned(),
                icon: icons::address(&app.path, app.modified),
            })
            .collect()
    }

    /// The app at `path`, if it is in the list. Nothing else is opened, and
    /// nothing else has its icon handed out.
    fn find(&self, path: &str) -> Option<App> {
        self.apps()
            .iter()
            .find(|app| app.path.as_os_str() == path)
            .cloned()
    }

    /// Hands `respond` what the page gets for the icon it asks for, given the
    /// part of the address after the host: the picture, or "not found" when
    /// the address is not that of an app in the list or macOS gave no
    /// picture. The picture is the one the app has now, whichever time the
    /// address carries.
    fn answer_icon(
        &self,
        address_path: &str,
        respond: impl FnOnce(Response<Vec<u8>>) + Send + 'static,
    ) {
        let Some(app) = icons::path_in(address_path).and_then(|path| self.find(&path)) else {
            return respond(icon_response(None));
        };
        self.icons.get(&app.path, app.modified, move |png| {
            respond(icon_response(png));
        });
    }
}

/// What the page gets for an icon: the PNG, or "not found" without one.
fn icon_response(png: Option<Png>) -> Response<Vec<u8>> {
    let response = match png {
        Some(png) => Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, "image/png")
            .body(png.to_vec()),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new()),
    };
    response.expect("a status and a header that are constants make a response")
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
        let started = Instant::now();
        let apps = platform::with_pool(|| {
            scan::collect(&scan::locations(home.as_deref()), platform::display_name)
        });
        log::info!(
            "rebuilt the list of apps: {} apps in {} ms",
            apps.len(),
            started.elapsed().as_millis()
        );
        app.state::<Catalog>().finish_rebuild(apps);
        if let Err(error) = app.emit(CHANGED_EVENT, ()) {
            log::error!("failed to tell the webview the apps changed: {error}");
        }
    });
}

/// Answers the page asking for an icon at an address a search returned.
pub fn serve_icon<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    context
        .app_handle()
        .state::<Catalog>()
        .answer_icon(request.uri().path(), move |response| {
            // The answer may go out from the thread that makes the icons.
            platform::with_pool(|| responder.respond(response));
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
    if let Err(error) = open_listed(&catalog, &path, platform::open) {
        log::error!("failed to open an app: {error}");
        return Err(error);
    }
    log::info!("opened {path}");
    launcher::hide_window(&app);
    Ok(())
}

/// Opens the app at `path` with `open`, if it is in the list.
fn open_listed(
    catalog: &Catalog,
    path: &str,
    open: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let Some(app) = catalog.find(path) else {
        return Err(format!("{path} is not an app the launcher listed"));
    };
    open(&app.path)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU8;
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    use tauri::http::Uri;

    use super::*;

    const WAIT: Duration = Duration::from_secs(10);

    /// An app named as its file is, which last changed `seconds` after 1970.
    fn app(path: &str, seconds: u64) -> App {
        let name = Path::new(path).file_stem().unwrap().to_string_lossy();
        App::new(
            path.into(),
            &name,
            &[],
            SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
        )
    }

    /// A list whose icons are the path of the app as bytes, and the paths
    /// icons were made for, in order.
    fn recording_catalog() -> (Catalog, Receiver<PathBuf>) {
        let (made, log) = mpsc::channel();
        let catalog = Catalog::new(move |path| {
            let _ = made.send(path.to_owned());
            Some(path.to_string_lossy().into_owned().into_bytes())
        });
        (catalog, log)
    }

    /// What the page gets when it asks for the icon at `address`.
    fn answer_icon(catalog: &Catalog, address: &str) -> Response<Vec<u8>> {
        let (respond, answer) = mpsc::channel();
        let address: Uri = address.parse().expect("an address the page can ask at");
        catalog.answer_icon(address.path(), move |response| {
            let _ = respond.send(response);
        });
        answer.recv_timeout(WAIT).expect("an answer")
    }

    #[test]
    fn shows_the_display_name_without_app() {
        let app = App::new(
            "/Applications/Safari.app".into(),
            "Safari.app",
            &[],
            SystemTime::UNIX_EPOCH,
        );
        assert_eq!(app.name, "Safari");
    }

    #[test]
    fn does_not_start_a_rebuild_while_one_is_running() {
        let catalog = Catalog::new(|_| None);
        assert!(catalog.start_rebuild());
        assert!(!catalog.start_rebuild());

        catalog.finish_rebuild(vec![app("/Applications/Slack.app", 0)]);
        assert_eq!(catalog.apps().len(), 1);
        assert!(catalog.start_rebuild());
    }

    #[test]
    fn opens_only_apps_in_the_list() {
        let catalog = Catalog::new(|_| None);
        catalog.finish_rebuild(vec![app("/Applications/Slack.app", 0)]);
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
        let catalog = Catalog::new(|_| None);
        catalog.finish_rebuild(vec![app(path, 0)]);
        let hits = catalog.search("グラフ");
        let mut opened = Vec::new();

        let result = open_listed(&catalog, &hits[0].path, |path| {
            opened.push(path.to_path_buf());
            Ok(())
        });

        assert_eq!(result, Ok(()));
        assert_eq!(opened, [PathBuf::from(path)]);
    }

    #[test]
    fn gives_each_hit_the_address_of_its_icon() {
        let catalog = Catalog::new(|_| None);
        catalog.finish_rebuild(vec![
            app("/Applications/Slack.app", 5),
            app("/Applications/Slack Helper.app", 7),
        ]);

        let icons: Vec<String> = catalog
            .search("slack")
            .into_iter()
            .map(|hit| hit.icon)
            .collect();

        assert_eq!(
            icons,
            [
                "icon://localhost/%2FApplications%2FSlack%2Eapp?v=5000000000",
                "icon://localhost/%2FApplications%2FSlack%20Helper%2Eapp?v=7000000000",
            ]
        );
    }

    #[test]
    fn answers_the_address_of_a_hit_with_the_icon_of_that_app() {
        // A voiced mark kept apart, a space, and the characters an address
        // gives a meaning to.
        let paths = [
            "/Applications/ク\u{3099}ラフ.app",
            "/Applications/Visual Studio Code.app",
            "/Applications/100% Sure?.app",
            "/Applications/C#/Notes+More.app",
        ];
        let (catalog, _log) = recording_catalog();
        catalog.finish_rebuild(paths.iter().map(|path| app(path, 1)).collect());

        for path in paths {
            let name = Path::new(path).file_stem().unwrap().to_string_lossy();
            let hits = catalog.search(&name);
            let hit = hits.first().expect(path);
            assert_eq!(hit.path, path);

            let response = answer_icon(&catalog, &hit.icon);

            assert_eq!(response.status(), StatusCode::OK, "{path}");
            assert_eq!(response.headers()[CONTENT_TYPE], "image/png", "{path}");
            assert_eq!(response.body(), path.as_bytes(), "{path}");
        }
    }

    #[test]
    fn answers_an_address_from_before_the_app_changed_with_the_icon_it_has_now() {
        let path = "/Applications/Slack.app";
        // A different picture each time one is made.
        let made = AtomicU8::new(0);
        let catalog = Catalog::new(move |_| Some(vec![made.fetch_add(1, Ordering::Relaxed)]));
        catalog.finish_rebuild(vec![app(path, 1)]);
        let old = catalog.search("slack").remove(0).icon;
        let before = answer_icon(&catalog, &old);
        catalog.finish_rebuild(vec![app(path, 2)]);
        let new = catalog.search("slack").remove(0).icon;
        assert_ne!(old, new);

        let from_old = answer_icon(&catalog, &old);
        let from_new = answer_icon(&catalog, &new);

        assert_eq!(from_old.status(), StatusCode::OK);
        assert_ne!(from_old.body(), before.body());
        assert_eq!(from_old.body(), from_new.body());
    }

    #[test]
    fn answers_not_found_for_what_is_not_the_icon_of_a_listed_app() {
        let (catalog, log) = recording_catalog();
        catalog.finish_rebuild(vec![app("/Applications/Slack.app", 1)]);
        // The icon of the listed app is made ahead: wait for it, so that the
        // log below shows what the questions made.
        assert_eq!(
            log.recv_timeout(WAIT),
            Ok(PathBuf::from("/Applications/Slack.app"))
        );

        for address in [
            // Not in the list.
            "icon://localhost/%2Ftmp%2FOther%2Eapp?v=1",
            "icon://localhost/%2Fetc%2Fpasswd",
            // Not the address of a path at all.
            "icon://localhost/",
            "icon://localhost/%FF%FE",
        ] {
            let response = answer_icon(&catalog, address);
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{address}");
            assert!(response.body().is_empty(), "{address}");
        }
        assert_eq!(log.try_iter().count(), 0);
    }

    #[test]
    fn answers_not_found_when_no_icon_could_be_made() {
        let catalog = Catalog::new(|_| None);
        catalog.finish_rebuild(vec![app("/Applications/Slack.app", 1)]);
        let hit = catalog.search("slack").remove(0);

        let response = answer_icon(&catalog, &hit.icon);

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn makes_ahead_the_icons_a_rebuild_finds_not_made_yet() {
        let (catalog, log) = recording_catalog();
        catalog.finish_rebuild(vec![app("/Applications/Slack.app", 1)]);
        assert_eq!(
            log.recv_timeout(WAIT),
            Ok(PathBuf::from("/Applications/Slack.app"))
        );

        catalog.finish_rebuild(vec![
            app("/Applications/Slack.app", 1),
            app("/Applications/Notes.app", 1),
            app("/Applications/Safari.app", 1),
        ]);

        // Slack is first in the list and already made, so it is not made again.
        assert_eq!(
            log.recv_timeout(WAIT),
            Ok(PathBuf::from("/Applications/Notes.app"))
        );
        assert_eq!(
            log.recv_timeout(WAIT),
            Ok(PathBuf::from("/Applications/Safari.app"))
        );
        // And asking for one then makes nothing.
        let hit = catalog.search("notes").remove(0);
        assert_eq!(answer_icon(&catalog, &hit.icon).status(), StatusCode::OK);
        assert_eq!(log.try_iter().count(), 0);
    }
}
