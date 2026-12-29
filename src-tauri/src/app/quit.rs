//! How Hako ends, however it is asked to: from the menu, for the newer Hako
//! that takes its place, or by macOS, as when the user logs out. Only who chooses to
//! quit is asked first, and only while something of the AI features is at work.

mod platform;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use tauri::{AppHandle, Manager, RunEvent, WebviewWindow, Window, WindowEvent};

use crate::base::ai::{self, AtWork};
use crate::base::windows;
use crate::features::{extensions, switcher};
use crate::support::system::on_main_thread;

pub use platform::end_at_once;

/// The label `tauri.conf.json` gives the window that asks.
const LABEL: &str = "quit";

/// Who was at work as the user was asked, while the window is open.
#[derive(Default)]
pub struct State(Mutex<Vec<AtWork>>);

/// Hako started. On the main thread.
pub fn start(app: &AppHandle) {
    let handle = app.clone();
    if let Err(error) = platform::hold_up_the_dock(move || ask(&handle)) {
        log::error!("cannot ask before Hako quits from the Dock: {error}");
    }
}

/// The user chose to quit: Hako does so, or asks first when that stops someone at work.
/// Asked again while the window is open, it comes forward as it is.
pub fn ask(app: &AppHandle) {
    let app = app.clone();
    // The main thread does not wait for the features.
    thread::spawn(move || {
        let now = ai::who_is_at_work(&app);
        on_main_thread(&app.clone(), move || ask_about(&app, now));
    });
}

/// On the main thread.
fn ask_about(app: &AppHandle, now: Vec<AtWork>) {
    if at_work(app).is_empty() {
        if now.is_empty() {
            log::info!("quitting, as the user chose");
            app.exit(0);
            return;
        }
        log::info!("asking before Hako quits, with {} at work", now.len());
        *at_work(app) = now;
    }
    if windows::open(app, LABEL) {
        windows::hide_buttons(app, LABEL);
    } else {
        at_work(app).clear();
    }
}

/// The window closed, and nothing is asked any more.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == LABEL && matches!(event, WindowEvent::Destroyed) {
        at_work(window.app_handle()).clear();
    }
}

/// Who the window is to show.
#[tauri::command]
pub fn read_quit(app: AppHandle) -> Vec<AtWork> {
    at_work(&app).clone()
}

/// The user agreed to stop them.
#[tauri::command]
pub fn quit_hako(app: AppHandle) {
    log::info!("quitting, as the user agreed");
    app.exit(0);
}

/// The user does not want to quit.
#[tauri::command]
pub fn leave_quit(window: WebviewWindow) {
    if let Err(error) = window.close() {
        log::error!("failed to close the window of {LABEL}: {error}");
    }
}

fn at_work(app: &AppHandle) -> MutexGuard<'_, Vec<AtWork>> {
    let State(at_work) = app.state::<State>().inner();
    at_work.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends the process once Tauri says that Hako quits.
///
/// Tauri would have it run what each library left to do at its end, while the
/// threads of Hako go on. SQLCipher wipes its keys there, and a thread that is
/// writing the clipboard history crashes, or leaves a page nobody can read. A
/// write that is cut off here is taken back when the history is opened again,
/// as SQLite does after a crash.
///
/// This can go once SQLCipher is 4.21.0 or later, which leaves the keys while a
/// database is open. rusqlite has it from 0.44. Until then nothing may call
/// Tauri's `restart`: it does not start Hako again, or does not come here.
pub fn on_event(app: &AppHandle, event: &RunEvent) {
    if matches!(event, RunEvent::Exit) {
        switcher::finish_pictures();
        extensions::stop_searching(app);
        // Tauri does this after the event.
        app.cleanup_before_exit();
        end_at_once(0);
    }
}
