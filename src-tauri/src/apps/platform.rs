//! What only macOS can do for the list of apps: the name the Finder shows for one.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;

    use objc2_foundation::{NSFileManager, NSString};

    /// The name the Finder shows, in Hako's language.
    pub fn display_name(path: &Path) -> String {
        NSFileManager::defaultManager()
            .displayNameAtPath(&NSString::from_str(&path.to_string_lossy()))
            .to_string()
    }
}

/// Linux builds are for checking and testing the code, so they name apps by
/// their file.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    pub fn display_name(path: &Path) -> String {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

pub use imp::display_name;
