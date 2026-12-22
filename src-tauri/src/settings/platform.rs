//! What only macOS can do for the settings.

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};

    /// Opens the address of a web page in the user's browser.
    #[expect(
        clippy::disallowed_methods,
        reason = "the address is of a web page, and not of an app"
    )]
    pub fn browse(address: &str) -> Result<(), String> {
        let url = NSURL::URLWithString(&NSString::from_str(address))
            .ok_or_else(|| format!("{address} is not an address"))?;
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(format!("macOS could not open {address}"))
        }
    }
}

/// Linux builds are for checking and testing the code, and have no browser.
#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn browse(_address: &str) -> Result<(), String> {
        Ok(())
    }
}

pub use imp::browse;
