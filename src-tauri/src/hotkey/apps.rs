//! The hotkeys the user gave to apps: how they are kept, and which rows the
//! settings list for them. An app is told by its place alone, as two can share
//! an identifier, such as Xcode and its beta. No Tauri types.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::key::Hotkey;
use crate::apps::KIND;
use crate::items::{self, Item};
use crate::search::{self, Searchable};

/// The setting they are kept under, all in one.
pub const SETTING: &str = "appHotkeys";

/// An app a hotkey opens. The page knows it by the id the launcher lists it with.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct App {
    /// Where the app is, as the list of apps has it.
    path: String,
}

impl App {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn id(&self) -> String {
        items::id(KIND, &self.path)
    }
}

impl TryFrom<String> for App {
    type Error = String;

    fn try_from(id: String) -> Result<App, String> {
        match items::parse(&id)? {
            (KIND, path) => Ok(App {
                path: path.to_owned(),
            }),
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
pub struct AppHotkeys(Vec<AppHotkey>);

impl AppHotkeys {
    /// Reads each by itself, so that one that cannot be read takes no other with
    /// it.
    pub fn read(kept: Vec<Value>) -> AppHotkeys {
        let read = kept.into_iter().filter_map(|one| {
            AppHotkey::deserialize(one)
                .inspect_err(|error| log::error!("failed to read a hotkey in {SETTING}: {error}"))
                .ok()
        });
        AppHotkeys(read.collect())
    }

    pub fn each(&self) -> impl Iterator<Item = (App, Hotkey)> {
        self.0.iter().map(|kept| {
            let app = App {
                path: kept.path.clone(),
            };
            (app, kept.hotkey)
        })
    }

    /// What the app was called when it was given its hotkey, if it has one.
    pub fn name(&self, app: &App) -> Option<&str> {
        self.kept(&app.path).map(|kept| kept.name.as_str())
    }

    /// Gives the app the hotkey, in the place of the one it had.
    pub fn give(&mut self, app: &App, name: &str, hotkey: Hotkey) {
        self.remove(app);
        self.0.push(AppHotkey {
            path: app.path.clone(),
            name: name.to_owned(),
            hotkey,
        });
    }

    pub fn remove(&mut self, app: &App) {
        self.0.retain(|kept| kept.path != app.path);
    }

    fn kept(&self, path: &str) -> Option<&AppHotkey> {
        self.0.iter().find(|kept| kept.path == path)
    }
}

/// A row of the settings: an app, or one that has a hotkey and is not among the
/// apps any more.
#[derive(Clone, Debug)]
pub struct Row {
    pub app: App,
    pub name: String,
    keys: Vec<String>,
    /// The address of its icon. An app that is gone has none.
    pub icon: Option<String>,
    pub hotkey: Option<Hotkey>,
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
/// and have a hotkey. They come in the order of the launcher, given how much the
/// item with an id was used lately (`weight`). With nothing typed, those with a
/// hotkey come first, and the apps that are gone last among them.
pub fn found(
    apps: &[Item],
    hotkeys: &AppHotkeys,
    query: &str,
    weight: impl Fn(&str) -> f64,
) -> Vec<Row> {
    let rows = rows(apps, hotkeys);
    let mut found = search::search([&rows], query, |row| weight(&row.app.id()));
    if search::is_blank(query) {
        found.sort_by_key(|row| match (&row.icon, row.hotkey) {
            (Some(_), Some(_)) => 0,
            (None, _) => 1,
            (Some(_), None) => 2,
        });
    }
    found.into_iter().cloned().collect()
}

fn rows(apps: &[Item], hotkeys: &AppHotkeys) -> Vec<Row> {
    let there: HashSet<_> = apps.iter().map(Item::key).collect();
    let gone = hotkeys
        .0
        .iter()
        .filter(|kept| !there.contains(kept.path.as_str()));
    let listed = apps.iter().map(|app| Row {
        app: App {
            path: app.key().to_owned(),
        },
        name: app.name().to_owned(),
        keys: app.keys().to_vec(),
        icon: Some(app.icon().to_owned()),
        hotkey: hotkeys.kept(app.key()).map(|kept| kept.hotkey),
    });
    listed
        .chain(gone.map(|kept| Row {
            app: App {
                path: kept.path.clone(),
            },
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
        App {
            path: format!("/Applications/{name}.app"),
        }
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
    /// `used` are the apps used lately, the most used first.
    fn named(apps: &[Item], hotkeys: &AppHotkeys, query: &str, used: &[&str]) -> Vec<String> {
        let weight = |id: &str| {
            used.iter()
                .rev()
                .position(|name| at(name).id() == id)
                .map_or(0.0, |place| place as f64 + 1.0)
        };
        found(apps, hotkeys, query, weight)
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
    fn apps_with_a_hotkey_come_first_and_each_group_as_in_the_launcher() {
        let apps = apps(&["Finder", "Mail", "Safari", "Slack", "Zoom"]);
        let hotkeys = given(&[("Zoom", Z), ("Slack", S)]);
        assert_eq!(
            named(&apps, &hotkeys, "", &["Safari", "Slack"]),
            ["Slack", "Zoom", "Safari", "Finder", "Mail"]
        );
    }

    #[test]
    fn an_app_that_is_gone_comes_after_the_others_with_a_hotkey() {
        let apps = apps(&["Finder", "Slack"]);
        let hotkeys = given(&[("Atom", Z), ("Slack", S)]);
        assert_eq!(
            named(&apps, &hotkeys, "", &["Atom"]),
            ["Slack", "Atom?", "Finder"]
        );
    }

    #[test]
    fn an_app_put_back_has_its_hotkey_again() {
        let hotkeys = given(&[("Zoom", Z)]);
        assert_eq!(named(&apps(&[]), &hotkeys, "", &[]), ["Zoom?"]);
        let back = found(&apps(&["Zoom"]), &hotkeys, "", |_| 0.0);
        assert_eq!(back[0].icon.as_deref(), Some("icon://Zoom"));
        assert_eq!(back[0].hotkey, Some(Z));
    }

    /// Return takes the first row, which is to be the one the launcher opens.
    #[test]
    fn a_search_lists_what_the_launcher_would_whichever_has_a_hotkey() {
        let apps = apps(&["Photo Booth", "Photos", "Slack"]);
        let hotkeys = given(&[("Photo Booth", S)]);
        assert_eq!(
            named(&apps, &hotkeys, "photo", &[]),
            ["Photos", "Photo Booth"]
        );
    }

    #[test]
    fn a_search_finds_an_app_that_is_gone() {
        let hotkeys = given(&[("メモ", T), ("Zoom", Z)]);
        assert_eq!(named(&apps(&["Slack"]), &hotkeys, "めも", &[]), ["メモ?"]);
    }
}
