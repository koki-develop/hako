//! The hotkeys the user gave to apps: how they are kept, what one does, and which rows the
//! settings list for them. An app is told by its place alone, as two can share
//! an identifier, such as Xcode and its beta.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::AppHandle;

use super::KIND;
use crate::base::hotkey::key::Hotkey;
use crate::base::hotkey::{self, OfItems};
use crate::base::items::{self, Item, Items};
use crate::base::opening;
use crate::support::preferences;
use crate::support::search::{self, Searchable};

/// The setting they are kept under, all in one.
const SETTING: &str = "appHotkeys";

/// The hotkeys of apps as they are kept. Clones share them.
#[derive(Clone, Default)]
pub struct Hotkeys(Arc<Mutex<AppHotkeys>>);

impl Hotkeys {
    fn lock(&self) -> MutexGuard<'_, AppHotkeys> {
        self.0.lock().expect("the hotkeys never get poisoned")
    }
}

impl OfItems for Hotkeys {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn setting(&self) -> &'static str {
        SETTING
    }

    fn read(&self) -> Vec<(String, Hotkey)> {
        let kept = AppHotkeys::read(preferences::read(SETTING).unwrap_or_default());
        let each = kept
            .each()
            .map(|(app, hotkey)| (app.id(), hotkey))
            .collect();
        *self.lock() = kept;
        each
    }

    fn keep(&self, id: &str, name: Option<String>, hotkey: Option<Hotkey>) -> Result<(), String> {
        let app = App::try_from(id.to_owned())?;
        let mut hotkeys = self.lock();
        match hotkey {
            Some(hotkey) => {
                // It can go while its hotkey is chosen.
                let name = name.unwrap_or_else(|| app.path().to_owned());
                hotkeys.give(&app, &name, hotkey);
            }
            None => hotkeys.remove(&app),
        }
        preferences::write(SETTING, &*hotkeys)
    }

    fn name(&self, id: &str) -> Option<String> {
        let app = App::try_from(id.to_owned()).ok()?;
        self.lock().name(&app).map(str::to_owned)
    }

    /// Brings the app to the front, which it stays in when it is there.
    fn pressed(&self, app: &AppHandle, id: &str) {
        log::info!("the hotkey of an app was pressed");
        if let Ok(opened) = App::try_from(id.to_owned()) {
            opening::open_by_hotkey(app, PathBuf::from(opened.path));
        }
    }
}

/// Leaves the app at `path` without a hotkey, as it was uninstalled. On the main thread.
pub fn on_uninstalled(app: &AppHandle, path: &str) {
    hotkey::on_item_gone(app, &App::at(path).id());
}

/// What the settings list of the apps for what was typed.
#[derive(Debug, Serialize)]
pub struct AppRows {
    rows: Vec<AppRow>,
    /// Whether the apps have been looked for yet. Until then there are no rows.
    complete: bool,
}

#[derive(Debug, Serialize)]
struct AppRow {
    /// What the page names the app by when it asks for a hotkey.
    id: App,
    name: String,
    /// The address of its icon, or nothing for an app that is gone.
    icon: Option<String>,
    hotkey: Option<String>,
}

/// The apps `query` finds, the one with the closest name first. On the main thread.
#[tauri::command]
pub fn search_app_hotkeys(
    items: tauri::State<Items>,
    hotkeys: tauri::State<Hotkeys>,
    query: String,
) -> AppRows {
    let listed = items.of_kind(KIND);
    if !listed.complete {
        return AppRows {
            rows: Vec::new(),
            complete: false,
        };
    }
    let found = found(&listed.items, &hotkeys.lock(), &query);
    AppRows {
        rows: found
            .into_iter()
            .map(|row| AppRow {
                hotkey: row.hotkey.map(hotkey::name),
                id: row.app,
                name: row.name,
                icon: row.icon,
            })
            .collect(),
        complete: true,
    }
}

/// An app a hotkey opens. The page knows it by the id the launcher lists it with.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct App {
    /// Where the app is, as the list of apps has it.
    path: String,
}

impl App {
    /// The app at `path`, as the list of apps has it.
    fn at(path: impl Into<String>) -> App {
        App { path: path.into() }
    }

    fn path(&self) -> &str {
        &self.path
    }

    fn id(&self) -> String {
        items::id(KIND, &self.path)
    }
}

impl TryFrom<String> for App {
    type Error = String;

    fn try_from(id: String) -> Result<App, String> {
        match items::parse(&id)? {
            (KIND, path) => Ok(App::at(path)),
            (kind, _) => Err(format!("an item of kind {kind} is no app")),
        }
    }
}

impl From<App> for String {
    fn from(app: App) -> String {
        app.id()
    }
}

/// An app with the hotkey that opens it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct AppHotkey {
    path: String,
    /// Its name when the hotkey was chosen, to call it by once it is gone.
    name: String,
    hotkey: Hotkey,
}

/// The hotkeys of apps. An app has one at most.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
struct AppHotkeys(Vec<AppHotkey>);

impl AppHotkeys {
    /// Reads each by itself, so that one that cannot be read takes no other with
    /// it.
    fn read(kept: Vec<Value>) -> AppHotkeys {
        let read = kept.into_iter().filter_map(|one| {
            AppHotkey::deserialize(one)
                .inspect_err(|error| log::error!("failed to read a hotkey in {SETTING}: {error}"))
                .ok()
        });
        AppHotkeys(read.collect())
    }

    fn each(&self) -> impl Iterator<Item = (App, Hotkey)> {
        self.0.iter().map(|kept| (App::at(&kept.path), kept.hotkey))
    }

    /// What the app was called when it was given its hotkey, if it has one.
    fn name(&self, app: &App) -> Option<&str> {
        self.kept(&app.path).map(|kept| kept.name.as_str())
    }

    /// Gives the app the hotkey, in the place of the one it had.
    fn give(&mut self, app: &App, name: &str, hotkey: Hotkey) {
        self.remove(app);
        self.0.push(AppHotkey {
            path: app.path.clone(),
            name: name.to_owned(),
            hotkey,
        });
    }

    fn remove(&mut self, app: &App) {
        self.0.retain(|kept| kept.path != app.path);
    }

    fn kept(&self, path: &str) -> Option<&AppHotkey> {
        self.0.iter().find(|kept| kept.path == path)
    }
}

/// A row of the settings: an app, or one that has a hotkey and is not among the
/// apps any more.
#[derive(Clone, Debug)]
struct Row {
    app: App,
    name: String,
    keys: Vec<String>,
    /// The address of its icon. An app that is gone has none.
    icon: Option<String>,
    hotkey: Option<Hotkey>,
}

impl Searchable for Row {
    fn name(&self) -> &str {
        &self.name
    }

    fn keys(&self) -> &[String] {
        &self.keys
    }
}

/// The rows `query` finds among the `apps`, all there are, and those that are gone
/// and have a hotkey: the one with the closest name first, however much each was
/// used. The page selects that one, and lists them by name (`rows.ts`).
fn found(apps: &[Item], hotkeys: &AppHotkeys, query: &str) -> Vec<Row> {
    let rows = rows(apps, hotkeys);
    let found = search::search([&rows], query, |_| 0.0);
    found.into_iter().cloned().collect()
}

fn rows(apps: &[Item], hotkeys: &AppHotkeys) -> Vec<Row> {
    let there: HashSet<_> = apps.iter().map(Item::key).collect();
    let gone = hotkeys
        .0
        .iter()
        .filter(|kept| !there.contains(kept.path.as_str()));
    let listed = apps.iter().map(|app| Row {
        app: App::at(app.key()),
        name: app.name().to_owned(),
        keys: app.keys().to_vec(),
        icon: Some(app.icon().to_owned()),
        hotkey: hotkeys.kept(app.key()).map(|kept| kept.hotkey),
    });
    listed
        .chain(gone.map(|kept| Row {
            app: App::at(&kept.path),
            name: kept.name.clone(),
            keys: vec![search::key(&kept.name)],
            icon: None,
            hotkey: Some(kept.hotkey),
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const S: Hotkey = option(1);
    const T: Hotkey = option(17);
    const Z: Hotkey = option(6);

    const fn option(key: u16) -> Hotkey {
        Hotkey {
            key,
            ..Hotkey::OPTION_SPACE
        }
    }

    fn at(name: &str) -> App {
        App::at(format!("/Applications/{name}.app"))
    }

    fn apps(names: &[&str]) -> Vec<Item> {
        names
            .iter()
            .map(|name| {
                Item::new(
                    KIND,
                    at(name).path(),
                    (*name).to_owned(),
                    &[],
                    format!("icon://{name}"),
                )
            })
            .collect()
    }

    fn given(hotkeys: &[(&str, Hotkey)]) -> AppHotkeys {
        let mut given = AppHotkeys::default();
        for (name, hotkey) in hotkeys {
            given.give(&at(name), name, *hotkey);
        }
        given
    }

    fn of(hotkeys: &AppHotkeys, name: &str) -> Option<Hotkey> {
        let mut each = hotkeys.each();
        each.find(|(app, _)| *app == at(name))
            .map(|(_, hotkey)| hotkey)
    }

    /// The names of the rows, with a mark on those of apps that are gone.
    fn named(apps: &[Item], hotkeys: &AppHotkeys, query: &str) -> Vec<String> {
        found(apps, hotkeys, query)
            .into_iter()
            .map(|row| match row.icon {
                Some(_) => row.name,
                None => format!("{}?", row.name),
            })
            .collect()
    }

    fn kept(hotkeys: &AppHotkeys) -> Vec<Value> {
        let text = serde_json::to_string(hotkeys).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn tells_the_page_of_the_rows_by_the_names_it_knows() {
        let row = AppRow {
            id: at("Slack"),
            name: "Slack".to_owned(),
            icon: None,
            hotkey: Some("⌥ S".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(AppRows {
                rows: vec![row],
                complete: true
            })
            .expect("JSON"),
            json!({
                "rows": [{
                    "id": "app:/Applications/Slack.app",
                    "name": "Slack",
                    "icon": null,
                    "hotkey": "⌥ S",
                }],
                "complete": true,
            })
        );
    }

    /// The page passes the id of an item of the launcher as it came.
    #[test]
    fn an_app_is_known_to_the_page_by_the_id_of_its_item() {
        let item = &apps(&["Slack"])[0];
        let app: App = serde_json::from_value(json!(item.id())).unwrap();
        assert_eq!(app, at("Slack"));
        assert_eq!(serde_json::to_value(&app).unwrap(), json!(item.id()));
        for other in ["settings:sound", "app:", "launcher"] {
            assert!(serde_json::from_value::<App>(json!(other)).is_err());
        }
    }

    /// Under another name, the hotkeys the user chose would be gone after an
    /// update.
    #[test]
    fn are_kept_under_the_names_they_always_were() {
        assert_eq!(SETTING, "appHotkeys");
        assert_eq!(
            Value::from(kept(&given(&[("Slack", S)]))),
            json!([{
                "path": "/Applications/Slack.app",
                "name": "Slack",
                "hotkey": { "key": 1, "control": false, "option": true, "shift": false, "command": false },
            }])
        );
    }

    #[test]
    fn are_read_back_as_they_were_kept() {
        let hotkeys = given(&[("Slack", S), ("メモ", T)]);
        assert_eq!(AppHotkeys::read(kept(&hotkeys)), hotkeys);
    }

    #[test]
    fn one_that_cannot_be_read_takes_no_other_with_it() {
        let mut broken = kept(&given(&[("Slack", S), ("Zoom", Z), ("メモ", T)]));
        broken[1] = json!({ "path": "/Applications/Zoom.app", "hotkey": "⌥ Z" });
        assert_eq!(
            AppHotkeys::read(broken),
            given(&[("Slack", S), ("メモ", T)])
        );
    }

    #[test]
    fn an_app_has_the_last_hotkey_it_was_given() {
        let mut hotkeys = given(&[("Slack", S), ("Zoom", Z)]);
        hotkeys.give(&at("Slack"), "Slack", T);
        assert_eq!(of(&hotkeys, "Slack"), Some(T));
        assert_eq!(kept(&hotkeys).len(), 2);
    }

    #[test]
    fn an_app_whose_hotkey_is_removed_has_none() {
        let mut hotkeys = given(&[("Slack", S), ("Zoom", Z)]);
        hotkeys.remove(&at("Slack"));
        assert_eq!(of(&hotkeys, "Slack"), None);
        assert_eq!(of(&hotkeys, "Zoom"), Some(Z));
    }

    /// As Xcode and its beta, which macOS knows by one identifier.
    #[test]
    fn apps_in_two_places_have_a_hotkey_each() {
        let hotkeys = given(&[("Xcode", S), ("Xcode-beta", T)]);
        assert_eq!(of(&hotkeys, "Xcode"), Some(S));
        assert_eq!(of(&hotkeys, "Xcode-beta"), Some(T));
    }

    #[test]
    fn every_app_is_there_with_nothing_typed_and_one_that_is_gone_while_it_has_a_hotkey() {
        let apps = apps(&["Finder", "Slack"]);
        let mut hotkeys = given(&[("Atom", Z), ("Slack", S)]);
        assert_eq!(named(&apps, &hotkeys, ""), ["Atom?", "Finder", "Slack"]);
        hotkeys.remove(&at("Atom"));
        assert_eq!(named(&apps, &hotkeys, ""), ["Finder", "Slack"]);
    }

    #[test]
    fn an_app_put_back_has_its_hotkey_again() {
        let hotkeys = given(&[("Zoom", Z)]);
        assert_eq!(named(&apps(&[]), &hotkeys, ""), ["Zoom?"]);
        let back = found(&apps(&["Zoom"]), &hotkeys, "");
        assert_eq!(back[0].icon.as_deref(), Some("icon://Zoom"));
        assert_eq!(back[0].hotkey, Some(Z));
    }

    /// The page selects it, for Return to choose its hotkey.
    #[test]
    fn the_app_with_the_closest_name_comes_first_whichever_has_a_hotkey() {
        let apps = apps(&["Photo Booth", "Photos", "Slack"]);
        let hotkeys = given(&[("Photo Booth", S)]);
        assert_eq!(named(&apps, &hotkeys, "photo"), ["Photos", "Photo Booth"]);
    }

    #[test]
    fn a_search_finds_an_app_that_is_gone() {
        let hotkeys = given(&[("メモ", T), ("Zoom", Z)]);
        assert_eq!(named(&apps(&["Slack"]), &hotkeys, "めも"), ["メモ?"]);
    }
}
