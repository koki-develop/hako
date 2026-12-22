//! The clipboard history. So far it is the place that keeps it alone: nothing
//! records what is copied yet, so nothing opens it.

mod history;
mod key;
mod platform;

use std::path::Path;

use history::History;
use platform::TeamKeychain;

/// The name of the folder of the history in Hako's data folder.
const FOLDER: &str = "clipboard";

/// Opens the history in Hako's data folder. It reads the whole file, which
/// takes a second or two when much was copied, so not on the main thread.
pub fn open(data_folder: &Path, now: i64) -> Result<History, String> {
    History::open(&data_folder.join(FOLDER), &TeamKeychain::HISTORY, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    // The tests are not signed with Hako's profile, and nor is a build made by
    // hand. It is also all that can be seen of the real keychain here.
    #[test]
    fn makes_nothing_in_a_build_that_may_not_keep_a_key() {
        let folder = Folder::new();

        let error = open(folder.path(), 0).err().expect("it is not opened");

        assert!(error.contains("keychain"), "{error}");
        // `errSecMissingEntitlement`: not the older keychain, which would have
        // taken the key.
        #[cfg(target_os = "macos")]
        assert!(error.contains("-34018"), "{error}");
        assert!(!folder.join(FOLDER).exists());
    }
}
