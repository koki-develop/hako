//! The window that shows when Hako is opened for the first time, in the place
//! of the launcher: it has the user choose the first settings one by one, and
//! press the hotkey of the launcher at the end. The hotkeys do nothing until it
//! asks for that one or closes.

mod flow;

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};

use crate::{hotkey, launcher, windows};
use flow::{Flow, Press};

/// The label `tauri.conf.json` gives the window.
const LABEL: &str = "welcome";

/// How long the window waits for its page. The first page of a Hako just
/// installed is the slowest there is: it took 3.4 s on a Mac of CI, and 2 s on
/// the next starts.
const PAGE_WAIT: Duration = Duration::from_secs(10);

/// Has the page show that the hotkey was pressed.
const FINISH_EVENT: &str = "welcome-finish";

#[derive(Default)]
pub struct State {
    flow: Mutex<Flow>,
}

/// Opens the window, and says whether it could. On the main thread.
pub fn open(app: &AppHandle) -> bool {
    let opened = windows::open(app, LABEL, PAGE_WAIT);
    if opened {
        flow(app).start();
    }
    opened
}

/// The page shows another screen, which asks for the hotkey of the launcher or
/// not. Asked for, it works from then on.
#[tauri::command]
pub fn welcome_shows(app: AppHandle, asks_for_hotkey: bool) {
    flow(&app).shows(asks_for_hotkey);
    if asks_for_hotkey {
        hotkey::listen(&app);
    }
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
