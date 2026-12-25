//! Moves a folder of the user's own to the Trash. No permission is needed for it, unlike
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

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    use super::trash;
    use crate::testing::Folder;

    /// Where the Trash has what was called this.
    fn in_the_trash(name: &str) -> PathBuf {
        std::env::home_dir().unwrap().join(".Trash").join(name)
    }

    #[test]
    fn moves_a_folder_with_what_is_in_it() {
        let folder = Folder::new();
        let name = format!("hako-test-folder-{}", std::process::id());
        let place = folder.join(&name);
        fs::create_dir(&place).unwrap();
        fs::write(place.join("a"), "a").unwrap();

        trash(&place).unwrap();
        assert!(!place.exists());
        let thrown = in_the_trash(&name);
        assert_eq!(fs::read_to_string(thrown.join("a")).unwrap(), "a");
        fs::remove_dir_all(thrown).unwrap();
    }

    #[test]
    fn moves_a_link_and_not_the_folder_it_leads_to() {
        let folder = Folder::new();
        let name = format!("hako-test-link-{}", std::process::id());
        let (place, target) = (folder.join(&name), folder.join("target"));
        fs::create_dir(&target).unwrap();
        symlink(&target, &place).unwrap();

        trash(&place).unwrap();
        assert!(!place.is_symlink() && target.is_dir());
        let thrown = in_the_trash(&name);
        assert!(thrown.is_symlink());
        fs::remove_file(thrown).unwrap();
    }

    #[test]
    fn says_so_when_there_is_nothing_to_move() {
        assert!(trash(&Folder::new().join("gone")).is_err());
    }
}
