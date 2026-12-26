#[cfg(target_os = "macos")]
pub mod accessibility;

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;

    use objc2_app_kit::NSWorkspace;
    use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect};
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGWindowID, CGWindowListCopyWindowInfo,
        CGWindowListOption, kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerPID,
    };
    use objc2_foundation::{NSArray, NSProcessInfo, NSString, NSURL};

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

    #[cfg(feature = "bots")]
    /// Opens a file that is not an app, in the app that the user has for its kind.
    #[expect(clippy::disallowed_methods, reason = "the file is not an app")]
    pub fn open_file(path: &Path) -> Result<(), String> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(format!("macOS could not open {}", path.display()))
        }
    }

    /// Brings the Finder to the front with the file selected in its folder. macOS
    /// does not say whether it did. Called on the main thread.
    pub fn show_in_finder(file: &Path) {
        let file = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
        NSWorkspace::sharedWorkspace()
            .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[file]));
    }

    /// A window as the window server lists it, of whichever process.
    pub struct Listed {
        pub pid: i32,
        pub layer: i64,
        /// In points from the top left corner of the primary display.
        pub frame: CGRect,
    }

    /// What the window server says of a window, by the keys of Core Graphics.
    pub type Described = CFDictionary<CFString, CFType>;

    /// The windows of every process, from the one in front to the last.
    pub fn listed(option: CGWindowListOption, relative_to: CGWindowID) -> Vec<Listed> {
        described(option, relative_to)
            .iter()
            .filter_map(|window| {
                // SAFETY: the keys are constants of Core Graphics.
                let (pid, layer) = unsafe {
                    (
                        number(window, kCGWindowOwnerPID)?,
                        number(window, kCGWindowLayer)?,
                    )
                };
                Some(Listed {
                    pid: i32::try_from(pid).ok()?,
                    layer,
                    frame: frame(window)?,
                })
            })
            .collect()
    }

    /// The same windows, with all that macOS says of them.
    pub fn described(
        option: CGWindowListOption,
        relative_to: CGWindowID,
    ) -> Vec<CFRetained<Described>> {
        let Some(windows) = CGWindowListCopyWindowInfo(option, relative_to) else {
            return Vec::new();
        };
        // SAFETY: this function returns an array of dictionaries, whose keys
        // are strings.
        let windows = unsafe { windows.cast_unchecked::<Described>() };
        windows.iter().collect()
    }

    pub fn number(window: &Described, key: &CFString) -> Option<i64> {
        window.get(key)?.downcast_ref::<CFNumber>()?.as_i64()
    }

    /// Where the window is, in points from the top left corner of the primary display.
    pub fn frame(window: &Described) -> Option<CGRect> {
        // SAFETY: the key is a constant of Core Graphics.
        let bounds = window.get(unsafe { kCGWindowBounds })?;
        let mut frame = CGRect::default();
        // SAFETY: the dictionary is read as a rectangle, and the rectangle it is
        // written to lives until after the call.
        let read = unsafe {
            CGRectMakeWithDictionaryRepresentation(
                bounds.downcast_ref::<CFDictionary>(),
                &mut frame,
            )
        };
        read.then_some(frame)
    }
}

/// Linux builds are for checking and testing the code. They run on no version of
/// macOS, and have nothing to open an address with.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    use crate::system::Version;

    pub fn version() -> Version {
        Version::new(0, 0)
    }

    pub fn open_address(_address: &str) -> Result<(), String> {
        Ok(())
    }

    #[cfg(feature = "bots")]
    pub fn open_file(_path: &Path) -> Result<(), String> {
        Ok(())
    }

    pub fn show_in_finder(_file: &Path) {
        log::info!("the Finder is on macOS only");
    }
}

#[cfg(feature = "bots")]
pub use imp::open_file;
#[cfg(target_os = "macos")]
pub use imp::{Described, described, frame, listed, number};
pub use imp::{open_address, show_in_finder, version};

#[cfg(all(test, target_os = "macos", feature = "bots"))]
mod tests {
    use objc2_foundation::{NSString, NSURL};

    // The user is shown the address of a page before it is opened.
    #[test]
    fn opens_the_address_it_was_given() {
        for address in [
            "https://a.com/b?to=https%3A%2F%2Fc.com&d=%E3%81%82",
            "https://a.com/b?scope=c|d&to=https%3A%2F%2Fc.com&e[]=%5B",
        ] {
            let url = NSURL::URLWithString(&NSString::from_str(address)).unwrap();
            let opened = url.absoluteString().unwrap().to_string();
            let read = |url: &str| {
                let url = url::Url::parse(url).unwrap();
                url.query_pairs().into_owned().collect::<Vec<_>>()
            };
            assert_eq!(read(&opened), read(address), "{opened}");
        }
    }
}
