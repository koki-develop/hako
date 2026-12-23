#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSProcessInfo, NSString, NSURL};

    use crate::system::Version;

    /// The version of macOS Hako runs on.
    pub fn version() -> Version {
        let version = NSProcessInfo::processInfo().operatingSystemVersion();
        Version::new(
            u64::try_from(version.majorVersion).unwrap_or(0),
            u64::try_from(version.minorVersion).unwrap_or(0),
        )
    }

    /// Opens a web page in the user's browser, or a place in System Settings.
    #[expect(
        clippy::disallowed_methods,
        reason = "the address is of a page or of a place in System Settings, and not of an app"
    )]
    pub fn open_address(address: &str) -> Result<(), String> {
        let url = NSURL::URLWithString(&NSString::from_str(address))
            .ok_or_else(|| format!("{address} is not an address"))?;
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(format!("macOS could not open {address}"))
        }
    }
}

/// Linux builds are for checking and testing the code. They run on no version of
/// macOS, and have nothing to open an address with.
#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::system::Version;

    pub fn version() -> Version {
        Version::new(0, 0)
    }

    pub fn open_address(_address: &str) -> Result<(), String> {
        Ok(())
    }
}

pub use imp::{open_address, version};
