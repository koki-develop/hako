//! Which of the running apps is one of the list, and how it can be made to quit.
//! No Tauri types.

use std::fs;
use std::path::{Path, PathBuf};

use super::copies;
use crate::base::items::Action;

/// The Finder, which is there for as long as the user is logged in.
const FINDER: &str = "/System/Library/CoreServices/Finder.app";

/// A process of an app, as macOS tells of it.
#[derive(Debug, Clone)]
pub struct Process {
    pub id: i32,
    pub place: Option<PathBuf>,
    pub identifier: Option<String>,
}

pub fn ids(processes: &[Process]) -> Vec<i32> {
    processes.iter().map(|process| process.id).collect()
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

/// The processes of the app at `path` with `identifier` and `names`. Two apps can have
/// the same identifier, as Xcode and its beta do, so the place tells which one runs: that
/// of the app, or one where the app keeps what it starts. macOS can also run an app from
/// a place of its own choice. Then the identifier tells, but only when no other app has
/// it: `places` gives where the apps with one are.
pub fn processes(
    path: &Path,
    identifier: Option<&str>,
    names: &[String],
    running: &[Process],
    places: impl FnOnce(&str) -> Vec<PathBuf>,
) -> Vec<Process> {
    let own = real(path);
    let is_kept = |place: &Path| {
        identifier.is_some_and(|identifier| copies::is_kept_by(identifier, names, place))
    };
    // macOS takes no notice of upper and lower case in identifiers.
    let is_named = |process: &Process| {
        identifier
            .zip(process.identifier.as_deref())
            .is_some_and(|(one, other)| one.eq_ignore_ascii_case(other))
    };
    let having = |is_one: &dyn Fn(&Process) -> bool| -> Vec<Process> {
        running.iter().filter(|one| is_one(one)).cloned().collect()
    };

    let here = having(&|process| {
        process
            .place
            .as_deref()
            .is_some_and(|at| real(at) == own || is_named(process) && is_kept(at))
    });
    let Some(identifier) = identifier.filter(|_| here.is_empty()) else {
        return here;
    };
    let named = having(&is_named);
    if named.is_empty() {
        return named;
    }
    let places = places(identifier);
    // With no place at all, macOS cannot tell.
    let is_the_only_one = !places.is_empty()
        && places
            .iter()
            .all(|place| real(place) == own || copies::is_translocated(place) || is_kept(place));
    if !is_the_only_one {
        for place in named.iter().filter_map(|process| process.place.as_deref()) {
            log::info!(
                "the {identifier} that runs is not taken for {}: {}, of {} places macOS knows",
                path.display(),
                place.display(),
                places.len()
            );
        }
        return Vec::new();
    }
    named
}

/// The processes of the apps inside the one at `path`, and inside those that run as
/// `own`: the helpers of an app are in the one it keeps elsewhere.
pub fn helpers(path: &Path, own: &[Process], running: &[Process]) -> Vec<Process> {
    let bundles: Vec<&Path> = std::iter::once(path)
        .chain(own.iter().filter_map(|process| process.place.as_deref()))
        .collect();
    running
        .iter()
        .filter(|process| !own.iter().any(|one| one.id == process.id))
        .filter(|process| {
            process
                .place
                .as_deref()
                .is_some_and(|place| bundles.iter().any(|bundle| place.starts_with(bundle)))
        })
        .cloned()
        .collect()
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

    /// Where Discord is on a Mac, as macOS tells: the one people open, the one that this
    /// starts, and a spare of the first.
    const DISCORD: [&str; 3] = [
        "/Applications/Discord.app",
        "/Users/me/Library/Application Support/discord/app-0.0.429/Discord.app",
        "/Users/me/Library/Application Support/discord/app-0.0.429/launcher/Discord.app",
    ];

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

    fn discord(running: &[Process], places: &[&str]) -> Vec<i32> {
        let names = ["Discord".to_owned()];
        let places = places.iter().map(PathBuf::from).collect();
        let app = Path::new(DISCORD[0]);
        ids(&processes(
            app,
            Some("com.hnc.Discord"),
            &names,
            running,
            |_| places,
        ))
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
        let own = processes(app, Some("com.slack"), &[], &running, no_other);
        assert_eq!(ids(&own), [1, 3]);
        assert_eq!(ids(&helpers(app, &own, &running)), [4]);
    }

    #[test]
    fn finds_an_app_that_runs_from_its_own_folder() {
        let body = Path::new(DISCORD[1]);
        let helper = body.join("Contents/Frameworks/Discord Helper.app");
        let running = [
            process(1, body, "com.hnc.Discord"),
            process(2, &helper, "com.hnc.Discord.helper"),
        ];
        assert_eq!(discord(&running, &DISCORD), [1]);
        let app = Path::new(DISCORD[0]);
        assert_eq!(ids(&helpers(app, &running[..1], &running)), [2]);

        // Other copies change nothing, nor does the one that started it.
        let copies = [
            "/Users/me/.Trash/Discord.app",
            "/Users/me/Downloads/Discord.app",
        ];
        assert_eq!(discord(&running, &[&DISCORD[..], &copies].concat()), [1]);
        let both = [process(3, app, "com.hnc.Discord"), running[0].clone()];
        assert_eq!(discord(&both, &DISCORD), [3, 1]);
    }

    #[test]
    fn finds_an_app_macos_runs_from_another_place_beside_the_one_it_keeps() {
        let moved = Path::new("/private/var/folders/x/T/AppTranslocation/1/d/Discord.app");
        let running = [process(1, moved, "com.hnc.Discord")];
        assert_eq!(discord(&running, &DISCORD), [1]);
    }

    #[test]
    fn takes_no_other_app_for_one_that_runs_from_its_own_folder() {
        for (place, identifier) in [
            // In the folder of the app, but another one.
            (DISCORD[1], "com.hnc.DiscordCanary"),
            // What another app installed.
            (
                "/Users/me/Library/Application Support/Steam/steamapps/common/Discord/Discord.app",
                "com.hnc.Discord",
            ),
            ("/Users/me/Downloads/Discord.app", "com.hnc.Discord"),
        ] {
            let running = [process(1, Path::new(place), identifier)];
            assert!(
                discord(&running, &[DISCORD[0], place]).is_empty(),
                "{identifier} at {place}"
            );
        }
    }

    #[test]
    fn tells_two_apps_with_one_identifier_apart_by_their_place() {
        let xcode = Path::new("/Applications/Xcode.app");
        let beta = Path::new("/Applications/Xcode-beta.app");
        let both = [process(1, xcode, XCODE), process(2, beta, XCODE)];
        let found = |app, running, places: &[&Path]| {
            let places = places.iter().map(|&place| place.to_owned()).collect();
            let names = ["Xcode".to_owned()];
            ids(&processes(app, Some(XCODE), &names, running, |_| places))
        };
        assert_eq!(found(xcode, &both, &[]), [1]);
        assert_eq!(found(beta, &both, &[]), [2]);

        // With the beta alone running, Xcode does not run.
        assert!(found(xcode, &both[1..], &[xcode, beta]).is_empty());
    }

    #[test]
    fn finds_an_app_macos_runs_from_another_place_when_it_is_the_only_one() {
        let app = Path::new("/Applications/Tool.app");
        let moved = Path::new("/private/var/folders/x/T/AppTranslocation/1/d/Tool.app");
        let running = [process(1, moved, "com.example.tool")];
        let found = |identifier, places: Vec<&Path>| {
            let places = places.into_iter().map(Path::to_owned).collect();
            ids(&processes(app, identifier, &[], &running, |_| places))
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
        assert_eq!(ids(&processes(&link, None, &[], &running, no_other)), [1]);
    }
}
