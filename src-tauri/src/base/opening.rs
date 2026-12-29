//! Opening something outside Hako, from the launcher or by a hotkey: an app, or an
//! address that an app of the Mac opens. That app takes the keyboard from the
//! launcher, which hides.

mod platform;

use std::path::PathBuf;

use tauri::AppHandle;

use crate::base::items::Outcome;
use crate::base::launcher;
use crate::support::beep::beep;

/// Something to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    App(PathBuf),
    Address(String),
    /// A page of the web that an extension found, and the name of that. The record has
    /// the name alone, as the address can hold what was typed.
    Page {
        address: String,
        of: String,
    },
}

/// Opens what was found and hides the launcher, or records why there is nothing to
/// open. macOS says later whether it opened: that is the outcome, and what the
/// record keeps.
pub fn open(app: &AppHandle, found: Result<Target, String>) -> Outcome {
    let target = match found {
        Ok(target) => target,
        Err(error) => {
            log::error!("failed to open an item: {error}");
            return Outcome::now(Err(error));
        }
    };
    let (outcome, report) = Outcome::later();
    let handle = app.clone();
    // On the main thread, which shows and hides the launcher, and while
    // the launcher has the keyboard. macOS brings the app to the front
    // then, though Hako is not there itself.
    let asked = app.run_on_main_thread(move || {
        ask(&handle, target, move |result| report.send(result));
        // The opened app takes the keyboard, so this hides the window
        // alone.
        launcher::hide_window(&handle);
    });
    if let Err(error) = asked {
        let error = format!("Hako could not ask to open an item: {error}");
        log::error!("failed to open an item: {error}");
        return Outcome::now(Err(error));
    }
    outcome
}

/// Brings the app at `path` to the front, whatever is there now: its hotkey was
/// pressed. The alert sounds when it cannot be opened, as nothing else says so.
/// Called on the main thread.
pub fn open_by_hotkey(app: &AppHandle, path: PathBuf) {
    ask(app, Target::App(path), |result| {
        if result.is_err() {
            beep();
        }
    });
    // Only now, so that what macOS brings forward is the app and not what was
    // behind the launcher.
    launcher::give_way(app);
}

/// Asks macOS to open the target, and hands `done` how that ended once it is
/// recorded.
fn ask(app: &AppHandle, target: Target, done: impl FnOnce(Result<(), String>) + Send + 'static) {
    let app = app.clone();
    let shown = match &target {
        Target::App(path) => path.display().to_string(),
        Target::Address(address) => address.clone(),
        Target::Page { of, .. } => format!("a page of the extension {of}"),
    };
    let done = move |result: Result<(), String>| {
        record(&app, &shown, &result);
        done(result);
    };
    match target {
        Target::App(path) => platform::open_app(&path, done),
        Target::Address(address) => platform::open_address(&address, done),
        Target::Page { address, of } => platform::open_address(&address, move |result| {
            // What macOS says can have the address in it.
            done(result.map_err(|_| format!("macOS could not open a page of the extension {of}")));
        }),
    }
}

/// Records how opening ended. When it failed, no app took the keyboard the
/// launcher gave up, so it goes back to the app that had it.
fn record(app: &AppHandle, shown: &str, result: &Result<(), String>) {
    match result {
        Ok(()) => log::info!("opened {shown}"),
        Err(error) => {
            log::error!("failed to open an item: {error}");
            launcher::return_keyboard(app);
        }
    }
}
