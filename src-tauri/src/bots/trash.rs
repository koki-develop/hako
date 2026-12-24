//! Moves a folder of Hako's own to the Trash. No permission is needed for it, unlike
//! for having the Finder do it, which is for what the user could not move themselves.

use std::path::Path;

#[cfg(target_os = "macos")]
pub fn trash(folder: &Path) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSURL};

    let url = NSURL::from_directory_path(folder)
        .ok_or_else(|| format!("{} is no path to a folder", folder.display()))?;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| error.localizedDescription().to_string())
}

#[cfg(not(target_os = "macos"))]
pub fn trash(_folder: &Path) -> Result<(), String> {
    Err("there is no Trash".into())
}
