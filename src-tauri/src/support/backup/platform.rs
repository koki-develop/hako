//! What only macOS can do for the backups: keeping a folder out of them.

pub use imp::exclude;

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;

    use objc2_foundation::{NSNumber, NSString, NSURL, NSURLIsExcludedFromBackupKey};

    /// Has Time Machine leave out `folder` and what is in it.
    pub fn exclude(folder: &Path) -> Result<(), String> {
        // A thread of Hako's own has no pool for the objects macOS hands back.
        objc2::rc::autoreleasepool(|_| {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
            // SAFETY: the value of this key is a boolean in an NSNumber.
            unsafe {
                url.setResourceValue_forKey_error(
                    Some(&NSNumber::new_bool(true)),
                    NSURLIsExcludedFromBackupKey,
                )
            }
            .map_err(|error| {
                format!(
                    "could not keep {} out of the backups: {}",
                    folder.display(),
                    error.localizedDescription()
                )
            })
        })
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    #[expect(clippy::unnecessary_wraps, reason = "macOS can fail to")]
    pub fn exclude(_folder: &Path) -> Result<(), String> {
        Ok(())
    }
}
