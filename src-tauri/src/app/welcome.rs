//! The window that shows when Hako is opened for the first time, in the place
//! of the launcher: it has the user choose the first settings one by one, and
//! press the hotkey of the launcher at the end. That one does nothing but while
//! the window asks for it, and the others until the window closes. One the user
//! chooses in the settings works at once.

mod flow;

use std::sync::{Mutex, MutexGuard};

use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};

use crate::base::{hotkey, launcher, windows};
use crate::features::extensions;
use flow::{Flow, Hotkey, Press};

/// The label `tauri.conf.json` gives the window.
const LABEL: &str = "welcome";

/// Has the page show that the hotkey was pressed.
const FINISH_EVENT: &str = "welcome-finish";

#[derive(Default)]
pub struct State {
    flow: Mutex<Flow>,
}

/// Opens the window, and says whether it could. On the main thread.
pub fn open(app: &AppHandle) -> bool {
    let opened = windows::open(app, LABEL);
    if opened {
        flow(app).start();
    }
    opened
}

/// The page shows another screen, which asks for the hotkey of the launcher or
/// not.
#[tauri::command]
pub fn welcome_shows(app: AppHandle, asks_for_hotkey: bool) {
    let hotkey = flow(&app).shows(asks_for_hotkey);
    match hotkey {
        Hotkey::Works => hotkey::listen_for_the_launcher(&app),
        Hotkey::Rests => hotkey::rest_the_launcher(&app),
        Hotkey::AsItWas => {}
    }
}

/// The user chose the hotkey of the launcher in the window with this label.
pub fn hotkey_chosen(app: &AppHandle, window_label: &str) {
    flow(app).chosen(window_label == LABEL);
}

/// The page has shown that the hotkey was pressed.
#[tauri::command]
pub fn welcome_finished(app: AppHandle) {
    close_when_finishing(&app);
}

/// The hotkey of the launcher was pressed. Says whether that was for this
/// window.
pub fn hotkey_pressed(app: &AppHandle) -> bool {
    let has_keyboard = app
        .get_webview_window(LABEL)
        .is_some_and(|window| window.is_focused().unwrap_or(false));
    let press = flow(app).pressed(has_keyboard);
    match press {
        Press::Usual => return false,
        Press::Finish => {
            if let Err(error) = app.emit_to(LABEL, FINISH_EVENT, ()) {
                log::error!("failed to tell the page that the hotkey was pressed: {error}");
            }
        }
        Press::Close => close_when_finishing(app),
        Press::Nothing => {}
    }
    true
}

/// To be called once Hako has left the Dock for a window that closed
/// (`windows.rs`), or it would take the keyboard from the launcher.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != LABEL {
        return;
    }
    let app = window.app_handle();
    match event {
        WindowEvent::Focused(false) => close_when_finishing(app),
        WindowEvent::Destroyed => {
            let finished = flow(app).closed();
            hotkey::listen(app);
            if extensions::install::start(app) {
                return;
            }
            if finished {
                launcher::show_after_a_window(app, launcher::Screen::Items);
            }
        }
        _ => {}
    }
}

fn close_when_finishing(app: &AppHandle) {
    let finishing = flow(app).is_finishing();
    if finishing
        && let Some(window) = app.get_webview_window(LABEL)
        && let Err(error) = window.close()
    {
        log::error!("failed to close the window of {LABEL}: {error}");
    }
}

fn flow(app: &AppHandle) -> MutexGuard<'_, Flow> {
    app.state::<State>()
        .inner()
        .flow
        .lock()
        .expect("where the user is in the window is never poisoned")
}
