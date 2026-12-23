//! Opening something outside Hako from the launcher: an app, or an address that an
//! app of the Mac opens. That app takes the keyboard from the launcher, which
//! hides.

mod platform;

use std::path::PathBuf;

use tauri::AppHandle;

use crate::items::Outcome;
use crate::launcher;

/// Something to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    App(PathBuf),
    Address(String),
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
        let app = handle.clone();
        let shown = match &target {
            Target::App(path) => path.display().to_string(),
            Target::Address(address) => address.clone(),
        };
        let done = move |result| {
            record(&app, &shown, &result);
            report.send(result);
        };
        match target {
            Target::App(path) => platform::open_app(&path, done),
            Target::Address(address) => platform::open_address(&address, done),
        }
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
