//! What only macOS can do for handing the record on: showing a file in the
//! Finder, and saying which macOS this is.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;

    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSArray, NSProcessInfo, NSString, NSURL};

    /// Brings the Finder to the front with the file selected in its folder. macOS
    /// does not say whether it did. Called on the main thread.
    pub fn show_in_finder(file: &Path) {
        let file = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
        NSWorkspace::sharedWorkspace()
            .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[file]));
    }

    /// The name and the version of the system.
    pub fn system() -> String {
        let version = NSProcessInfo::processInfo().operatingSystemVersion();
        format!(
            "macOS {}.{}.{}",
            version.majorVersion, version.minorVersion, version.patchVersion
        )
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    pub fn show_in_finder(_file: &Path) {
        log::info!("the Finder is on macOS only");
    }

    pub fn system() -> String {
        std::env::consts::OS.to_owned()
    }
}

pub use imp::{show_in_finder, system};
