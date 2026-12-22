//! The list of the apps the launcher can open: the apps of the last rebuild
//! and the items they are listed as, which rebuild comes next, and the answers
//! to the page asking for an icon. Looking for the apps is left to who
//! rebuilds the list.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard};

use tauri::http::header::CONTENT_TYPE;
use tauri::http::{Response, StatusCode};

use super::icons::{self, Appearance, Changed, Icons, Look, Png};
use super::{KIND, platform};
use crate::items::Item;

/// An app the launcher can open. What it is called and found by is in the
/// item it is listed as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub path: PathBuf,
    /// When it last changed in the ways that tell its icon may have.
    changed: Changed,
}

impl App {
    /// An app shown as `display_name` and also found by `other_names`, which
    /// last changed as `changed` says, and the item it is listed as, in the
    /// look the list numbers `look`.
    pub fn new(
        path: PathBuf,
        display_name: &str,
        other_names: &[String],
        changed: Changed,
        look: u64,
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
            icons::address(&path, changed, look),
        );
        (App { path, changed }, item)
    }
}

/// The apps found by the last rebuild, the items they are listed as, the
/// look their icons are drawn in, and whether a rebuild has finished at all,
/// replaced together.
#[derive(Default)]
pub struct Listing {
    apps: Vec<App>,
    pub items: Arc<[Item]>,
    pub look: Look,
    /// False until the first rebuild has finished: until then the list is
    /// empty because nothing was looked for yet.
    pub rebuilt: bool,
}

impl Listing {
    fn find(&self, path: &str) -> Option<&App> {
        self.apps.iter().find(|app| app.path.as_os_str() == path)
    }
}

/// Whether a rebuild is running, and what comes after it.
#[derive(Default)]
struct Rebuilds {
    running: bool,
    /// The look last asked for while a rebuild ran.
    asked: Option<Look>,
    /// The look of the last rebuild started, and the number of that look,
    /// which the addresses of its icons carry. Each new look has a number of
    /// its own, so that going back to an earlier look does not give the page
    /// an address it may have kept the earlier picture of.
    numbered: Option<(Look, u64)>,
}

impl Rebuilds {
    /// Starts a rebuild in `look`, and gives the number of that look.
    fn start(&mut self, look: Look) -> u64 {
        let number = match self.numbered {
            Some((numbered, number)) if numbered == look => number,
            Some((_, number)) => number + 1,
            None => 0,
        };
        self.running = true;
        self.numbered = Some((look, number));
        number
    }
}

/// The list of apps, rebuilt in the background while the launcher is used,
/// and their icons.
pub struct Catalog {
    listing: Mutex<Arc<Listing>>,
    rebuilds: Mutex<Rebuilds>,
    /// How many times macOS said the icon style changed.
    pub style_changes: AtomicU64,
    icons: Icons,
}

impl Default for Catalog {
    fn default() -> Catalog {
        Catalog::new(|path, appearance| {
            platform::with_pool(|| platform::icon_png(path, appearance))
        })
    }
}

impl Catalog {
    /// An empty list, whose icons `render` makes from the path of an app,
    /// drawn in an appearance.
    pub fn new(render: impl Fn(&Path, Appearance) -> Option<Vec<u8>> + Send + 'static) -> Catalog {
        Catalog {
            listing: Mutex::default(),
            rebuilds: Mutex::default(),
            style_changes: AtomicU64::default(),
            icons: Icons::new(render),
        }
    }

    pub fn listing(&self) -> Arc<Listing> {
        Arc::clone(
            &self
                .listing
                .lock()
                .expect("the list of apps is never poisoned"),
        )
    }

    fn rebuilds(&self) -> MutexGuard<'_, Rebuilds> {
        self.rebuilds
            .lock()
            .expect("the state of the rebuilds is never poisoned")
    }

    /// Starts a rebuild in `look`, and gives the number of that look. None
    /// when one is already running: `look` is then the one that rebuild
    /// is followed by, unless it ends in that look.
    pub fn start(&self, look: Look) -> Option<u64> {
        let mut rebuilds = self.rebuilds();
        if rebuilds.running {
            rebuilds.asked = Some(look);
            return None;
        }
        Some(rebuilds.start(look))
    }

    /// Puts the list rebuilt in `look` in place and marks the rebuild as
    /// done. The icons of its apps are made ahead, so that a row does not
    /// wait for one. Gives the look to rebuild in next, and its number, when
    /// another look was asked for meanwhile: that rebuild is started.
    pub fn finish(&self, found: Vec<(App, Item)>, look: Look) -> Option<(Look, u64)> {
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
            look,
            rebuilt: true,
        });
        self.icons.make_ahead(listed, look);
        let mut rebuilds = self.rebuilds();
        rebuilds.running = false;
        let next = rebuilds.asked.take().filter(|&asked| asked != look)?;
        Some((next, rebuilds.start(next)))
    }

    /// The app at `path`, if it is in the list. Nothing else is opened, and
    /// nothing else has its icon handed out.
    pub fn find(&self, path: &str) -> Option<App> {
        self.listing().find(path).cloned()
    }

    /// Hands `respond` what the page gets for the icon it asks for, given the
    /// part of the address after the host: the picture, or "not found" when
    /// the address is not that of an app in the list or macOS gave no
    /// picture. The picture is the one the app has now, in the look of the
    /// list, whichever time and look the address carries.
    pub fn answer_icon(
        &self,
        address_path: &str,
        respond: impl FnOnce(Response<Vec<u8>>) + Send + 'static,
    ) {
        let listing = self.listing();
        let Some(app) = icons::path_in(address_path).and_then(|path| listing.find(&path)) else {
            return respond(icon_response(None));
        };
        self.icons
            .get(&app.path, app.changed, listing.look, move |png| {
                respond(icon_response(png));
            });
    }

    /// Lists `found` as a rebuild in the look Hako starts in would.
    #[cfg(test)]
    pub fn list(&self, found: Vec<(App, Item)>) {
        assert_eq!(self.start(Look::default()), Some(0));
        assert_eq!(self.finish(found, Look::default()), None);
    }

    /// The items `query` finds among the apps alone, best first.
    #[cfg(test)]
    pub fn search(&self, query: &str) -> Vec<Item> {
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    use tauri::http::Uri;

    use super::*;
    use crate::apps::testing::{app, app_in, changed_at};
    use crate::search::Searchable;

    const WAIT: Duration = Duration::from_secs(10);

    const LIGHT: Look = Look {
        appearance: Appearance::Light,
        style_changes: 0,
    };

    const DARK: Look = Look {
        appearance: Appearance::Dark,
        style_changes: 0,
    };

    /// The look after macOS said the icon style changed once.
    const RESTYLED: Look = Look {
        appearance: Appearance::Light,
        style_changes: 1,
    };

    /// A list whose icons are the path of the app as bytes, and the paths
    /// icons were made for, in order.
    fn recording_catalog() -> (Catalog, Receiver<PathBuf>) {
        let (made, log) = mpsc::channel();
        let catalog = Catalog::new(move |path, _| {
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
            0,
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
        let catalog = Catalog::new(|_, _| None);
        assert_eq!(catalog.start(LIGHT), Some(0));
        assert_eq!(catalog.start(LIGHT), None);

        // Asked for in the look it ends in, it is not followed by another.
        let next = catalog.finish(vec![app("/Applications/Slack.app", 0)], LIGHT);

        assert_eq!(next, None);
        assert_eq!(catalog.listing().apps.len(), 1);
        assert_eq!(catalog.listing().items.len(), 1);
        assert_eq!(catalog.start(LIGHT), Some(0));
    }

    #[test]
    fn follows_a_rebuild_with_one_in_the_look_last_asked_for() {
        let catalog = Catalog::new(|_, _| None);
        assert_eq!(catalog.start(LIGHT), Some(0));
        // The icon style changes, and then the appearance.
        let restyled_dark = Look {
            appearance: Appearance::Dark,
            ..RESTYLED
        };
        assert_eq!(catalog.start(RESTYLED), None);
        assert_eq!(catalog.start(restyled_dark), None);

        let next = catalog.finish(Vec::new(), LIGHT);

        assert_eq!(next, Some((restyled_dark, 1)));
        // That rebuild is running.
        assert_eq!(catalog.start(LIGHT), None);
    }

    #[test]
    fn does_not_follow_a_rebuild_when_the_look_went_back_meanwhile() {
        let catalog = Catalog::new(|_, _| None);
        assert_eq!(catalog.start(LIGHT), Some(0));
        assert_eq!(catalog.start(DARK), None);
        assert_eq!(catalog.start(LIGHT), None);

        assert_eq!(catalog.finish(Vec::new(), LIGHT), None);
    }

    #[test]
    fn numbers_each_new_look_and_never_goes_back_to_an_earlier_number() {
        let catalog = Catalog::new(|_, _| None);
        let mut numbers = Vec::new();
        for look in [LIGHT, LIGHT, DARK, LIGHT, RESTYLED, RESTYLED] {
            numbers.push(catalog.start(look).expect("no rebuild running"));
            assert_eq!(catalog.finish(Vec::new(), look), None);
        }

        assert_eq!(numbers, [0, 0, 1, 2, 3, 3]);
    }

    #[test]
    fn draws_the_icons_in_the_look_of_the_list_whatever_the_address_says() {
        let path = "/Applications/Notes.app";
        let (drawn, log) = mpsc::channel();
        let catalog = Catalog::new(move |_, appearance| {
            let _ = drawn.send(appearance);
            Some(format!("{appearance:?}").into_bytes())
        });
        catalog.list(vec![app(path, 1)]);
        let light = catalog.search("notes")[0].icon().to_owned();
        assert_eq!(answer_icon(&catalog, &light).body(), b"Light");
        assert_eq!(log.recv_timeout(WAIT), Ok(Appearance::Light));

        let number = catalog.start(DARK).expect("no rebuild running");
        assert_eq!(catalog.finish(vec![app_in(path, 1, number)], DARK), None);
        let dark = catalog.search("notes")[0].icon().to_owned();

        assert_ne!(dark, light);
        assert_eq!(answer_icon(&catalog, &dark).body(), b"Dark");
        assert_eq!(answer_icon(&catalog, &light).body(), b"Dark");
        assert_eq!(log.recv_timeout(WAIT), Ok(Appearance::Dark));
        assert_eq!(log.try_iter().count(), 0);
    }

    #[test]
    fn gives_each_item_the_address_of_its_icon() {
        let catalog = Catalog::new(|_, _| None);
        catalog.list(vec![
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
                "icon://localhost/%2FApplications%2FSlack%2Eapp?v=5000000000.5000000000.0",
                "icon://localhost/%2FApplications%2FSlack%20Helper%2Eapp?v=7000000000.7000000000.0",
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
        catalog.list(paths.iter().map(|path| app(path, 1)).collect());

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
        let catalog = Catalog::new(move |_, _| Some(vec![made.fetch_add(1, Ordering::Relaxed)]));
        catalog.list(vec![app(path, 1)]);
        let old = catalog.search("slack")[0].icon().to_owned();
        let before = answer_icon(&catalog, &old);
        catalog.list(vec![app(path, 2)]);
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
        catalog.list(vec![app("/Applications/Slack.app", 1)]);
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
        let catalog = Catalog::new(|_, _| None);
        catalog.list(vec![app("/Applications/Slack.app", 1)]);
        let item = catalog.search("slack").remove(0);

        let response = answer_icon(&catalog, item.icon());

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn makes_ahead_the_icons_a_rebuild_finds_not_made_yet() {
        let (catalog, log) = recording_catalog();
        catalog.list(vec![app("/Applications/Slack.app", 1)]);
        assert_eq!(
            log.recv_timeout(WAIT),
            Ok(PathBuf::from("/Applications/Slack.app"))
        );

        catalog.list(vec![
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
