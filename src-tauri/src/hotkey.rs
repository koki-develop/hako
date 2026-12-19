//! The global hotkeys. Every key Hako listens for system-wide is defined in
//! this file, so making them configurable has one place to start from.

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::launcher;

/// Option+Space shows the launcher, or hides it when it is showing.
fn toggle_launcher() -> Shortcut {
    Shortcut::new(Some(Modifiers::ALT), Code::Space)
}

/// Starts listening for the hotkeys. Fails when another app holds one of them.
pub fn register(app: &AppHandle) -> Result<(), tauri_plugin_global_shortcut::Error> {
    app.global_shortcut()
        .on_shortcut(toggle_launcher(), |app, _shortcut, event| {
            if let ShortcutState::Pressed = event.state {
                log::info!("Option+Space pressed");
                launcher::toggle(app);
            }
        })
}
