//! What only macOS can do for handing the record on: saying which macOS this is.

#[cfg(target_os = "macos")]
mod imp {
    use objc2_foundation::NSProcessInfo;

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
    pub fn system() -> String {
        std::env::consts::OS.to_owned()
    }
}

pub use imp::system;
