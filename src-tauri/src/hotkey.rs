//! The global hotkeys, each of which does an [`Action`], and choosing another
//! by pressing it, which any page can ask for.

mod key;
mod listener;
mod platform;

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::async_runtime::{Sender, channel};
use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

use crate::{launcher, permissions, preferences, welcome};
use key::Hotkey;
use listener::{End, Heard, Listener};
use platform::{ThisMac, Told};

/// What a hotkey does. A new one is added here, in [`Action::ALL`] and in the
/// `Action` of `src/backend.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// Shows the launcher, or hides it when it is showing.
    Launcher,
}

impl Action {
    const ALL: [Action; 1] = [Action::Launcher];

    /// The name its hotkey is kept under.
    fn setting(self) -> &'static str {
        match self {
            Action::Launcher => "launcherHotkey",
        }
    }

    fn default_hotkey(self) -> Hotkey {
        match self {
            Action::Launcher => Hotkey::OPTION_SPACE,
        }
    }

    fn run(self, app: &AppHandle) {
        match self {
            Action::Launcher => {
                log::info!("the hotkey of the launcher was pressed");
                if !welcome::hotkey_pressed(app) {
                    launcher::toggle(app, launcher::Screen::Items);
                }
            }
        }
    }
}

struct Asked {
    action: Action,
    /// Gets what the hotkey reads as once choosing ended.
    answer: Sender<String>,
}

pub struct State {
    listener: Mutex<Listener<ThisMac, Asked>>,
}

impl State {
    pub fn new() -> State {
        State {
            listener: Mutex::new(Listener::new(ThisMac)),
        }
    }
}

/// Gets the hotkeys ready, for the user to see and choose. They do nothing until
/// [`listen`], or until the user has chosen one.
pub fn start(app: &AppHandle) -> Result<(), String> {
    for action in Action::ALL {
        let hotkey = preferences::read(action.setting()).unwrap_or(action.default_hotkey());
        listener(app).keep(action, hotkey);
    }
    let handle = app.clone();
    platform::start(move |told| hear(&handle, told))
}

/// Starts listening for the hotkeys, or goes on when it did.
pub fn listen(app: &AppHandle) {
    let registered = listener(app).listen();
    match registered {
        Ok(0) => {}
        Ok(_) => log::info!("registered the global hotkeys"),
        Err(error) => log::error!("failed to register the global hotkeys: {error}"),
    }
}

/// What the hotkey of each action reads as. On the main thread.
pub fn names(app: &AppHandle) -> BTreeMap<Action, String> {
    Action::ALL.map(|action| (action, name(app, action))).into()
}

/// On the main thread.
fn name(app: &AppHandle, action: Action) -> String {
    let hotkey = listener(app).hotkey(action);
    hotkey
        .unwrap_or(action.default_hotkey())
        .name(platform::printed)
}

/// Has the next key the user presses in the window become the hotkey of the
/// action, and answers with what the hotkey reads as once that ended, changed or
/// not.
#[tauri::command]
pub async fn choose_hotkey(window: WebviewWindow, action: Action) -> Result<String, String> {
    let app = window.app_handle().clone();
    let (answer, mut answered) = channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        stop(&handle);
        let asked = Asked { action, answer };
        // It may have lost the keyboard since it asked, and nothing would stop
        // it then.
        if !window.is_focused().unwrap_or(false) {
            self::answer(&handle, asked, End::Unchanged);
            return;
        }
        let started = listener(&handle).choose(action, asked);
        if let Err(error) = started {
            log::error!("failed to start choosing a hotkey: {error}");
        }
    })
    .map_err(|error| error.to_string())?;
    answered
        .recv()
        .await
        .ok_or_else(|| "no hotkey could be chosen".to_owned())
}

/// Leaves the hotkey as it is when one is being chosen.
#[tauri::command]
pub fn stop_choosing_hotkey(app: AppHandle) {
    stop(&app);
}

/// A window that loses the keyboard hears no more keys. The steps to a permission
/// never have it, and may close while a hotkey is chosen in another window.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == permissions::steps::WINDOW_LABEL {
        return;
    }
    if matches!(event, WindowEvent::Focused(false) | WindowEvent::Destroyed) {
        stop(window.app_handle());
    }
}

fn stop(app: &AppHandle) {
    let ended = listener(app).stop();
    if let Some((asked, end)) = ended {
        answer(app, asked, end);
    }
}

/// Returns whether no one else is to have the key.
fn hear(app: &AppHandle, told: Told) -> bool {
    // The lock is let go before anything is done.
    let heard = {
        let mut listener = listener(app);
        match told {
            Told::HotkeyPressed(id) => listener.hotkey_pressed(id),
            Told::KeyPressed { keys, repeated } => listener.key_pressed(keys, repeated),
            Told::HotkeyReleased(id) => {
                listener.hotkey_released(id);
                return true;
            }
            Told::KeyReleased(key) => return listener.key_released(key),
            Told::ModifiersReleased => {
                listener.modifiers_released();
                // The page counts what is held too.
                return false;
            }
        }
    };
    let Heard { kept, act, ended } = heard;
    if let Some((asked, end)) = ended {
        answer(app, asked, end);
    }
    if let Some(action) = act {
        action.run(app);
    }
    kept
}

fn answer(app: &AppHandle, asked: Asked, end: End) {
    let Asked { action, answer } = asked;
    if let End::Changed(hotkey) = end {
        match preferences::write(action.setting(), &hotkey) {
            Ok(()) => log::info!("changed the hotkey: {}", action.setting()),
            Err(error) => log::error!("failed to keep the hotkey that was chosen: {error}"),
        }
    }
    // A page that is gone waits for no answer.
    let _ = answer.try_send(name(app, action));
}

fn listener(app: &AppHandle) -> MutexGuard<'_, Listener<ThisMac, Asked>> {
    app.state::<State>()
        .inner()
        .listener
        .lock()
        .expect("the hotkeys never get poisoned")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Under another name, the hotkey the user chose would be gone after an
    /// update.
    #[test]
    fn a_hotkey_is_kept_under_the_name_it_always_was() {
        assert_eq!(Action::Launcher.setting(), "launcherHotkey");
    }
}
