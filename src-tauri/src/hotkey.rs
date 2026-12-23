//! The global hotkeys, each of which does an [`Action`], and choosing another
//! by pressing it, which any page can ask for.

mod key;
mod listener;
mod platform;

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::async_runtime::{Sender, channel};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

use crate::{clipboard, keyboard, launcher, permissions, preferences, welcome};
use key::Hotkey;
use listener::{End, Heard, Kept, Listener, Purpose};
use platform::{ThisMac, Told};

/// What a hotkey does. A new one is added here, in [`Action::ALL`] and in the
/// `Action` of `src/backend.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// Shows the launcher, or hides it when it is showing.
    Launcher,
    /// The same, with the clipboard history.
    ClipboardHistory,
}

impl Action {
    const ALL: [Action; 2] = [Action::Launcher, Action::ClipboardHistory];

    /// The name its hotkey is kept under.
    fn setting(self) -> &'static str {
        match self {
            Action::Launcher => "launcherHotkey",
            Action::ClipboardHistory => "clipboardHistoryHotkey",
        }
    }

    fn default_hotkey(self) -> Hotkey {
        match self {
            Action::Launcher => Hotkey::OPTION_SPACE,
            Action::ClipboardHistory => Hotkey::SHIFT_COMMAND_V,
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
            Action::ClipboardHistory => {
                log::info!("the hotkey of the clipboard history was pressed");
                clipboard::screen::toggle(app);
            }
        }
    }
}

impl Purpose for Action {
    /// Without the one of the launcher, Hako could only be opened by its icon.
    fn always_has_one(&self) -> bool {
        match self {
            Action::Launcher => true,
            Action::ClipboardHistory => false,
        }
    }
}

/// What the hotkey of each action reads as, or nothing for one without.
pub type Names = BTreeMap<Action, Option<String>>;

/// Keys pressed to become a hotkey that another action has.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InUse {
    hotkey: String,
    by: Action,
    /// Whether it can be taken from that action ([`replace_hotkey`]).
    replaceable: bool,
}

#[derive(Clone)]
struct Asked {
    action: Action,
    in_use: Channel<InUse>,
    /// Gets the hotkeys once choosing ended.
    answer: Sender<Names>,
}

pub struct State {
    listener: Mutex<Listener<ThisMac, Action, Asked>>,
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
    let kept = Action::ALL.map(|action| {
        let kept = preferences::read(action.setting())
            .map_or(Kept::First(action.default_hotkey()), Kept::Chosen);
        (action, kept)
    });
    let without = listener(app).start(kept);
    // What was the first hotkey of an action does not become it later, when the
    // other action has let go of it.
    keep(app, &without);
    let handle = app.clone();
    platform::start(move |told| hear(&handle, told))
}

/// Starts listening for the hotkeys, or goes on when it did.
pub fn listen(app: &AppHandle) {
    listen_for(app, |_| true);
}

/// The same for the one of the launcher alone.
pub fn listen_for_the_launcher(app: &AppHandle) {
    listen_for(app, |action| *action == Action::Launcher);
}

fn listen_for(app: &AppHandle, wanted: impl Fn(&Action) -> bool) {
    let came = listener(app).listen(wanted);
    if came.iter().any(|(_, registered)| registered.is_ok()) {
        log::info!("registered the global hotkeys");
    }
    for (action, registered) in came {
        if let Err(error) = registered {
            log::error!("failed to register {}: {error}", action.setting());
        }
    }
}

/// On the main thread.
pub fn names(app: &AppHandle) -> Names {
    let listener = listener(app);
    Action::ALL
        .map(|action| (action, listener.hotkey(&action).map(name)))
        .into()
}

/// On the main thread.
fn name(hotkey: Hotkey) -> String {
    hotkey.name(keyboard::printed)
}

/// Has the next key the user presses in the window become the hotkey of the
/// action, and answers with all of them once that ended, changed or not. One
/// that another action has is told of `in_use`, and the next is waited for.
#[tauri::command]
pub async fn choose_hotkey(
    window: WebviewWindow,
    action: Action,
    in_use: Channel<InUse>,
) -> Result<Names, String> {
    let app = window.app_handle().clone();
    let (answer, mut answered) = channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        stop(&handle);
        let asked = Asked {
            action,
            in_use,
            answer,
        };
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

/// Has the keys that were in use become the hotkey that is being chosen, and
/// leaves the action that had them without one.
#[tauri::command]
pub fn replace_hotkey(app: AppHandle) {
    let ended = listener(&app).replace();
    ended_with(&app, ended);
}

/// Leaves the action whose hotkey is being chosen without one.
#[tauri::command]
pub fn remove_hotkey(app: AppHandle) {
    let ended = listener(&app).remove();
    ended_with(&app, ended);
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
    ended_with(app, ended);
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
    let Heard {
        kept,
        act,
        ended,
        in_use,
    } = heard;
    if let Some((asked, listener::InUse { hotkey, by })) = in_use {
        // A page that is gone is told nothing.
        let _ = asked.in_use.send(InUse {
            hotkey: name(hotkey),
            by,
            replaceable: !by.always_has_one(),
        });
    }
    ended_with(app, ended);
    if let Some(action) = act {
        action.run(app);
    }
    kept
}

fn ended_with(app: &AppHandle, ended: Option<(Asked, End<Action>)>) {
    if let Some((asked, end)) = ended {
        answer(app, asked, end);
    }
}

fn answer(app: &AppHandle, asked: Asked, end: End<Action>) {
    keep(app, &end.to_keep(&asked.action));
    // A page that is gone waits for no answer.
    let _ = asked.answer.try_send(names(app));
}

/// Keeps the hotkeys of the actions as they are now, also when one has none.
fn keep(app: &AppHandle, actions: &[Action]) {
    for action in actions {
        let hotkey = listener(app).hotkey(action);
        match preferences::write(action.setting(), &hotkey) {
            Ok(()) => log::info!("kept what the hotkey is now: {}", action.setting()),
            Err(error) => log::error!("failed to keep the hotkey that was chosen: {error}"),
        }
    }
}

fn listener(app: &AppHandle) -> MutexGuard<'_, Listener<ThisMac, Action, Asked>> {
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
        assert_eq!(
            Action::ALL.map(Action::setting),
            ["launcherHotkey", "clipboardHistoryHotkey"]
        );
    }

    #[test]
    fn tells_the_page_what_has_the_keys_by_the_names_it_knows() {
        let told = Action::ALL.map(|by| InUse {
            hotkey: "⌥ Space".to_owned(),
            by,
            replaceable: !by.always_has_one(),
        });
        assert_eq!(
            serde_json::to_value(told).expect("JSON"),
            serde_json::json!([
                { "hotkey": "⌥ Space", "by": "launcher", "replaceable": false },
                { "hotkey": "⌥ Space", "by": "clipboardHistory", "replaceable": true },
            ])
        );
    }

    /// `null` is what the user chose, and no setting is what nobody did.
    #[test]
    fn having_no_hotkey_is_kept_and_read_back_as_a_choice() {
        let none: Option<Hotkey> = None;
        let kept = serde_json::to_string(&none).expect("JSON");
        let read: Option<Hotkey> = serde_json::from_str(&kept).expect("read");
        assert_eq!(read, None);
        assert_eq!(kept, "null");
        // As an earlier Hako kept one.
        let read: Option<Hotkey> =
            serde_json::from_str(r#"{"key":49,"option":true}"#).expect("read");
        assert_eq!(read, Some(Hotkey::OPTION_SPACE));
    }
}
