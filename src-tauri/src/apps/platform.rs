//! What only macOS can do for the apps: the name the Finder shows for one,
//! and opening one.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;

    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSFileManager, NSString, NSURL};

    /// Runs `f` with an autorelease pool, which a thread of Hako's own has
    /// to provide for the objects macOS hands back.
    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        objc2::rc::autoreleasepool(|_| f())
    }

    /// The name the Finder shows, in Hako's language.
    pub fn display_name(path: &Path) -> String {
        NSFileManager::defaultManager()
            .displayNameAtPath(&NSString::from_str(&path.to_string_lossy()))
            .to_string()
    }

    pub fn open(path: &Path) -> Result<(), String> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(format!("macOS could not open {}", path.display()))
        }
    }
}

/// Linux builds are for checking and testing the code, so they name apps by
/// their file and open nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        f()
    }

    pub fn display_name(path: &Path) -> String {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn open(path: &Path) -> Result<(), String> {
        Err(format!("opening {} works on macOS only", path.display()))
    }
}

pub use imp::{display_name, open, with_pool};
