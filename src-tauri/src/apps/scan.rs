//! Looking for apps on disk: where, and what each one is called. No Tauri
//! types.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::catalog::App;
use crate::icons::Changed;
use crate::items::Item;

/// A place apps are looked for.
#[derive(Debug)]
pub enum Location {
    /// The apps in a folder, and in the folders inside it (Utilities, say),
    /// but not further down.
    Folder(PathBuf),
    /// One app.
    App(PathBuf),
}

/// Where apps are looked for: the three Applications folders, the apps macOS
/// keeps in CoreServices, and the Finder. Spotlight is not asked.
pub fn locations(home: Option<&Path>) -> Vec<Location> {
    let mut locations = vec![
        Location::Folder("/Applications".into()),
        Location::Folder("/System/Applications".into()),
    ];
    if let Some(home) = home {
        locations.push(Location::Folder(home.join("Applications")));
    }
    locations.push(Location::Folder(
        "/System/Library/CoreServices/Applications".into(),
    ));
    locations.push(Location::App(
        "/System/Library/CoreServices/Finder.app".into(),
    ));
    locations
}

/// Where the apps in `locations` are, each once. A location that does not exist is
/// skipped.
pub fn places(locations: &[Location]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let bundles = locations.iter().flat_map(|location| match location {
        Location::Folder(folder) => bundles_in(folder),
        Location::App(path) if is_bundle(path) => vec![path.clone()],
        Location::App(_) => Vec::new(),
    });
    bundles
        // Links to the same app, such as /Applications/Safari.app, which macOS
        // points at the copy it keeps elsewhere, count once.
        .filter(|path| fs::canonicalize(path).is_ok_and(|real| seen.insert(real)))
        .collect()
}

/// The apps in `locations`, named by `display_name`, with the
/// items they are listed as in the look the list numbers `look`. Hako itself is left out: `own` is its
/// identifier, which tells it from any other app wherever it is, whatever its
/// file is called and wherever the Hako that runs was started from.
pub fn collect(
    locations: &[Location],
    own: &str,
    display_name: impl Fn(&Path) -> String,
    look: u64,
) -> Vec<(App, Item)> {
    let mut apps = Vec::new();
    for path in places(locations) {
        let info = info(&path);
        if info.identifier.as_deref() == Some(own) {
            continue;
        }
        apps.push(App::new(
            path.clone(),
            &display_name(&path),
            &with_file_name(info.names, &path),
            changed(&path),
            look,
        ));
    }
    apps
}

/// The apps in `folder` and in the folders directly inside it, but not the
/// hidden ones. What is inside an app is never looked at.
fn bundles_in(folder: &Path) -> Vec<PathBuf> {
    let mut bundles = Vec::new();
    for path in children(folder) {
        if is_bundle(&path) {
            bundles.push(path);
        } else if path.is_dir() {
            bundles.extend(children(&path).into_iter().filter(|path| is_bundle(path)));
        }
    }
    bundles
}

/// What is in `folder`, but not what has a name that starts with a dot, which
/// the Finder hides: an app put there under such a name is not for people to
/// open.
fn children(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| !entry.file_name().as_encoded_bytes().starts_with(b"."))
        .map(|entry| entry.path())
        .collect()
}

fn is_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "app") && path.is_dir()
}

/// When the app last changed in the ways that tell its icon may have: its
/// folder and its Info.plist. macOS reads the icon again when the folder
/// changes, which setting or removing a custom icon does, and so do an update
/// that replaces the app and the end of a copy that keeps the times of the
/// original, as the Finder's does. An update that rewrites the Info.plist in
/// place leaves the folder as it was.
fn changed(app: &Path) -> Changed {
    let modified = |path: &Path| {
        fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    };
    Changed {
        folder: modified(app),
        info_plist: modified(&app.join("Contents/Info.plist")),
    }
}

/// What an app says of itself in its Info.plist: nothing when it cannot be
/// read.
#[derive(Default)]
struct Info {
    identifier: Option<String>,
    /// The names the app gives itself. They are the English names: the
    /// Japanese ones live in its localizations.
    names: Vec<String>,
}

/// The identifier of the app at `path`, if it says one.
pub fn identifier(app: &Path) -> Option<String> {
    info(app).identifier
}

/// The names of the app at `path`: that of its file, and the ones it gives itself.
pub fn names(app: &Path) -> Vec<String> {
    with_file_name(info(app).names, app)
}

fn with_file_name(mut names: Vec<String>, app: &Path) -> Vec<String> {
    names.extend(
        app.file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::to_owned),
    );
    names
}

fn info(app: &Path) -> Info {
    let Ok(plist::Value::Dictionary(info)) =
        plist::Value::from_file(app.join("Contents/Info.plist"))
    else {
        return Info::default();
    };
    let text = |key| info.get(key)?.as_string().map(str::to_owned);
    Info {
        identifier: text("CFBundleIdentifier"),
        names: ["CFBundleDisplayName", "CFBundleName"]
            .into_iter()
            .filter_map(text)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::apps::catalog::Catalog;
    use crate::apps::testing::no_icons;
    use crate::search::Searchable;
    use crate::testing::Folder;

    /// The identifier of Hako itself in these tests.
    const OWN: &str = "com.example.hako";

    fn make_app(path: &Path) {
        fs::create_dir_all(path.join("Contents")).unwrap();
    }

    /// An app whose Info.plist has these keys, each with its string.
    fn make_app_with(path: &Path, info: &[(&str, &str)]) {
        make_app(path);
        let keys: String = info
            .iter()
            .map(|(key, value)| format!("<key>{key}</key><string>{value}</string>"))
            .collect();
        fs::write(
            path.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>{keys}</dict></plist>"#
            ),
        )
        .unwrap();
    }

    fn file_name(path: &Path) -> String {
        path.file_name().unwrap().to_string_lossy().into_owned()
    }

    /// The file names of what `locations` collects, sorted.
    fn collected(locations: &[Location]) -> Vec<String> {
        let mut names: Vec<String> = collect(locations, OWN, file_name, 0)
            .iter()
            .map(|(app, _)| file_name(&app.path))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn collects_apps_and_the_apps_one_folder_down() {
        let folder = Folder::new();
        make_app(&folder.join("A.app"));
        make_app(&folder.join("Utilities/B.app"));
        make_app(&folder.join("Deep/Deeper/C.app"));
        make_app(&folder.join("A.app/Contents/Inner.app"));
        fs::write(folder.join("Notes.txt"), "").unwrap();

        assert_eq!(
            collected(&[Location::Folder(folder.path().to_owned())]),
            ["A.app", "B.app"]
        );
    }

    #[test]
    fn takes_one_app_and_skips_locations_that_do_not_exist() {
        let core = Folder::new();
        make_app(&core.join("Finder.app"));
        make_app(&core.join("Other.app"));

        let locations = [
            Location::Folder(core.join("missing")),
            Location::App(core.join("Finder.app")),
            Location::App(core.join("Missing.app")),
        ];
        assert_eq!(collected(&locations), ["Finder.app"]);
    }

    #[test]
    fn counts_links_to_the_same_app_once() {
        let folder = Folder::new();
        let elsewhere = Folder::new();
        make_app(&elsewhere.join("Safari.app"));
        std::os::unix::fs::symlink(elsewhere.join("Safari.app"), folder.join("Safari.app"))
            .unwrap();

        let locations = [
            Location::Folder(folder.path().to_owned()),
            Location::Folder(elsewhere.path().to_owned()),
        ];
        assert_eq!(collected(&locations), ["Safari.app"]);
    }

    #[test]
    fn leaves_out_hako_itself_whatever_its_file_is_called() {
        let folder = Folder::new();
        let info = [("CFBundleIdentifier", OWN), ("CFBundleName", "Hako")];
        make_app_with(&folder.join("Hako.app"), &info);
        make_app_with(&folder.join("Utilities/Box.app"), &info);
        make_app(&folder.join("Other.app"));

        assert_eq!(
            collected(&[Location::Folder(folder.path().to_owned())]),
            ["Other.app"]
        );
    }

    #[test]
    fn keeps_another_app_that_is_called_hako() {
        let folder = Folder::new();
        make_app_with(
            &folder.join("Hako.app"),
            &[
                ("CFBundleIdentifier", "com.example.another"),
                ("CFBundleName", "Hako"),
            ],
        );

        assert_eq!(
            collected(&[Location::Folder(folder.path().to_owned())]),
            ["Hako.app"]
        );
    }

    #[test]
    fn keeps_an_app_that_does_not_say_its_identifier() {
        let folder = Folder::new();
        make_app(&folder.join("Bare.app"));
        make_app_with(&folder.join("Named.app"), &[("CFBundleName", "Hako")]);
        make_app(&folder.join("Broken.app"));
        fs::write(folder.join("Broken.app/Contents/Info.plist"), "<plist>").unwrap();

        assert_eq!(
            collected(&[Location::Folder(folder.path().to_owned())]),
            ["Bare.app", "Broken.app", "Named.app"]
        );
    }

    #[test]
    fn leaves_out_hidden_apps_and_the_apps_in_hidden_folders() {
        let folder = Folder::new();
        make_app(&folder.join(".Hidden.app"));
        make_app(&folder.join("Utilities/.Hidden.app"));
        make_app(&folder.join(".Tools/Inside.app"));
        make_app(&folder.join("Utilities/Shown.app"));

        assert_eq!(
            collected(&[Location::Folder(folder.path().to_owned())]),
            ["Shown.app"]
        );
    }

    #[test]
    fn looks_in_the_applications_folders_coreservices_and_the_finder() {
        let paths: Vec<String> = locations(Some(Path::new("/Users/koki")))
            .iter()
            .map(|location| format!("{location:?}"))
            .collect();
        assert_eq!(
            paths,
            [
                r#"Folder("/Applications")"#,
                r#"Folder("/System/Applications")"#,
                r#"Folder("/Users/koki/Applications")"#,
                r#"Folder("/System/Library/CoreServices/Applications")"#,
                r#"App("/System/Library/CoreServices/Finder.app")"#,
            ]
        );
    }

    #[test]
    fn finds_apps_by_the_names_in_their_info_plist() {
        let folder = Folder::new();
        make_app_with(
            &folder.join("Notes.app"),
            &[
                ("CFBundleName", "Notes"),
                ("CFBundleDisplayName", "Notes Display"),
            ],
        );

        let apps = collect(
            &[Location::Folder(folder.path().to_owned())],
            OWN,
            |_| "メモ".to_owned(),
            0,
        );
        let catalog = Catalog::new(no_icons());
        catalog.list(apps);
        for query in ["メモ", "notes", "display", "めも"] {
            let names: Vec<String> = catalog
                .search(query)
                .into_iter()
                .map(|item| item.name().to_owned())
                .collect();
            assert_eq!(names, ["メモ"], "{query}");
        }
    }

    #[test]
    fn finds_an_app_by_its_file_name_when_its_names_differ() {
        let folder = Folder::new();
        make_app_with(
            &folder.join("Visual Studio Code.app"),
            &[("CFBundleName", "Code")],
        );

        let apps = collect(
            &[Location::Folder(folder.path().to_owned())],
            OWN,
            |_| "Code".to_owned(),
            0,
        );
        let catalog = Catalog::new(no_icons());
        catalog.list(apps);
        let names: Vec<String> = catalog
            .search("visual")
            .into_iter()
            .map(|item| item.name().to_owned())
            .collect();
        assert_eq!(names, ["Code"]);
    }

    /// The address of the icon of the one app in `folder`.
    fn icon_address(folder: &Folder) -> String {
        let catalog = Catalog::new(no_icons());
        catalog.list(collect(
            &[Location::Folder(folder.path().to_owned())],
            OWN,
            |_| "App".to_owned(),
            0,
        ));
        catalog.search("app")[0].icon().to_owned()
    }

    fn set_modified(path: &Path, seconds: u64) {
        fs::File::open(path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap();
    }

    /// An app whose Info.plist and folder last changed `seconds` after 1970.
    fn make_app_changed_at(path: &Path, seconds: u64) {
        make_app(path);
        fs::write(path.join("Contents/Info.plist"), "").unwrap();
        set_modified(&path.join("Contents/Info.plist"), seconds);
        set_modified(path, seconds);
    }

    #[test]
    fn gives_an_app_another_icon_address_when_its_folder_changes() {
        let folder = Folder::new();
        let app = folder.join("Notes.app");
        make_app_changed_at(&app, 1_000);
        let before = icon_address(&folder);
        assert!(
            before.ends_with("?v=1000000000000.1000000000000.0"),
            "{before}"
        );

        // As when a custom icon is set or removed, or a copy of the app is
        // finished and its folder gets the time of the original back.
        set_modified(&app, 2_000);

        let after = icon_address(&folder);
        assert!(
            after.ends_with("?v=2000000000000.1000000000000.0"),
            "{after}"
        );
    }

    #[test]
    fn gives_an_app_another_icon_address_when_its_info_plist_is_rewritten() {
        let folder = Folder::new();
        let app = folder.join("Notes.app");
        make_app_changed_at(&app, 1_000);

        set_modified(&app.join("Contents/Info.plist"), 2_000);

        let after = icon_address(&folder);
        assert!(
            after.ends_with("?v=1000000000000.2000000000000.0"),
            "{after}"
        );
    }
}
