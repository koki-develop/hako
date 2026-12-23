//! The settings of Hako: what the user can choose, as one piece of data, and
//! where each choice is kept. The page of the settings reads and changes them
//! here and keeps none of its own.

mod platform;

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::hotkey::{self, Action};
use crate::{autostart, windows};

/// The label `tauri.conf.json` gives the window of the settings.
const LABEL: &str = "settings";

/// How long the window waits for its page.
const PAGE_WAIT: Duration = Duration::from_secs(2);

/// Where Hako is developed.
const REPOSITORY: &str = "https://github.com/koki-develop/hako";

/// Everything the user can choose. A setting is added here and in [`Change`],
/// [`read`] and [`apply`].
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// What the hotkey of the launcher reads as. `hotkey.rs` changes and keeps
    /// it.
    launcher_hotkey: String,
    /// Whether macOS starts Hako at login. macOS keeps it.
    launch_at_login: bool,
}

/// What to change: the settings it names, and no other.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    launch_at_login: Option<bool>,
}

/// Where the settings are kept.
trait Kept {
    fn launcher_hotkey(&self) -> String;
    fn launches_at_login(&self) -> Result<bool, String>;
    fn set_launch_at_login(&self, on: bool) -> Result<(), String>;
}

impl Kept for AppHandle {
    fn launcher_hotkey(&self) -> String {
        hotkey::name(self, Action::Launcher)
    }

    fn launches_at_login(&self) -> Result<bool, String> {
        autostart::is_enabled(self).map_err(|error| error.to_string())
    }

    fn set_launch_at_login(&self, on: bool) -> Result<(), String> {
        autostart::set_enabled(self, on).map_err(|error| error.to_string())
    }
}

/// Opens the window of the settings, or brings it forward when it is open. This
/// is the one way in, whatever the user pressed.
pub fn open(app: &AppHandle) {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        windows::open(&handle, LABEL, PAGE_WAIT);
    });
    if let Err(error) = asked {
        log::error!("failed to open the settings: {error}");
    }
}

fn read(kept: &impl Kept) -> Result<Settings, String> {
    Ok(Settings {
        launcher_hotkey: kept.launcher_hotkey(),
        launch_at_login: kept
            .launches_at_login()
            .map_err(|error| format!("failed to read whether Hako starts at login: {error}"))?,
    })
}

fn apply(kept: &impl Kept, change: &Change) -> Result<(), String> {
    if let Some(on) = change.launch_at_login {
        kept.set_launch_at_login(on)
            .map_err(|error| format!("failed to change whether Hako starts at login: {error}"))?;
        log::info!("set Hako to start at login: {on}");
    }
    Ok(())
}

/// The settings as they are.
#[tauri::command]
pub fn read_settings(app: AppHandle) -> Result<Settings, String> {
    read(&app).inspect_err(|error| log::error!("{error}"))
}

/// Changes the settings the change names, and answers with all of them as they
/// are then.
#[tauri::command]
pub fn change_settings(app: AppHandle, change: Change) -> Result<Settings, String> {
    apply(&app, &change)
        .and_then(|()| read(&app))
        .inspect_err(|error| log::error!("{error}"))
}

/// Opens Hako's repository in the user's browser.
#[tauri::command]
pub fn open_repository() {
    match platform::browse(REPOSITORY) {
        Ok(()) => log::info!("opened Hako's repository"),
        Err(error) => log::error!("failed to open Hako's repository: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// Keeps the settings in memory, and what was set.
    #[derive(Default)]
    struct Memory {
        launch_at_login: RefCell<bool>,
        set: RefCell<Vec<bool>>,
        fails: bool,
    }

    impl Kept for Memory {
        fn launcher_hotkey(&self) -> String {
            "⌥ Space".to_owned()
        }

        fn launches_at_login(&self) -> Result<bool, String> {
            Ok(*self.launch_at_login.borrow())
        }

        fn set_launch_at_login(&self, on: bool) -> Result<(), String> {
            if self.fails {
                return Err("no room".to_owned());
            }
            *self.launch_at_login.borrow_mut() = on;
            self.set.borrow_mut().push(on);
            Ok(())
        }
    }

    fn change(json: &str) -> Change {
        serde_json::from_str(json).expect("a change the page sends")
    }

    #[test]
    fn gives_the_page_every_setting_by_the_name_it_knows() {
        let kept = Memory::default();
        let settings = read(&kept).expect("the settings");
        assert_eq!(
            serde_json::to_value(settings).expect("JSON"),
            serde_json::json!({ "launcherHotkey": "⌥ Space", "launchAtLogin": false })
        );
    }

    #[test]
    fn changes_the_setting_the_change_names() {
        let kept = Memory::default();
        apply(&kept, &change(r#"{"launchAtLogin": true}"#)).expect("changed");
        assert!(read(&kept).expect("the settings").launch_at_login);
        apply(&kept, &change(r#"{"launchAtLogin": false}"#)).expect("changed");
        assert!(!read(&kept).expect("the settings").launch_at_login);
    }

    #[test]
    fn leaves_the_settings_the_change_does_not_name() {
        let kept = Memory::default();
        apply(&kept, &change("{}")).expect("changed nothing");
        assert!(kept.set.borrow().is_empty());
    }

    #[test]
    fn refuses_a_change_to_a_setting_there_is_none_of() {
        assert!(serde_json::from_str::<Change>(r#"{"launchAtLogon": true}"#).is_err());
    }

    #[test]
    fn says_what_could_not_be_changed() {
        let kept = Memory {
            fails: true,
            ..Memory::default()
        };
        assert_eq!(
            apply(&kept, &change(r#"{"launchAtLogin": true}"#)),
            Err("failed to change whether Hako starts at login: no room".to_owned())
        );
    }
}
