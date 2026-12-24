//! How Hako ends, however it is asked to: from the menu, for the newer Hako
//! that takes its place, or by macOS, as when the user logs out.

mod platform;

use tauri::{AppHandle, RunEvent};

use crate::{extensions, switcher};

pub use platform::end_at_once;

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
