//! The settings of Hako: what the user can choose, as one piece of data, and
//! where each choice is kept. The page of the settings reads and changes them
//! here and keeps none of its own.

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::app::autostart::{self, Status};
use crate::base::ai;
use crate::base::hotkey;
use crate::base::windows;
use crate::features::clipboard::period::{self, Period};
use crate::features::emoji::tone::{self, Tone};
#[cfg(feature = "claude-code")]
use crate::features::translation::model::{self, Model};
use crate::support::system;

/// The label `tauri.conf.json` gives the window of the settings.
const LABEL: &str = "settings";

/// Where Hako is developed.
const REPOSITORY: &str = "https://github.com/koki-develop/hako";

/// Everything the user can choose. A setting is added here and in [`read`], and in
/// [`Change`] and [`apply`] unless a command of its own changes it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `hotkey.rs` changes and keeps them.
    hotkeys: hotkey::Names,
    /// Whether macOS starts Hako at login. macOS keeps it.
    launch_at_login: bool,
    /// Whether the AI features are on, and nothing when this Hako has none. `ai.rs` changes
    /// it.
    ai_features: Option<bool>,
    /// How long the clipboard history is kept. `clipboard/screen.rs` changes it.
    keep_clips_for: Period,
    /// The color of the skin of the emoji that have one.
    emoji_tone: Tone,
    /// The model that translates.
    #[cfg(feature = "claude-code")]
    translation_model: Model,
}

/// What to change: the settings it names, and no other.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    launch_at_login: Option<bool>,
    emoji_tone: Option<Tone>,
    #[cfg(feature = "claude-code")]
    translation_model: Option<Model>,
}

/// Where the settings are kept.
trait Kept {
    fn hotkeys(&self) -> hotkey::Names;
    fn launches_at_login(&self) -> bool;
    fn has_ai_on(&self) -> Option<bool>;
    fn keeps_clips_for(&self) -> Period;
    fn emoji_tone(&self) -> Tone;
    fn set_emoji_tone(&self, tone: Tone) -> Result<(), String>;
    #[cfg(feature = "claude-code")]
    fn translation_model(&self) -> Model;
    #[cfg(feature = "claude-code")]
    fn set_translation_model(&self, model: Model) -> Result<(), String>;
    /// Gives what macOS says of it then, which may not be what was asked.
    fn set_launch_at_login(&self, on: bool) -> Result<Status, String>;
}

impl Kept for AppHandle {
    fn hotkeys(&self) -> hotkey::Names {
        hotkey::names(self)
    }

    fn launches_at_login(&self) -> bool {
        autostart::is_enabled()
    }

    fn has_ai_on(&self) -> Option<bool> {
        ai::chosen(self)
    }

    fn keeps_clips_for(&self) -> Period {
        period::read()
    }

    fn emoji_tone(&self) -> Tone {
        tone::read()
    }

    fn set_emoji_tone(&self, tone: Tone) -> Result<(), String> {
        tone::write(tone)
    }

    #[cfg(feature = "claude-code")]
    fn translation_model(&self) -> Model {
        model::read()
    }

    #[cfg(feature = "claude-code")]
    fn set_translation_model(&self, model: Model) -> Result<(), String> {
        model::write(model)
    }

    fn set_launch_at_login(&self, on: bool) -> Result<Status, String> {
        autostart::set_enabled(self, on)
    }
}

/// Opens the window of the settings, or brings it forward when it is open. This
/// is the one way in, whatever the user pressed.
pub fn open(app: &AppHandle) {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        windows::open(&handle, LABEL);
    });
    if let Err(error) = asked {
        log::error!("failed to open the settings: {error}");
    }
}

fn read(kept: &impl Kept) -> Settings {
    Settings {
        hotkeys: kept.hotkeys(),
        launch_at_login: kept.launches_at_login(),
        ai_features: kept.has_ai_on(),
        keep_clips_for: kept.keeps_clips_for(),
        emoji_tone: kept.emoji_tone(),
        #[cfg(feature = "claude-code")]
        translation_model: kept.translation_model(),
    }
}

fn apply(kept: &impl Kept, change: &Change) -> Result<(), String> {
    if let Some(on) = change.launch_at_login {
        let status = kept
            .set_launch_at_login(on)
            .map_err(|error| format!("failed to change whether Hako starts at login: {error}"))?;
        log::info!("set Hako to start at login: {on}, and macOS has it {status:?}");
    }
    if let Some(tone) = change.emoji_tone {
        kept.set_emoji_tone(tone)
            .map_err(|error| format!("failed to change the skin tone of the emoji: {error}"))?;
        log::info!("set the skin tone of the emoji");
    }
    #[cfg(feature = "claude-code")]
    if let Some(model) = change.translation_model {
        kept.set_translation_model(model)
            .map_err(|error| format!("failed to change the model that translates: {error}"))?;
        log::info!("set the model that translates: {model:?}");
    }
    Ok(())
}

/// The settings as they are.
#[tauri::command]
pub fn read_settings(app: AppHandle) -> Settings {
    read(&app)
}

/// Changes the settings the change names, and answers with all of them as they
/// are then.
#[tauri::command]
pub fn change_settings(app: AppHandle, change: Change) -> Result<Settings, String> {
    apply(&app, &change)
        .map(|()| read(&app))
        .inspect_err(|error| log::error!("{error}"))
}

/// Opens Hako's repository in the user's browser.
#[tauri::command]
pub fn open_repository() {
    match system::open_address(REPOSITORY) {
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
        emoji_tone: RefCell<Tone>,
        #[cfg(feature = "claude-code")]
        translation_model: RefCell<Model>,
        fails: bool,
    }

    impl Kept for Memory {
        fn hotkeys(&self) -> hotkey::Names {
            [
                ("launcher".into(), Some("⌥ Space".to_owned())),
                ("clipboardHistory".into(), None),
            ]
            .into()
        }

        fn launches_at_login(&self) -> bool {
            *self.launch_at_login.borrow()
        }

        fn has_ai_on(&self) -> Option<bool> {
            Some(true)
        }

        fn keeps_clips_for(&self) -> Period {
            Period::ThreeMonths
        }

        fn emoji_tone(&self) -> Tone {
            *self.emoji_tone.borrow()
        }

        fn set_emoji_tone(&self, tone: Tone) -> Result<(), String> {
            *self.emoji_tone.borrow_mut() = tone;
            Ok(())
        }

        #[cfg(feature = "claude-code")]
        fn translation_model(&self) -> Model {
            *self.translation_model.borrow()
        }

        #[cfg(feature = "claude-code")]
        fn set_translation_model(&self, model: Model) -> Result<(), String> {
            *self.translation_model.borrow_mut() = model;
            Ok(())
        }

        fn set_launch_at_login(&self, on: bool) -> Result<Status, String> {
            if self.fails {
                return Err("no room".to_owned());
            }
            *self.launch_at_login.borrow_mut() = on;
            self.set.borrow_mut().push(on);
            Ok(if on { Status::On } else { Status::Off })
        }
    }

    fn change(json: &str) -> Change {
        serde_json::from_str(json).expect("a change the page sends")
    }

    #[test]
    fn gives_the_page_every_setting_by_the_name_it_knows() {
        let kept = Memory::default();
        let settings = read(&kept);
        let mut named = serde_json::json!({
            "hotkeys": { "launcher": "⌥ Space", "clipboardHistory": null },
            "launchAtLogin": false,
            "aiFeatures": true,
            "keepClipsFor": "threeMonths",
            "emojiTone": "none",
        });
        if cfg!(feature = "claude-code") {
            named["translationModel"] = "sonnet".into();
        }
        assert_eq!(serde_json::to_value(settings).expect("JSON"), named);
    }

    #[test]
    fn changes_the_setting_the_change_names() {
        let kept = Memory::default();
        apply(&kept, &change(r#"{"launchAtLogin": true}"#)).expect("changed");
        assert!(read(&kept).launch_at_login);
        apply(&kept, &change(r#"{"launchAtLogin": false}"#)).expect("changed");
        assert!(!read(&kept).launch_at_login);
        apply(&kept, &change(r#"{"emojiTone": "mediumLight"}"#)).expect("changed");
        assert_eq!(read(&kept).emoji_tone, Tone::MediumLight);
    }

    #[cfg(feature = "claude-code")]
    #[test]
    fn changes_the_model_that_translates() {
        let kept = Memory::default();
        apply(&kept, &change(r#"{"translationModel": "opus"}"#)).expect("changed");
        assert_eq!(read(&kept).translation_model, Model::Opus);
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
