//! The folders an app names after itself rather than after its identifier, as Slack
//! does with "Application Support/Slack". A name alone is no proof, so one is taken
//! only where people wrote down that it is of this app: in the `zap` stanzas of
//! Homebrew's casks. The table made of them leaves out what other casks use too. Here
//! the rest is checked: that the app is the one of the cask, that the folder has its
//! name, and that no other app on this Mac may use it. No Tauri types.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use super::leftovers::{self, Known, Registry, children, name};

/// What a cask says of its one app.
#[derive(Debug, Deserialize)]
pub struct Cask {
    /// The name of the app's file.
    pub app: String,
    pub identifiers: Vec<String>,
    /// The folders and files, from ~/Library on.
    pub places: Vec<String>,
    pub editions: Vec<Edition>,
}

/// Another edition of an app, such as a beta, which may use the same places.
#[derive(Debug, Deserialize)]
pub struct Edition {
    /// The names of the files of its apps, or none when the cask does not tell them.
    pub apps: Vec<String>,
    pub identifiers: Vec<String>,
}

/// The places of `app` under `home` that `casks` tell of. `installed` are the apps
/// Hako lists, as macOS may not know one of them. Once the app is `gone`, macOS need not
/// know it.
pub fn of(
    app: &Known,
    home: &Path,
    casks: &[Cask],
    installed: &[Known],
    registry: &impl Registry,
    gone: bool,
) -> Vec<PathBuf> {
    let Some(identifier) = app
        .identifier
        .as_deref()
        .filter(|identifier| leftovers::is_alone(app, identifier, home, registry, gone))
    else {
        return Vec::new();
    };
    let file = app.path.file_name().and_then(|name| name.to_str());
    let is_other = |place: &Path| leftovers::counts(place, app, home, registry);
    let mut found: Vec<PathBuf> = casks
        .iter()
        .filter(|cask| file.is_some_and(|file| is_alike(file, &cask.app)))
        .filter(|cask| has(&cask.identifiers, identifier))
        .filter(|cask| {
            !cask.editions.iter().any(|edition| {
                edition
                    .identifiers
                    .iter()
                    .filter(|other| !other.eq_ignore_ascii_case(identifier))
                    .flat_map(|other| registry.places(other))
                    .any(|place| is_other(&place) && !is_updater(&place, edition, home))
            })
        })
        .flat_map(|cask| &cask.places)
        .filter(|place| {
            let folder = place.rsplit('/').next().unwrap_or_default();
            app.names.iter().any(|name| is_alike(name, folder))
                && !installed
                    .iter()
                    .filter(|other| is_other(&other.path) && !other.path.starts_with("/System"))
                    .flat_map(|other| &other.names)
                    .any(|name| is_or_continues(name, folder))
        })
        .filter_map(|place| find(&home.join("Library"), place))
        .filter(|place| !place.is_symlink())
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether the app at `place`, which has an identifier that the cask of `edition` names, is
/// not that edition but what updates it: Chrome and Edge have one in ~/Library that is of
/// all their editions, and stays when the last of them goes. The edition itself is told
/// by its name there, should someone have put it there.
fn is_updater(place: &Path, edition: &Edition, home: &Path) -> bool {
    let is_kept = place.starts_with(home.join("Library")) || place.starts_with("/Library");
    let file = name(place).unwrap_or_default();
    is_kept && !edition.apps.is_empty() && !edition.apps.iter().any(|app| is_alike(app, file))
}

fn has(identifiers: &[String], identifier: &str) -> bool {
    identifiers
        .iter()
        .any(|one| one.eq_ignore_ascii_case(identifier))
}

/// The text as macOS compares the names of files: without regard to upper and lower
/// case, and to how an accent is written.
fn folded(text: &str) -> String {
    text.nfc().flat_map(char::to_lowercase).collect()
}

fn is_alike(one: &str, two: &str) -> bool {
    folded(one) == folded(two)
}

/// Whether `name` is `folder`, or goes on after it with a new word, as "Zed Nightly"
/// does after "Zed" and "Archive Utility" does not after "Arc".
fn is_or_continues(name: &str, folder: &str) -> bool {
    folded(name)
        .strip_prefix(&folded(folder))
        .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
}

/// The file at `place` in `library`, by the name it has there.
fn find(library: &Path, place: &str) -> Option<PathBuf> {
    place
        .split('/')
        .try_fold(library.to_owned(), |folder, part| {
            children(&folder)
                .into_iter()
                .find(|child| name(child).is_some_and(|name| is_alike(name, part)))
        })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::leftovers::tests::Mac;
    use super::*;

    /// `editions` are the file of each app, or nothing, and its identifiers.
    fn cask(
        app: &str,
        identifiers: &[&str],
        places: &[&str],
        editions: &[(&str, &[&str])],
    ) -> Cask {
        let owned = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect();
        Cask {
            app: app.to_owned(),
            identifiers: owned(identifiers),
            places: owned(places),
            editions: editions
                .iter()
                .map(|(app, identifiers)| Edition {
                    apps: owned(if app.is_empty() {
                        &[]
                    } else {
                        std::slice::from_ref(app)
                    }),
                    identifiers: owned(identifiers),
                })
                .collect(),
        }
    }

    fn casks() -> Vec<Cask> {
        vec![
            cask(
                "Slack.app",
                &["com.tinyspeck.slackmacgap"],
                &["Application Support/Slack", "Logs/Slack"],
                &[("Slack.app", &["com.tinyspeck.slackmacgap"])],
            ),
            cask(
                "Slack.app",
                &["com.tinyspeck.slackmacgap"],
                &["Application Support/Slack"],
                &[("Slack.app", &["com.tinyspeck.slackmacgap"])],
            ),
            cask(
                "Visual Studio Code.app",
                &["com.microsoft.VSCode"],
                &["Application Support/Code"],
                &[(
                    "Visual Studio Code - Insiders.app",
                    &["com.microsoft.VSCodeInsiders"],
                )],
            ),
            cask(
                "Google Chrome.app",
                &["com.google.Chrome", "com.google.Keystone"],
                &[
                    "Application Support/Google/Chrome",
                    "Logs/GoogleSoftwareUpdateAgent.log",
                ],
                &[(
                    "Google Chrome Canary.app",
                    &["com.google.Chrome.canary", "com.google.Keystone"],
                )],
            ),
            cask(
                "Firefox.app",
                &["org.mozilla.firefox"],
                &["Application Support/Firefox"],
                &[
                    ("Firefox.app", &["org.mozilla.firefox"]),
                    ("", &["org.mozilla.firefoxdeveloperedition"]),
                ],
            ),
            cask(
                "Firefox Developer Edition.app",
                &["org.mozilla.firefoxdeveloperedition"],
                &["Application Support/Firefox"],
                &[("Firefox.app", &["org.mozilla.firefox"])],
            ),
            cask(
                "Zed.app",
                &["dev.zed.Zed"],
                &["Application Support/Zed"],
                &[],
            ),
            cask(
                "Arc.app",
                &["company.thebrowser.Browser"],
                &["Application Support/Arc"],
                &[],
            ),
            cask(
                "diri.app",
                &["com.diri"],
                &["Application Support/Dirijor"],
                &[],
            ),
        ]
    }

    /// The places found of the app, while the `others` are listed too.
    fn found(mac: &Mac, app: &Known, others: &[Known]) -> Vec<String> {
        let found = of(app, mac.home.path(), &casks(), others, mac, false);
        let identifier = app.identifier.as_deref().unwrap_or_default();
        mac.names(
            found
                .iter()
                .filter(|place| leftovers::measured(place, identifier).is_ok()),
        )
    }

    #[test]
    fn finds_the_folders_a_cask_tells_of_whatever_the_case_of_their_names() {
        let mut mac = Mac::new();
        let slack = mac.install("Applications/Slack.app", "com.tinyspeck.slackmacgap");
        mac.has(&[
            "Application Support/slack/x",
            "Logs/Slack/x",
            "Caches/Slack/x",
        ]);
        assert_eq!(
            found(&mac, &slack, std::slice::from_ref(&slack)),
            ["Application Support/slack", "Logs/Slack"]
        );
    }

    #[test]
    fn finds_none_while_another_app_has_the_identifier_or_macos_does_not_know_the_app() {
        let mut mac = Mac::new();
        let slack = mac.install("Applications/Slack.app", "com.tinyspeck.slackmacgap");
        mac.has(&["Application Support/Slack/x"]);
        assert_eq!(found(&mac, &slack, &[]).len(), 1);
        // Where Hako lists no apps.
        mac.install("Downloads/Chat.app", "com.tinyspeck.slackmacgap");
        assert!(found(&mac, &slack, &[]).is_empty());
        mac.apps.clear();
        assert!(found(&mac, &slack, &[]).is_empty());
        assert_eq!(
            of(&slack, mac.home.path(), &casks(), &[], &mac, true).len(),
            1
        );
    }

    #[test]
    fn finds_a_folder_named_as_the_app_calls_itself() {
        let mut mac = Mac::new();
        let mut code = mac.install(
            "Applications/Visual Studio Code.app",
            "com.microsoft.VSCode",
        );
        mac.has(&["Application Support/Code/x"]);
        assert!(found(&mac, &code, &[]).is_empty());
        code.names.push("Code".to_owned());
        assert_eq!(found(&mac, &code, &[]), ["Application Support/Code"]);
    }

    #[test]
    fn leaves_the_folders_of_companies_updaters_and_other_names() {
        let mut mac = Mac::new();
        let mut chrome = mac.install("Applications/Google Chrome.app", "com.google.Chrome");
        chrome.names.push("Chrome".to_owned());
        let diri = mac.install("Applications/diri.app", "com.diri");
        mac.has(&[
            "Application Support/Google/Chrome/x",
            "Application Support/Google/Chrome Canary/x",
            "Application Support/Google/GoogleUpdater/x",
            "Application Support/Dirijor/x",
            "Logs/GoogleSoftwareUpdateAgent.log",
        ]);
        assert_eq!(
            found(&mac, &chrome, &[]),
            ["Application Support/Google/Chrome"]
        );
        assert!(found(&mac, &diri, &[]).is_empty());
    }

    #[test]
    fn takes_an_app_for_that_of_the_cask_only_by_both_its_file_and_its_identifier() {
        let mut mac = Mac::new();
        // A web app that Chrome made.
        let web = mac.install("Applications/Slack.app", "com.google.Chrome.app.slack");
        let renamed = mac.install("Applications/Slack 2.app", "com.tinyspeck.slackmacgap");
        let renamed = Known {
            names: vec!["Slack".to_owned()],
            ..renamed
        };
        mac.has(&["Application Support/Slack/x"]);
        assert!(found(&mac, &web, &[]).is_empty());
        assert!(found(&mac, &renamed, &[]).is_empty());
        assert!(found(&mac, &Known::default(), &[]).is_empty());
    }

    #[test]
    fn leaves_a_folder_that_another_edition_uses() {
        let mut mac = Mac::new();
        let firefox = mac.install("Applications/Firefox.app", "org.mozilla.firefox");
        mac.has(&["Application Support/Firefox/x"]);
        assert_eq!(found(&mac, &firefox, &[]), ["Application Support/Firefox"]);

        let mut developer = mac.install(
            "Applications/Firefox Developer Edition.app",
            "org.mozilla.firefoxdeveloperedition",
        );
        developer.names.push("Firefox".to_owned());
        assert!(found(&mac, &firefox, &[]).is_empty());
        assert!(found(&mac, &developer, &[]).is_empty());
    }

    /// As the updaters of Chrome and Edge are.
    #[test]
    fn takes_an_updater_in_a_library_for_no_edition() {
        let support = "Application Support/Google/Chrome";
        for (path, identifier, is_left) in [
            (
                "Library/Application Support/Google/GoogleUpdater/1/GoogleUpdater.app",
                "com.google.Keystone",
                false,
            ),
            // Put there as the apps that Steam and JetBrains Toolbox install are.
            (
                "Library/Application Support/Toolbox/Google Chrome Canary.app",
                "com.google.Chrome.canary",
                true,
            ),
            (
                "Library/Mine/google chrome canary.app",
                "com.google.Chrome.canary",
                true,
            ),
            // Elsewhere it counts under any name.
            ("Applications/Canary.app", "com.google.Chrome.canary", true),
            ("Downloads/Updater.app", "com.google.Keystone", true),
        ] {
            let mut mac = Mac::new();
            let mut chrome = mac.install("Applications/Google Chrome.app", "com.google.Chrome");
            chrome.names.push("Chrome".to_owned());
            mac.has(&[&format!("{support}/x")]);
            assert_eq!(found(&mac, &chrome, &[]), [support]);

            mac.install(path, identifier);
            assert_eq!(found(&mac, &chrome, &[]).is_empty(), is_left, "{path}");
        }

        // One of which the cask tells no name.
        let mut mac = Mac::new();
        let firefox = mac.install("Applications/Firefox.app", "org.mozilla.firefox");
        mac.has(&["Application Support/Firefox/x"]);
        mac.install(
            "Library/Mine/Firefox Developer Edition.app",
            "org.mozilla.firefoxdeveloperedition",
        );
        assert!(found(&mac, &firefox, &[]).is_empty());
    }

    #[test]
    fn leaves_a_folder_that_an_app_of_that_name_may_use() {
        let mut mac = Mac::new();
        let zed = mac.install("Applications/Zed.app", "dev.zed.Zed");
        mac.has(&["Application Support/Zed/x"]);
        for (path, names, is_left) in [
            ("Applications/Zed Nightly.app", ["Zed Nightly"], true),
            ("Applications/Zed-beta.app", ["Zed-beta"], true),
            ("Applications/Other.app", ["ZED"], true),
            ("Applications/Zedis.app", ["Zedis"], false),
            ("Applications/My Zed.app", ["My Zed"], false),
            (".Trash/Zed Nightly.app", ["Zed Nightly"], false),
            (
                "Applications/Zed.app/Contents/Zed Helper.app",
                ["Zed Helper"],
                false,
            ),
        ] {
            let other = Known {
                path: mac.home.join(path),
                names: names.map(str::to_owned).to_vec(),
                ..Known::default()
            };
            assert_eq!(found(&mac, &zed, &[other]).is_empty(), is_left, "{path}");
        }
    }

    #[test]
    fn takes_no_notice_of_the_apps_of_macos() {
        let mut mac = Mac::new();
        let arc = mac.install("Applications/Arc.app", "company.thebrowser.Browser");
        mac.has(&["Application Support/Arc/x"]);
        let system = Known {
            path: "/System/Library/CoreServices/Applications/Arc Utility.app".into(),
            names: vec!["Arc Utility".to_owned()],
            ..Known::default()
        };
        assert_eq!(found(&mac, &arc, &[system]), ["Application Support/Arc"]);
    }

    #[test]
    fn leaves_a_folder_that_is_a_link_or_has_another_app_in_it() {
        let mut mac = Mac::new();
        let slack = mac.install("Applications/Slack.app", "com.tinyspeck.slackmacgap");
        mac.has(&[
            "Application Support/Slack/Other.app/Contents/x",
            "Elsewhere/x",
        ]);
        let library = mac.home.join("Library");
        fs::create_dir(library.join("Logs")).unwrap();
        std::os::unix::fs::symlink(library.join("Elsewhere"), library.join("Logs/Slack")).unwrap();
        assert!(found(&mac, &slack, &[]).is_empty());
    }
}
