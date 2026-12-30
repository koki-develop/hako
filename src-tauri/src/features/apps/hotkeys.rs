//! The hotkeys the user gave to apps: keeping them, what one does, and the rows of the
//! settings for them.

mod given;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use tauri::AppHandle;

use super::KIND;
use crate::base::hotkey::key::Hotkey;
use crate::base::hotkey::{self, OfItems};
use crate::base::items::Items;
use crate::base::opening;
use crate::support::preferences;
use given::{App, AppHotkeys, SETTING};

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
            opening::open_by_hotkey(app, PathBuf::from(opened.path()));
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
    let found = given::found(&listed.items, &hotkeys.lock(), &query);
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn tells_the_page_of_the_rows_by_the_names_it_knows() {
        let row = AppRow {
            id: App::at("/Applications/Slack.app"),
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
}
