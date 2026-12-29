//! The apps the windows are of.

use std::path::PathBuf;

use objc2_app_kit::{NSRunningApplication, NSWindow, NSWorkspace};
use tauri::WebviewWindow;

use crate::features::switcher::order::{App, Id};

pub fn in_front() -> Option<App> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.processIdentifier())
}

/// Where the app is, or what runs when it is none, such as a window of a command.
pub fn path_of(app: App) -> Option<PathBuf> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(app)?;
    let address = app.bundleURL().or_else(|| app.executableURL())?;
    Some(address.path()?.to_string().into())
}

/// The number macOS has for a window of Hako. On the main thread.
pub fn number_of(window: &WebviewWindow) -> Option<Id> {
    let window = window.ns_window().ok()?.cast::<NSWindow>();
    // SAFETY: Tauri hands out the window it made, which is there as long as this runs, as
    // windows go on the main thread alone.
    let window = unsafe { window.as_ref() }?;
    Id::try_from(window.windowNumber()).ok()
}
