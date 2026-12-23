//! The hotkeys the user gave to apps: how they are kept, and which rows the
//! settings list for them. An app is told by its place alone, as two can share
//! an identifier, such as Xcode and its beta. No Tauri types.

// Nothing gives an app a hotkey yet.
#![cfg_attr(not(test), expect(dead_code))]

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::key::Hotkey;
use crate::search::{self, Searchable};

/// The setting they are kept under, all in one.
const SETTING: &str = "appHotkeys";

/// An app with the hotkey that opens it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppHotkey {
    /// Where the app is, as the list of apps has it.
    path: String,
    /// Its name when the hotkey was chosen, to call it by once it is gone.
    name: String,
    hotkey: Hotkey,
}

/// The hotkeys of apps. An app has one at most.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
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

    pub fn of(&self, path: &str) -> Option<Hotkey> {
        self.0
            .iter()
            .find(|app| app.path == path)
            .map(|app| app.hotkey)
    }

    /// Gives the app the hotkey, in the place of the one it had.
    pub fn give(&mut self, path: &str, name: &str, hotkey: Hotkey) {
        self.remove(path);
        self.0.push(AppHotkey {
            path: path.to_owned(),
            name: name.to_owned(),
            hotkey,
        });
    }

    pub fn remove(&mut self, path: &str) {
        self.0.retain(|app| app.path != path);
    }
}

/// A row of the settings.
#[derive(Debug)]
pub struct Row<'a, T> {
    /// Where the app is, or was.
    pub path: &'a str,
    pub app: Listed<'a, T>,
    pub hotkey: Option<Hotkey>,
}

#[derive(Debug)]
pub enum Listed<'a, T> {
    App(&'a T),
    /// It has a hotkey, and is not among the apps any more.
    Gone {
        name: &'a str,
        keys: Vec<String>,
    },
}

impl<T: Searchable> Searchable for Row<'_, T> {
    fn name(&self) -> &str {
        match &self.app {
            Listed::App(app) => app.name(),
            Listed::Gone { name, .. } => name,
        }
    }

    fn keys(&self) -> &[String] {
        match &self.app {
            Listed::App(app) => app.keys(),
            Listed::Gone { keys, .. } => keys,
        }
    }
}

/// A row for each of the `apps`, all there are, and for each that is gone and has
/// a hotkey. `place` gives where an app is.
pub fn rows<'a, T>(
    apps: &'a [T],
    hotkeys: &'a AppHotkeys,
    place: impl Fn(&'a T) -> &'a str,
) -> Vec<Row<'a, T>> {
    let mut rows: Vec<_> = apps
        .iter()
        .map(|app| Row {
            path: place(app),
            app: Listed::App(app),
            hotkey: hotkeys.of(place(app)),
        })
        .collect();
    let there: HashSet<_> = rows.iter().map(|row| row.path).collect();
    let gone = hotkeys
        .0
        .iter()
        .filter(|app| !there.contains(app.path.as_str()));
    rows.extend(gone.map(|app| Row {
        path: &app.path,
        app: Listed::Gone {
            name: &app.name,
            keys: vec![search::key(&app.name)],
        },
        hotkey: Some(app.hotkey),
    }));
    rows
}

/// The rows `query` finds, in the order of the launcher, given how much what is at
/// a path was used lately (`weight`). With nothing typed, those with a hotkey come
/// first, and the apps that are gone last among them.
pub fn found<'a, T: Searchable>(
    rows: &'a [Row<'a, T>],
    query: &str,
    weight: impl Fn(&str) -> f64,
) -> Vec<&'a Row<'a, T>> {
    let mut found = search::search([rows], query, |row| weight(row.path));
    if search::is_blank(query) {
        found.sort_by_key(|row| match (&row.app, row.hotkey) {
            (Listed::App(_), Some(_)) => 0,
            (Listed::Gone { .. }, _) => 1,
            (Listed::App(_), None) => 2,
        });
    }
    found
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

    struct App {
        path: String,
        name: String,
        keys: Vec<String>,
    }

    impl Searchable for App {
        fn name(&self) -> &str {
            &self.name
        }
        fn keys(&self) -> &[String] {
            &self.keys
        }
    }

    fn apps(names: &[&str]) -> Vec<App> {
        names
            .iter()
            .map(|name| App {
                path: at(name),
                name: (*name).to_owned(),
                keys: vec![search::key(name)],
            })
            .collect()
    }

    fn at(name: &str) -> String {
        format!("/Applications/{name}.app")
    }

    fn given(hotkeys: &[(&str, Hotkey)]) -> AppHotkeys {
        let mut given = AppHotkeys::default();
        for (name, hotkey) in hotkeys {
            given.give(&at(name), name, *hotkey);
        }
        given
    }

    /// The names of the rows, with a mark on those of apps that are gone.
    /// `used` are the apps used lately, the most used first.
    fn named(apps: &[App], hotkeys: &AppHotkeys, query: &str, used: &[&str]) -> Vec<String> {
        let weight = |path: &str| {
            used.iter()
                .rev()
                .position(|name| at(name) == path)
                .map_or(0.0, |place| place as f64 + 1.0)
        };
        let rows = rows(apps, hotkeys, |app| &app.path);
        found(&rows, query, weight)
            .iter()
            .map(|row| match &row.app {
                Listed::App(app) => app.name.clone(),
                Listed::Gone { name, .. } => format!("{name}?"),
            })
            .collect()
    }

    fn kept(hotkeys: &AppHotkeys) -> Vec<Value> {
        let text = serde_json::to_string(hotkeys).unwrap();
        serde_json::from_str(&text).unwrap()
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
        assert_eq!(hotkeys.of(&at("Slack")), Some(T));
        assert_eq!(kept(&hotkeys).len(), 2);
    }

    #[test]
    fn an_app_whose_hotkey_is_removed_has_none() {
        let mut hotkeys = given(&[("Slack", S), ("Zoom", Z)]);
        hotkeys.remove(&at("Slack"));
        assert_eq!(hotkeys.of(&at("Slack")), None);
        assert_eq!(hotkeys.of(&at("Zoom")), Some(Z));
    }

    /// As Xcode and its beta, which macOS knows by one identifier.
    #[test]
    fn apps_in_two_places_have_a_hotkey_each() {
        let hotkeys = given(&[("Xcode", S), ("Xcode-beta", T)]);
        assert_eq!(hotkeys.of(&at("Xcode")), Some(S));
        assert_eq!(hotkeys.of(&at("Xcode-beta")), Some(T));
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
        let back = apps(&["Zoom"]);
        let rows = rows(&back, &hotkeys, |app| &app.path);
        assert!(matches!(rows[0].app, Listed::App(_)));
        assert_eq!(rows[0].hotkey, Some(Z));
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
