//! What only macOS can do for the apps: the name the Finder shows for one,
//! telling which run, quitting one, and bringing one to the front.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::{Path, PathBuf};

    use objc2_app_kit::{
        NSApplicationActivationOptions, NSApplicationActivationPolicy, NSRunningApplication,
        NSWorkspace,
    };
    use objc2_foundation::{NSFileManager, NSString, NSURL};

    use super::super::running::Process;

    /// The name the Finder shows, in Hako's language.
    pub fn display_name(path: &Path) -> String {
        NSFileManager::defaultManager()
            .displayNameAtPath(&NSString::from_str(&path.to_string_lossy()))
            .to_string()
    }

    /// The apps that run. Called on the main thread, as AppKit brings what it
    /// says of them up to date between two turns of its loop. One without a
    /// process is not among them: macOS lists an app on after it stopped it by
    /// itself to save memory, and there is nothing left to quit.
    pub fn running() -> Vec<Process> {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| app.processIdentifier() > 0)
            .map(|app| Process {
                id: app.processIdentifier(),
                place: app.bundleURL().and_then(|url| path_of(&url)),
                identifier: app.bundleIdentifier().map(|text| text.to_string()),
            })
            .collect()
    }

    /// Where the apps with `identifier` are on this Mac, as far as macOS has seen
    /// them.
    pub fn places(identifier: &str) -> Vec<PathBuf> {
        NSWorkspace::sharedWorkspace()
            .URLsForApplicationsWithBundleIdentifier(&NSString::from_str(identifier))
            .iter()
            .filter_map(|url| path_of(&url))
            .collect()
    }

    fn path_of(url: &NSURL) -> Option<PathBuf> {
        url.path().map(|path| PathBuf::from(path.to_string()))
    }

    /// Asks the app that runs as `process` to quit, as Command+Q does, or has
    /// macOS stop it at once. Whether it was asked: one that is gone already
    /// needs no asking.
    pub fn quit(process: i32, by_force: bool) -> bool {
        let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(process)
        else {
            return true;
        };
        let asked = if by_force {
            app.forceTerminate()
        } else {
            app.terminate()
        };
        asked || app.isTerminated()
    }

    /// The process of the app in front. Called on the main thread, as `running` is.
    pub fn in_front() -> Option<i32> {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| app.processIdentifier())
    }

    /// Whether the app that runs as `process` has an icon in the Dock, as those with
    /// windows of their own have.
    pub fn is_in_dock(process: i32) -> bool {
        NSRunningApplication::runningApplicationWithProcessIdentifier(process)
            .is_some_and(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
    }

    /// Asks macOS to bring the app that runs as `process` to the front, if it still
    /// does. The app is not opened for this, as one that quits just now would start
    /// again.
    pub fn bring_forward(process: i32) {
        let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(process)
        else {
            return;
        };
        // Whether macOS took the request, not whether it brings the app there.
        let taken = app.activateWithOptions(NSApplicationActivationOptions::empty());
        log::info!("process {process} did not quit, asked to be in front: {taken}");
    }
}

/// Linux builds are for checking and testing the code, so they name apps by
/// their file, and none runs.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::{Path, PathBuf};

    use super::super::running::Process;

    pub fn display_name(path: &Path) -> String {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn running() -> Vec<Process> {
        Vec::new()
    }

    pub fn places(_identifier: &str) -> Vec<PathBuf> {
        Vec::new()
    }

    pub fn quit(_process: i32, _by_force: bool) -> bool {
        false
    }

    pub fn in_front() -> Option<i32> {
        None
    }

    pub fn is_in_dock(_process: i32) -> bool {
        false
    }

    pub fn bring_forward(_process: i32) {}
}

pub use imp::{bring_forward, display_name, in_front, is_in_dock, places, quit, running};
