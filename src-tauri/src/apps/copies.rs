//! Which apps with the identifier of an app are only copies of it. Two apps can have the
//! same identifier, as Xcode and its beta do, so the place of the other one tells. No
//! Tauri types.

use std::ffi::OsStr;
use std::path::Path;

use unicode_normalization::UnicodeNormalization;

/// Where macOS runs a copy of an app from that was downloaded and never moved.
const TRANSLOCATED: &str = "AppTranslocation";

/// Whether macOS made the app at `place` to run it from there.
pub fn is_translocated(place: &Path) -> bool {
    place
        .components()
        .any(|part| part.as_os_str() == TRANSLOCATED)
}

/// Whether the app at `place` is in the folder for the files of the app with `identifier`
/// and `names`. That of Discord, and of Steam, only starts the one it keeps there, which
/// is the one that runs and is updated. The folder has the identifier or the name of the
/// app, and those of others stay others: Steam keeps the games it installs in its own.
///
/// The folder does not tell what is in it, so this is to be asked only of an app with the
/// same identifier, or that of a helper.
pub fn is_kept_by(identifier: &str, names: &[String], place: &Path) -> bool {
    let parts: Vec<&OsStr> = place.components().map(|part| part.as_os_str()).collect();
    let folder = parts.windows(4).find_map(|parts| match parts {
        [library, support, folder, _]
            if *library == "Library" && *support == "Application Support" =>
        {
            folder.to_str()
        }
        _ => None,
    });
    folder.is_some_and(|folder| {
        folder.eq_ignore_ascii_case(identifier)
            || names.iter().any(|name| {
                let letters = letters(name);
                !letters.is_empty() && letters == self::letters(folder)
            })
    })
}

/// What is left of a name without what apps leave out of the name of their folder: that
/// of "Discord PTB" is "discordptb".
fn letters(name: &str) -> String {
    name.nfc()
        .filter(|one| one.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "com.example.Tool";

    fn is_kept(names: &[&str], inside: &str) -> bool {
        let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
        let library = Path::new("/Users/me/Library");
        is_kept_by(ID, &names, &library.join(inside))
    }

    #[test]
    fn knows_the_folder_of_an_app_by_its_name_or_its_identifier() {
        for (name, folder) in [
            ("Discord", "discord"),
            ("Discord PTB", "discordptb"),
            ("Tool", "com.example.tool"),
            // The voiced mark is kept apart in one of them.
            ("グラフ", "ク\u{3099}ラフ"),
        ] {
            let inside = format!("Application Support/{folder}/app-0.0.429/A.app");
            assert!(is_kept(&[name], &inside), "{name} in {folder}");
        }
        assert!(is_kept(
            &["Steam"],
            "Application Support/Steam/Steam.AppBundle/Steam"
        ));
        assert!(is_kept(
            &["Other", "Tool"],
            "Application Support/Tool/A.app"
        ));
    }

    #[test]
    fn takes_the_folder_of_another_app_for_no_place_of_this_one() {
        for inside in [
            "Application Support/Steam/steamapps/common/Tool/Tool.app",
            "Application Support/Tool Two/Tool.app",
            "Application Support/Tool.app",
            "Caches/Tool/Tool.app",
            "Developer/Tool/Tool.app",
        ] {
            assert!(!is_kept(&["Tool"], inside), "{inside}");
        }
        // Without letters, all names would be the same.
        assert!(!is_kept(&["!"], "Application Support/?/Tool.app"));
        assert!(!is_kept_by(
            ID,
            &["Tool".to_owned()],
            Path::new("/Applications/Tool/Tool.app")
        ));
    }
}
