//! The apps the launcher can open, as one source of its items: the list of
//! them, their icons, and opening one. Looking for them on disk is in `scan`,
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
use std::time::Instant;

use tauri::http::header::CONTENT_TYPE;
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Manager, UriSchemeResponder};

pub use icons::SCHEME as ICON_SCHEME;
use icons::{Changed, Icons, Png};

use crate::items::{self, Item, Outcome, Source};
use crate::launcher;

/// The kind of the items the apps are listed as. An app's key is its path.
const KIND: &str = "app";

/// An app the launcher can open. What it is called and found by is in the
/// item it is listed as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    path: PathBuf,
    /// When it last changed in the ways that tell its icon may have.
    changed: Changed,
}

impl App {
    /// An app shown as `display_name` and also found by `other_names`, which
    /// last changed as `changed` says, and the item it is listed as.
    fn new(
        path: PathBuf,
        display_name: &str,
        other_names: &[String],
        changed: Changed,
    ) -> (App, Item) {
        let name = display_name
            .strip_suffix(".app")
            .unwrap_or(display_name)
            .to_owned();
        let key = path.to_string_lossy();
        let item = Item::new(
            KIND,
            &key,
            name,
            other_names,
            icons::address(&path, changed),
        );
        (App { path, changed }, item)
    }
}

/// The apps found by the last rebuild, and the items they are listed as,
/// replaced together.
#[derive(Default)]
struct Listing {
    apps: Vec<App>,
    items: Arc<[Item]>,
}

/// The list of apps, rebuilt in the background while the launcher is used,
/// and their icons.
struct Catalog {
    listing: Mutex<Arc<Listing>>,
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
            listing: Mutex::default(),
            rebuilding: AtomicBool::default(),
            icons: Icons::new(render),
        }
    }

    fn listing(&self) -> Arc<Listing> {
        Arc::clone(
            &self
                .listing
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
    fn finish_rebuild(&self, found: Vec<(App, Item)>) {
        let (apps, items): (Vec<App>, Vec<Item>) = found.into_iter().unzip();
        let listed = apps
            .iter()
            .map(|app| (app.path.clone(), app.changed))
            .collect();
        *self
            .listing
            .lock()
            .expect("the list of apps is never poisoned") = Arc::new(Listing {
            apps,
            items: items.into(),
        });
        self.rebuilding.store(false, Ordering::Release);
        self.icons.make_ahead(listed);
    }

    /// The app at `path`, if it is in the list. Nothing else is opened, and
    /// nothing else has its icon handed out.
    fn find(&self, path: &str) -> Option<App> {
        self.listing()
            .apps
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
        self.icons.get(&app.path, app.changed, move |png| {
            respond(icon_response(png));
        });
    }

    /// The items `query` finds among the apps alone, best first.
    #[cfg(test)]
    fn search(&self, query: &str) -> Vec<Item> {
        let listing = self.listing();
        crate::search::search(listing.items.iter(), query, |_| 0.0)
            .into_iter()
            .cloned()
            .collect()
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

/// The apps, as a source of the launcher's items. Clones share one list.
#[derive(Clone, Default)]
pub struct Apps(Arc<Catalog>);

impl Apps {
    /// Answers the page asking for an icon at an address a search returned.
    pub fn serve_icon(&self, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
        self.0.answer_icon(request.uri().path(), move |response| {
            // The answer may go out from the thread that makes the icons.
            platform::with_pool(|| responder.respond(response));
        });
    }
}

impl Source for Apps {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn items(&self) -> Arc<[Item]> {
        Arc::clone(&self.0.listing().items)
    }

    /// Every app is listed when nothing is typed, so the launcher also shows
    /// what is installed.
    fn listed_when_empty(&self) -> bool {
        true
    }

    /// Rebuilds the list of apps in the background, unless a rebuild is
    /// already running, so an app installed since the last time is found.
    fn refresh(&self, app: &AppHandle) {
        if !self.0.start_rebuild() {
            return;
        }
        let home = app.path().home_dir().ok();
        let catalog = Arc::clone(&self.0);
        let app = app.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let found = platform::with_pool(|| {
                scan::collect(&scan::locations(home.as_deref()), platform::display_name)
            });
            log::info!(
                "rebuilt the list of apps: {} apps in {} ms",
                found.len(),
                started.elapsed().as_millis()
            );
            catalog.finish_rebuild(found);
            items::changed(&app);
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
        // Hako is in front: since macOS 14 an app opened at the request of
        // one that is not in front may stay behind.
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
    use std::sync::atomic::AtomicU8;
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, SystemTime};

    use tauri::http::Uri;

    use super::*;
    use crate::search::Searchable;

    const WAIT: Duration = Duration::from_secs(10);

    /// An app named as its file is, whose folder and Info.plist last changed
    /// `seconds` after 1970, and its item.
    fn app(path: &str, seconds: u64) -> (App, Item) {
        let name = Path::new(path).file_stem().unwrap().to_string_lossy();
        App::new(path.into(), &name, &[], changed_at(seconds))
    }

    fn changed_at(seconds: u64) -> Changed {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        Changed {
            folder: time,
            info_plist: time,
        }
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
        let (_, item) = App::new(
            "/Applications/Safari.app".into(),
            "Safari.app",
            &[],
            changed_at(0),
        );
        assert_eq!(item.name(), "Safari");
    }

    #[test]
    fn lists_an_app_as_an_item_of_kind_app_keyed_by_its_path() {
        let (_, item) = app("/Applications/Slack.app", 5);
        assert_eq!(item.id(), "app:/Applications/Slack.app");
    }

    #[test]
    fn does_not_start_a_rebuild_while_one_is_running() {
        let catalog = Catalog::new(|_| None);
        assert!(catalog.start_rebuild());
        assert!(!catalog.start_rebuild());

        catalog.finish_rebuild(vec![app("/Applications/Slack.app", 0)]);
        assert_eq!(catalog.listing().apps.len(), 1);
        assert_eq!(catalog.listing().items.len(), 1);
        assert!(catalog.start_rebuild());
    }

    #[test]
    fn opens_only_apps_in_the_list() {
        let catalog = Catalog::new(|_| None);
        catalog.finish_rebuild(vec![app("/Applications/Slack.app", 0)]);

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
        let catalog = Catalog::new(|_| None);
        catalog.finish_rebuild(vec![app(path, 0)]);
        let found = catalog.search("グラフ");
        let (kind, key) = items::parse(found[0].id()).unwrap();
        assert_eq!(kind, KIND);

        assert_eq!(listed(&catalog, key), Ok(PathBuf::from(path)));
    }

    #[test]
    fn gives_each_item_the_address_of_its_icon() {
        let catalog = Catalog::new(|_| None);
        catalog.finish_rebuild(vec![
            app("/Applications/Slack.app", 5),
            app("/Applications/Slack Helper.app", 7),
        ]);

        let icons: Vec<String> = catalog
            .search("slack")
            .into_iter()
            .map(|item| item.icon().to_owned())
            .collect();

        assert_eq!(
            icons,
            [
                "icon://localhost/%2FApplications%2FSlack%2Eapp?v=5000000000.5000000000",
                "icon://localhost/%2FApplications%2FSlack%20Helper%2Eapp?v=7000000000.7000000000",
            ]
        );
    }

    #[test]
    fn answers_the_address_of_an_item_with_the_icon_of_that_app() {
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
            let found = catalog.search(&name);
            let item = found.first().expect(path);
            assert_eq!(item.id(), format!("app:{path}"));

            let response = answer_icon(&catalog, item.icon());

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
        let old = catalog.search("slack")[0].icon().to_owned();
        let before = answer_icon(&catalog, &old);
        catalog.finish_rebuild(vec![app(path, 2)]);
        let new = catalog.search("slack")[0].icon().to_owned();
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
        let item = catalog.search("slack").remove(0);

        let response = answer_icon(&catalog, item.icon());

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
        let item = catalog.search("notes").remove(0);
        assert_eq!(answer_icon(&catalog, item.icon()).status(), StatusCode::OK);
        assert_eq!(log.try_iter().count(), 0);
    }
}
