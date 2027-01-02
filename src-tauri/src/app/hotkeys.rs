//! What Hako does for each global hotkey, besides showing the launcher (`base/hotkey.rs`)
//! and opening an app (`features/apps/hotkeys.rs`).

use tauri::AppHandle;

use crate::app::commands;
use crate::base::hotkey::Action;
use crate::base::hotkey::key::{self, Hotkey};
#[cfg(feature = "claude-code")]
use crate::features::translation;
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
            first: Hotkey::SHIFT_COMMAND_V,
            item: Some(commands::id(commands::CLIPBOARD_HISTORY)),
            of_ai: false,
            pressed: Box::new(|app, _| {
                log::info!("the hotkey of the clipboard history was pressed");
                clipboard::screen::toggle(app);
            }),
        },
        Action {
            name: "emoji",
            setting: "emojiHotkey",
            first: Hotkey::CONTROL_COMMAND_SPACE,
            item: Some(commands::id(commands::EMOJI)),
            of_ai: false,
            pressed: Box::new(|app, _| {
                log::info!("the hotkey of the emoji was pressed");
                emoji::screen::toggle(app);
            }),
        },
        // Lists the windows to go to one, for as long as its modifiers are held.
        Action {
            name: switcher::HOTKEY,
            setting: "switcherHotkey",
            first: Hotkey::OPTION_TAB,
            item: Some(commands::id(commands::SWITCH_WINDOWS)),
            of_ai: false,
            pressed: Box::new(switcher::press),
        },
        #[cfg(feature = "claude-code")]
        Action {
            name: translation::card::HOTKEY,
            setting: "translateSelectionHotkey",
            first: Hotkey::COMMAND_J,
            item: Some(commands::id(commands::TRANSLATE_SELECTION)),
            of_ai: true,
            pressed: Box::new(|app, hotkey| {
                log::info!("the hotkey to translate a selection was pressed");
                translation::card::translate_selection(app, translation::card::By::Hotkey(hotkey));
            }),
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
    ]
}

/// Moves the window the user works in there.
fn moves(name: &'static str, setting: &'static str, key: u16, to: Place) -> Action {
    Action {
        name,
        setting,
        first: Hotkey::control_option(key),
        item: window_management::item(to),
        of_ai: false,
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

    fn in_every_build() -> Vec<Action> {
        let mut actions = all();
        actions.retain(|action| !action.of_ai);
        actions
    }

    #[cfg(feature = "claude-code")]
    #[test]
    fn the_hotkey_to_translate_a_selection_is_of_the_ai_features() {
        let of_ai: Vec<_> = all().into_iter().filter(|action| action.of_ai).collect();
        let [action] = &of_ai[..] else {
            panic!("there is one");
        };
        assert_eq!(
            (action.name, action.setting, action.item.as_deref()),
            (
                "translateSelection",
                "translateSelectionHotkey",
                Some("command:translate-selection")
            )
        );
        assert_eq!(action.first.name(|_| Some("j".to_owned())), "⌘ J");
        let listed = Commands::new().listed();
        let mut ids = listed.items.iter().map(|item| item.id());
        assert!(ids.any(|id| Some(id) == action.item.as_deref()));
    }

    /// Under another name, the hotkey the user chose would be gone after an update, and the
    /// page would not know it.
    #[test]
    fn a_hotkey_has_the_names_it_always_had() {
        let names: Vec<_> = in_every_build()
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
            ]
        );
    }

    /// Under an id the launcher does not list, the hotkey would show nowhere.
    #[test]
    fn a_hotkey_shows_on_the_item_that_does_the_same() {
        let listed: Vec<String> = [
            Commands::all().listed(),
            window_management::Actions::new().listed(),
        ]
        .iter()
        .flat_map(|listed| listed.items.iter().map(|item| item.id().to_owned()))
        .collect();
        let ids: Vec<_> = in_every_build()
            .into_iter()
            .map(|action| action.item)
            .collect();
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
            ]
        );
        for id in ids.into_iter().flatten() {
            assert!(listed.contains(&id), "{id}");
        }
    }

    #[test]
    fn the_first_hotkeys_are_those_the_design_has() {
        let first: Vec<_> = in_every_build()
            .iter()
            .map(|action| action.first.name(|_| Some("v".to_owned())))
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
    }
}
