//! What Homebrew keeps of an app it installed. Without the app, that record has
//! Homebrew say that the app is installed, and refuse to install it again. No Tauri
//! types.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value};

/// Where Homebrew keeps them, on Apple silicon and on Intel.
pub const CASKROOMS: [&str; 2] = ["/opt/homebrew/Caskroom", "/usr/local/Caskroom"];

/// What a cask puts on the Mac that is a link to its app or to its own folder, which
/// leads nowhere once they are gone, and `zap`, which `brew uninstall` leaves alone.
const LINKS_ONLY: [&str; 6] = [
    "binary",
    "manpage",
    "bash_completion",
    "zsh_completion",
    "fish_completion",
    "zap",
];

/// How many folders down in what Homebrew downloaded an app is at most.
const LINK_DEPTH: usize = 2;

/// What `brew uninstall` does that is done when the app has quit.
const QUITS_ONLY: [&str; 3] = ["quit", "signal", "on_upgrade"];

/// The part of the record that says what `brew uninstall` would do:
/// https://github.com/Homebrew/brew/blob/main/Library/Homebrew/cask/tab.rb
#[derive(Deserialize)]
struct Receipt {
    uninstall_flight_blocks: bool,
    uninstall_artifacts: Vec<Map<String, Value>>,
}

/// The folder in one of `caskrooms` that stands for the app at `app`, when nothing
/// would be left for `brew uninstall` to do once both are gone. Otherwise the folder
/// is needed for that, and is not told of.
pub fn record_of(app: &Path, caskrooms: &[&Path]) -> Option<PathBuf> {
    caskrooms
        .iter()
        .flat_map(|caskroom| folders_in(caskroom))
        // Homebrew leaves a link to the app in the folder of its version, where the app
        // was in what it downloaded, and under the name it had there.
        .find(|cask| {
            folders_in(cask)
                .iter()
                .any(|version| leads_to(version, app, LINK_DEPTH))
        })
        .filter(|cask| leaves_nothing_to_do(cask))
}

/// Whether a link in `folder` leads to the app, down to `depth` folders in it.
fn leads_to(folder: &Path, app: &Path, depth: usize) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    entries.flatten().any(|entry| match entry.file_type() {
        Ok(kind) if kind.is_symlink() => fs::read_link(entry.path()).is_ok_and(|to| to == app),
        Ok(kind) if kind.is_dir() && depth > 0 => leads_to(&entry.path(), app, depth - 1),
        _ => false,
    })
}

fn folders_in(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.path())
                .collect()
        })
        .unwrap_or_default()
}

fn leaves_nothing_to_do(cask: &Path) -> bool {
    let Some(receipt) = fs::read(cask.join(".metadata/INSTALL_RECEIPT.json"))
        .ok()
        .and_then(|text| serde_json::from_slice::<Receipt>(&text).ok())
    else {
        return false;
    };
    let artifacts = || receipt.uninstall_artifacts.iter().flatten();
    !receipt.uninstall_flight_blocks
        && artifacts().filter(|(kind, _)| *kind == "app").count() == 1
        && artifacts().all(|(kind, what)| match kind.as_str() {
            "app" => true,
            "uninstall" => only_quits(what),
            other => LINKS_ONLY.contains(&other),
        })
}

fn only_quits(directives: &Value) -> bool {
    directives.as_array().is_some_and(|all| {
        all.iter().all(|one| {
            one.as_object()
                .is_some_and(|one| one.keys().all(|key| QUITS_ONLY.contains(&key.as_str())))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    const APP: &str = "/Applications/Tool.app";

    /// A Caskroom with Tool as Homebrew installed it, with `receipt`.
    fn caskroom(receipt: &str) -> Folder {
        let folder = Folder::new();
        for (cask, app) in [("other", "/Applications/Other.app"), ("tool", APP)] {
            let version = folder.join(cask).join("1.0");
            fs::create_dir_all(&version).unwrap();
            fs::create_dir_all(folder.join(cask).join(".metadata")).unwrap();
            let link = version.join(Path::new(app).file_name().unwrap());
            std::os::unix::fs::symlink(app, link).unwrap();
        }
        fs::write(folder.join("tool/.metadata/INSTALL_RECEIPT.json"), receipt).unwrap();
        folder
    }

    fn receipt(artifacts: &str) -> String {
        format!(
            r#"{{"homebrew_version": "7.0.21", "uninstall_flight_blocks": false,
                "uninstall_artifacts": [{artifacts}]}}"#
        )
    }

    fn found(folder: &Folder) -> Option<PathBuf> {
        record_of(
            Path::new(APP),
            &[&folder.join("no such Caskroom"), folder.path()],
        )
    }

    #[test]
    fn finds_the_record_of_an_app_that_had_another_name_or_was_in_a_folder() {
        for link in ["Telegram.app", "Tool-1.0/Tool.app", "a/b/Tool.app"] {
            let folder = caskroom(&receipt(r#"{"app": ["Tool.app"]}"#));
            let version = folder.join("tool/1.0");
            fs::remove_file(version.join("Tool.app")).unwrap();
            let link = version.join(link);
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(APP, link).unwrap();
            assert_eq!(found(&folder), Some(folder.join("tool")));
        }
    }

    #[test]
    fn finds_the_record_of_an_app_and_of_what_leads_to_it() {
        for artifacts in [
            r#"{"app": ["Tool.app"]}"#,
            // Visual Studio Code and Firefox.
            r#"{"uninstall": [{"quit": "com.example.tool"}]}, {"app": ["Tool.app"]},
               {"binary": ["$APPDIR/Tool.app/tool"]}, {"zap": [{"trash": "~/x"}]}"#,
            // Ghostty.
            r#"{"app": ["Tool.app"]}, {"manpage": ["tool.1"]}, {"bash_completion": ["a"]},
               {"zsh_completion": ["b"]}, {"fish_completion": ["c"]}"#,
        ] {
            let folder = caskroom(&receipt(artifacts));
            assert_eq!(found(&folder), Some(folder.join("tool")), "{artifacts}");
        }
    }

    #[test]
    fn leaves_the_record_of_an_app_that_brew_has_more_to_remove_of() {
        for artifacts in [
            r#"{"app": ["Tool.app"]}, {"uninstall": [{"quit": "a", "delete": "/Library/Tool"}]}"#,
            r#"{"app": ["Tool.app"]}, {"uninstall": [{"launchctl": "com.example.tool"}]}"#,
            r#"{"app": ["Tool.app"]}, {"uninstall": ["quit"]}"#,
            r#"{"app": ["Tool.app"]}, {"qlplugin": ["Tool.qlgenerator"]}"#,
            r#"{"app": ["Tool.app"]}, {"something_new": []}"#,
            r#"{"app": ["Tool.app"]}, {"app": ["Tool Editor.app"]}"#,
            r#"{"pkg": ["Tool.pkg"]}"#,
            "",
        ] {
            assert_eq!(found(&caskroom(&receipt(artifacts))), None, "{artifacts}");
        }
    }

    #[test]
    fn leaves_a_record_it_cannot_read() {
        let app = r#"{"app": ["Tool.app"]}"#;
        for text in [
            String::new(),
            format!(r#"{{"uninstall_artifacts": [{app}]}}"#),
            r#"{"uninstall_flight_blocks": false}"#.to_owned(),
            receipt(app).replace("false", "true"),
        ] {
            assert_eq!(found(&caskroom(&text)), None, "{text}");
        }
        let folder = caskroom("");
        fs::remove_dir_all(folder.join("tool/.metadata")).unwrap();
        assert_eq!(found(&folder), None);
    }

    #[test]
    fn finds_nothing_of_an_app_of_the_same_name_elsewhere() {
        let folder = caskroom(&receipt(r#"{"app": ["Tool.app"]}"#));
        let elsewhere = Path::new("/Users/me/Applications/Tool.app");
        assert_eq!(record_of(elsewhere, &[folder.path()]), None);
    }
}
