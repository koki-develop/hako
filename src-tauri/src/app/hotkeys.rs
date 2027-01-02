//! What Hako does for each global hotkey, besides showing the launcher (`base/hotkey.rs`)
//! and opening an app (`features/apps/hotkeys.rs`).

use tauri::AppHandle;

use crate::app::{commands, log_file, settings, updates};
#[cfg(feature = "bots")]
use crate::base::ai;
use crate::base::hotkey::Action;
use crate::base::hotkey::key::{self, Hotkey};
use crate::base::launcher;
#[cfg(feature = "bots")]
use crate::features::bots;
use crate::features::window_management::{self, Place};
use crate::features::{clipboard, emoji, switcher};

/// Those that this macOS has what they need for.
pub fn all_there() -> Vec<Action> {
    let mut actions = all();
    actions.retain(|action| action.name != switcher::HOTKEY || switcher::is_there());
    actions
}

/// A new one is added here and in the `Action` of `src/shared/page/backend.ts`.
fn all() -> Vec<Action> {
    vec![
        Action {
            name: "clipboardHistory",
            setting: "clipboardHistoryHotkey",
            first: Some(Hotkey::SHIFT_COMMAND_V),
            item: Some(commands::id(commands::CLIPBOARD_HISTORY)),
            pressed: Box::new(|app, _| {
                log::info!("the hotkey of the clipboard history was pressed");
                clipboard::screen::toggle(app);
            }),
        },
        Action {
            name: "emoji",
            setting: "emojiHotkey",
            first: Some(Hotkey::CONTROL_COMMAND_SPACE),
            item: Some(commands::id(commands::EMOJI)),
            pressed: Box::new(|app, _| {
                log::info!("the hotkey of the emoji was pressed");
                emoji::screen::toggle(app);
            }),
        },
        // Lists the windows to go to one, for as long as its modifiers are held.
        Action {
            name: switcher::HOTKEY,
            setting: "switcherHotkey",
            first: Some(Hotkey::OPTION_TAB),
            item: Some(commands::id(commands::SWITCH_WINDOWS)),
            pressed: Box::new(switcher::press),
        },
        moves("leftHalf", "leftHalfHotkey", key::LEFT, Place::LeftHalf),
        moves("rightHalf", "rightHalfHotkey", key::RIGHT, Place::RightHalf),
        moves("topHalf", "topHalfHotkey", key::UP, Place::TopHalf),
        moves(
            "bottomHalf",
            "bottomHalfHotkey",
            key::DOWN,
            Place::BottomHalf,
        ),
        moves(
            "maximized",
            "maximizedHotkey",
            key::RETURN,
            Place::Maximized,
        ),
        #[cfg(feature = "bots")]
        does("bots", "botsHotkey", commands::id(commands::BOTS), |app| {
            if ai::is_on(app) {
                bots::screen::open(app);
            } else {
                ai::ask(app, bots::screen::open);
            }
        }),
        does(
            "settings",
            "settingsHotkey",
            commands::id(commands::SETTINGS),
            settings::open,
        ),
        does(
            "log",
            "logHotkey",
            commands::id(commands::LOG),
            log_file::show_file_by_hotkey,
        ),
        does(
            "restart",
            "restartHotkey",
            commands::id(commands::RESTART),
            |app| {
                launcher::hide(app);
                updates::restart(app);
            },
        ),
        does(
            "checkForUpdates",
            "checkForUpdatesHotkey",
            updates::ask_id(),
            updates::ask_by_hotkey,
        ),
    ]
}

/// Does the same as the item of the launcher with the id, also while the launcher does not show.
/// It has no hotkey until the user gives it one.
fn does(name: &'static str, setting: &'static str, item: String, does: fn(&AppHandle)) -> Action {
    Action {
        name,
        setting,
        first: None,
        item: Some(item),
        pressed: Box::new(move |app, _| {
            log::info!("the hotkey of {name} was pressed");
            does(app);
        }),
    }
}

/// Moves the window the user works in there.
fn moves(name: &'static str, setting: &'static str, key: u16, to: Place) -> Action {
    Action {
        name,
        setting,
        first: Some(Hotkey::control_option(key)),
        item: window_management::item(to),
        pressed: Box::new(move |app: &AppHandle, _| {
            log::info!("the hotkey to move a window was pressed: {to:?}");
            window_management::move_by_hotkey(app, to);
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::commands::Commands;
    use crate::base::items::Source;

    /// Under another name, the hotkey the user chose would be gone after an update, and the
    /// page would not know it.
    #[test]
    fn a_hotkey_has_the_names_it_always_had() {
        let names: Vec<_> = all()
            .iter()
            .map(|action| (action.name, action.setting))
            .collect();
        assert_eq!(
            names,
            [
                ("clipboardHistory", "clipboardHistoryHotkey"),
                ("emoji", "emojiHotkey"),
                ("switcher", "switcherHotkey"),
                ("leftHalf", "leftHalfHotkey"),
                ("rightHalf", "rightHalfHotkey"),
                ("topHalf", "topHalfHotkey"),
                ("bottomHalf", "bottomHalfHotkey"),
                ("maximized", "maximizedHotkey"),
                #[cfg(feature = "bots")]
                ("bots", "botsHotkey"),
                ("settings", "settingsHotkey"),
                ("log", "logHotkey"),
                ("restart", "restartHotkey"),
                ("checkForUpdates", "checkForUpdatesHotkey"),
            ]
        );
    }

    /// Under an id the launcher does not list, the hotkey would show nowhere.
    #[test]
    fn a_hotkey_shows_on_the_item_that_does_the_same() {
        let listed: Vec<String> = [
            Commands::new().listed(),
            Commands::all().listed(),
            window_management::Actions::new().listed(),
        ]
        .iter()
        .flat_map(|listed| listed.items.iter().map(|item| item.id().to_owned()))
        .collect();
        let ids: Vec<_> = all().into_iter().map(|action| action.item).collect();
        assert_eq!(
            ids.iter().map(Option::as_deref).collect::<Vec<_>>(),
            [
                Some("command:clipboard-history"),
                Some("command:emoji"),
                Some("command:switch-windows"),
                Some("window:leftHalf"),
                Some("window:rightHalf"),
                Some("window:topHalf"),
                Some("window:bottomHalf"),
                Some("window:maximized"),
                #[cfg(feature = "bots")]
                Some("command:bots"),
                Some("command:settings"),
                Some("command:log"),
                Some("command:restart"),
                Some("update:ask"),
            ]
        );
        for id in ids.iter().flatten() {
            // It is listed when it can be done, as `offers.rs` checks.
            assert!(listed.contains(id) || *id == updates::ask_id(), "{id}");
        }
        for id in listed {
            assert!(ids.contains(&Some(id.clone())), "{id} can have no hotkey");
        }
    }

    #[test]
    fn the_first_hotkeys_are_those_the_design_has() {
        let first: Vec<_> = all()
            .iter()
            .filter_map(|action| action.first)
            .map(|first| first.name(|_| Some("v".to_owned())))
            .collect();
        assert_eq!(
            first,
            [
                "⇧ ⌘ V",
                "⌃ ⌘ Space",
                "⌥ ⇥",
                "⌃ ⌥ ←",
                "⌃ ⌥ →",
                "⌃ ⌥ ↑",
                "⌃ ⌥ ↓",
                "⌃ ⌥ ↩"
            ]
        );
        // Those of Hako itself take no keys from the other apps until the user gives them some.
        let without: Vec<_> = all()
            .iter()
            .filter(|action| action.first.is_none())
            .map(|action| action.name)
            .collect();
        assert_eq!(
            without,
            [
                #[cfg(feature = "bots")]
                "bots",
                "settings",
                "log",
                "restart",
                "checkForUpdates"
            ]
        );
    }
}
