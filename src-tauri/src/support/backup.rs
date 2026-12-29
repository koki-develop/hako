//! The folders of Hako that Time Machine is not to back up.

mod platform;

use std::path::Path;

/// Makes `folder` when it is not there, out of the backups of Time Machine with
/// all that is in it.
pub fn make_folder_left_out(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("could not make {}: {error}", folder.display()))?;
    platform::exclude(folder)
}
