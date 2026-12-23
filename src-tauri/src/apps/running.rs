//! Which of the running apps is one of the list, and how it can be made to quit.
//! No Tauri types.

use std::fs;
use std::path::{Path, PathBuf};

use crate::items::Action;

/// The Finder, which is there for as long as the user is logged in.
const FINDER: &str = "/System/Library/CoreServices/Finder.app";

/// Where macOS runs a copy of an app from that was downloaded and never moved.
const TRANSLOCATED: &str = "AppTranslocation";

/// A process of an app, as macOS tells of it.
#[derive(Debug, Clone)]
pub struct Process {
    pub id: i32,
    pub place: Option<PathBuf>,
    pub identifier: Option<String>,
}

/// What can be done with the app at `path`, the one done most first. The Finder
/// that quit would leave no desktop behind, while one that is forced to is opened
/// again by macOS.
pub fn actions(path: &Path, runs: bool) -> Vec<Action> {
    match runs {
        false => Vec::new(),
        true if path == Path::new(FINDER) => vec![Action::ForceQuit],
        true => vec![Action::Quit, Action::ForceQuit],
    }
}

/// The processes of the app at `path` with `identifier`. Two apps can have the same
/// identifier, as Xcode and its beta do, so the place tells which one runs. macOS can
/// also run an app from another place than its own. Then the identifier tells, but
/// only when no other app has it: `places` gives where the apps with one are.
pub fn processes(
    path: &Path,
    identifier: Option<&str>,
    running: &[Process],
    places: impl FnOnce(&str) -> Vec<PathBuf>,
) -> Vec<i32> {
    let own = real(path);
    let here: Vec<i32> = running
        .iter()
        .filter(|process| process.place.as_deref().is_some_and(|at| real(at) == own))
        .map(|process| process.id)
        .collect();
    let Some(identifier) = identifier.filter(|_| here.is_empty()) else {
        return here;
    };
    // macOS takes no notice of upper and lower case in identifiers.
    let named: Vec<i32> = running
        .iter()
        .filter(|process| {
            process
                .identifier
                .as_deref()
                .is_some_and(|other| other.eq_ignore_ascii_case(identifier))
        })
        .map(|process| process.id)
        .collect();
    if named.is_empty() || !is_the_only_one(&own, places(identifier)) {
        return Vec::new();
    }
    named
}

/// Whether `places` has no app but the one at `own`, and copies macOS made of it.
/// With no place at all, macOS cannot tell.
fn is_the_only_one(own: &Path, places: Vec<PathBuf>) -> bool {
    !places.is_empty()
        && places.iter().all(|place| {
            real(place) == own
                || place
                    .components()
                    .any(|part| part.as_os_str() == TRANSLOCATED)
        })
}

/// Where `path` leads: macOS lists Safari at a link to where it keeps it.
fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    const XCODE: &str = "com.apple.dt.Xcode";

    fn process(id: i32, place: &Path, identifier: &str) -> Process {
        Process {
            id,
            place: Some(place.to_owned()),
            identifier: Some(identifier.to_owned()),
        }
    }

    fn no_other(_: &str) -> Vec<PathBuf> {
        panic!("the place already told")
    }

    #[test]
    fn quits_an_app_only_while_it_runs() {
        let app = Path::new("/Applications/Slack.app");
        assert_eq!(actions(app, true), [Action::Quit, Action::ForceQuit]);
        assert!(actions(app, false).is_empty());
    }

    #[test]
    fn only_forces_the_finder_to_quit() {
        assert_eq!(actions(Path::new(FINDER), true), [Action::ForceQuit]);
    }

    #[test]
    fn finds_every_process_of_the_app_at_its_place_and_no_other() {
        let app = Path::new("/Applications/Slack.app");
        let helper = app.join("Contents/Frameworks/Slack Helper.app");
        let running = [
            process(1, app, "com.slack"),
            process(2, Path::new("/Applications/Notes.app"), "com.notes"),
            process(3, app, "com.slack"),
            process(4, &helper, "com.slack.helper"),
            Process {
                id: 5,
                place: None,
                identifier: None,
            },
        ];
        assert_eq!(
            processes(app, Some("com.slack"), &running, no_other),
            [1, 3]
        );
    }

    #[test]
    fn tells_two_apps_with_one_identifier_apart_by_their_place() {
        let xcode = Path::new("/Applications/Xcode.app");
        let beta = Path::new("/Applications/Xcode-beta.app");
        let both = [process(1, xcode, XCODE), process(2, beta, XCODE)];
        assert_eq!(processes(xcode, Some(XCODE), &both, no_other), [1]);
        assert_eq!(processes(beta, Some(XCODE), &both, no_other), [2]);

        // With the beta alone running, Xcode does not run.
        let places = |_: &str| vec![xcode.to_owned(), beta.to_owned()];
        assert!(processes(xcode, Some(XCODE), &both[1..], places).is_empty());
    }

    #[test]
    fn finds_an_app_macos_runs_from_another_place_when_it_is_the_only_one() {
        let app = Path::new("/Applications/Tool.app");
        let moved = Path::new("/private/var/folders/x/T/AppTranslocation/1/d/Tool.app");
        let running = [process(1, moved, "com.example.tool")];
        let found = |identifier, places: Vec<&Path>| {
            let places = places.into_iter().map(Path::to_owned).collect();
            processes(app, identifier, &running, |_| places)
        };
        assert_eq!(found(Some("com.example.tool"), vec![app, moved]), [1]);
        assert_eq!(found(Some("com.example.Tool"), vec![app]), [1]);
        assert!(found(Some("com.example.tool2"), vec![app]).is_empty());
        assert!(found(None, vec![app]).is_empty());
        assert!(found(Some("com.example.tool"), Vec::new()).is_empty());

        let other = Path::new("/Users/me/Downloads/Tool.app");
        assert!(found(Some("com.example.tool"), vec![app, other]).is_empty());
    }

    #[test]
    fn follows_the_link_an_app_is_listed_at() {
        let folder = Folder::new();
        let kept = folder.join("Kept/Safari.app");
        let link = folder.join("Safari.app");
        fs::create_dir_all(&kept).unwrap();
        std::os::unix::fs::symlink(&kept, &link).unwrap();

        let running = [process(1, &kept, "com.apple.Safari")];
        assert_eq!(processes(&link, None, &running, no_other), [1]);
    }
}
