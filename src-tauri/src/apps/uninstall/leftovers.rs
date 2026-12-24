//! Which files belong to an app, and to it alone: what goes to the Trash with it. A
//! file that stays costs some space, while one of another app that goes takes its
//! settings, so whatever is in doubt stays. No Tauri types.
//!
//! An app is told by its identifier, as the name of a folder is no proof: other tools
//! share names. Folders that apps name otherwise are left to `zap.rs`.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::super::copies;

/// An app as its bundle tells of it, read before it is moved.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub path: PathBuf,
    pub identifier: Option<String>,
    /// Its names: that of its file, and the ones it gives itself.
    pub names: Vec<String>,
    /// The identifiers of the helpers inside it.
    pub helpers: Vec<String>,
}

/// What macOS knows of the apps on this Mac.
pub trait Registry {
    /// Where the apps with `identifier` are.
    fn places(&self, identifier: &str) -> Vec<PathBuf>;
    /// Whether nothing can be written there, as on a disk image that is open.
    fn is_read_only(&self, place: &Path) -> bool;
}

/// A file or folder that goes with an app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    pub place: PathBuf,
    /// How much of the disk it takes, when that can be told without macOS asking the
    /// user.
    pub size: Option<u64>,
}

/// Where the files of an app are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leftovers {
    /// What starts something of the app at login.
    pub agents: Vec<PathBuf>,
    pub others: Vec<PathBuf>,
}

/// Where in ~/Library a folder or file has an identifier for its name, and what
/// follows it there. https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/MacOSXDirectories/MacOSXDirectories.html
const NAMED: [(&str, &str); 11] = [
    ("Application Support", ""),
    ("Application Scripts", ""),
    ("Caches", ""),
    ("Containers", ""),
    ("Cookies", ".binarycookies"),
    ("HTTPStorages", ""),
    ("HTTPStorages", ".binarycookies"),
    ("Logs", ""),
    ("Preferences", ".plist"),
    ("Saved Application State", ".savedState"),
    ("WebKit", ""),
];

/// macOS asks the user before another app reads what is in one of these.
const CONTAINERS: &str = "Containers";

/// Where the settings for this Mac alone are, named "<identifier>.<UUID>.plist".
const BY_HOST: &str = "Preferences/ByHost";

/// What Squirrel, which many apps update themselves with, adds to the identifier.
const UPDATER: &str = ".ShipIt";

/// The identifiers that apps have from the kit they are made with.
const SHARED: [&str; 2] = ["com.github.electron", "io.nwjs.nwjs"];

/// The files of `app` under `home`, by their names alone: what is in them is looked at
/// by [`measured`], which can take a while. Once the app is `gone`, macOS need not know
/// it.
pub fn of(app: &Known, home: &Path, registry: &impl Registry, gone: bool) -> Leftovers {
    let Some(identifier) = app.identifier.as_deref().filter(|id| tells_an_app(id)) else {
        return Leftovers::default();
    };
    if !is_alone(app, identifier, home, registry, gone) {
        return Leftovers::default();
    }
    let library = home.join("Library");

    let mut identifiers = vec![identifier.to_owned(), format!("{identifier}{UPDATER}")];
    identifiers.extend(
        app.helpers
            .iter()
            .filter(|helper| is_within(helper, identifier))
            .filter(|helper| {
                !registry
                    .places(helper)
                    .iter()
                    .any(|place| is_another(place, app, identifier, home, registry))
            })
            .cloned(),
    );

    let mut others = Vec::new();
    for (folder, suffix) in NAMED {
        let wanted: HashSet<String> = identifiers
            .iter()
            .map(|identifier| format!("{identifier}{suffix}").to_lowercase())
            .collect();
        for place in children(&library.join(folder)) {
            if name(&place).is_some_and(|name| wanted.contains(&name.to_lowercase())) {
                others.push(place);
            }
        }
    }
    for place in children(&library.join(BY_HOST)) {
        let is_own = name(&place)
            .and_then(|name| name.strip_suffix(".plist")?.rsplit_once('.'))
            .is_some_and(|(of, host)| {
                is_uuid(host) && identifiers.iter().any(|one| one.eq_ignore_ascii_case(of))
            });
        if is_own {
            others.push(place);
        }
    }
    // A link is not followed, and may lead to something of the user's.
    others.retain(|place| !place.is_symlink());
    Leftovers {
        agents: agents(app, &library),
        others,
    }
}

/// Whether macOS knows the app, and no other one with its `identifier`, which would go on
/// using the files.
pub fn is_alone(
    app: &Known,
    identifier: &str,
    home: &Path,
    registry: &impl Registry,
    gone: bool,
) -> bool {
    let mut is_known = gone;
    for place in registry.places(identifier) {
        if is_same(&place, &app.path) {
            is_known = true;
        } else if is_another(&place, app, identifier, home, registry) {
            return false;
        }
    }
    is_known
}

/// Whether the app at `place`, which has the `identifier` of `app` or that of a helper, is
/// one a person has besides it.
fn is_another(
    place: &Path,
    app: &Known,
    identifier: &str,
    home: &Path,
    registry: &impl Registry,
) -> bool {
    counts(place, app, home, registry) && !copies::is_kept_by(identifier, &app.names, place)
}

/// Whether an identifier is of one app alone, and the name of one file.
fn tells_an_app(identifier: &str) -> bool {
    identifier.contains('.')
        && identifier.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|one| one.is_ascii_alphanumeric() || "-_".contains(one))
        })
        && !SHARED.contains(&identifier.to_ascii_lowercase().as_str())
}

/// Whether `identifier` starts with all the parts of `outer`.
fn is_within(identifier: &str, outer: &str) -> bool {
    tells_an_app(identifier)
        && identifier
            .to_ascii_lowercase()
            .strip_prefix(&outer.to_ascii_lowercase())
            .is_some_and(|rest| rest.starts_with('.'))
}

/// Whether the app at `place` is one a person has besides `app`: not a part of it, and
/// not a copy that is in the Trash, on an open disk image, or kept by an updater or
/// Xcode, nor one macOS made to run it from. Others in ~/Library count, as Steam has the
/// apps there that people open.
pub fn counts(place: &Path, app: &Known, home: &Path, registry: &impl Registry) -> bool {
    let is_in_trash = place.components().any(|part| {
        [".Trash", ".Trashes"]
            .iter()
            .any(|trash| part.as_os_str() == *trash)
    });
    !(place.starts_with(&app.path)
        || ["Library/Caches", "Library/Developer"]
            .iter()
            .any(|kept| place.starts_with(home.join(kept)))
        || is_in_trash
        || copies::is_translocated(place)
        || place.starts_with("/Volumes") && registry.is_read_only(place))
}

fn is_same(place: &Path, other: &Path) -> bool {
    place == other
        || fs::canonicalize(place)
            .is_ok_and(|one| fs::canonicalize(other).is_ok_and(|two| one == two))
}

/// What launchd starts for the user from inside the app.
fn agents(app: &Known, library: &Path) -> Vec<PathBuf> {
    children(&library.join("LaunchAgents"))
        .into_iter()
        .filter(|place| place.extension() == Some(OsStr::new("plist")))
        .filter(|place| started_by(place).is_some_and(|program| program.starts_with(&app.path)))
        .filter(|place| !place.is_symlink())
        .collect()
}

/// The file that the agent described at `place` runs.
fn started_by(place: &Path) -> Option<PathBuf> {
    let agent = plist::Value::from_file(place).ok()?.into_dictionary()?;
    let program = agent.get("Program").or_else(|| {
        agent
            .get("ProgramArguments")
            .and_then(|all| all.as_array()?.first())
    })?;
    Some(PathBuf::from(program.as_string()?))
}

/// Why a file or folder has to stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stays {
    /// Something in it cannot be read, and may be anything.
    Unreadable,
    /// Another app is in it.
    HoldsAnotherApp,
    /// Another app has it too, by now.
    Shared,
}

/// The file or folder at `place` and what it takes, or why it has to stay. `identifier`
/// is that of the app it is of.
pub fn measured(place: &Path, identifier: &str) -> Result<Leftover, Stays> {
    let is_container = place
        .parent()
        .is_some_and(|folder| folder.file_name() == Some(OsStr::new(CONTAINERS)));
    let size = match is_container {
        true => None,
        false => Some(measure(place, identifier)?),
    };
    Ok(Leftover {
        place: place.to_owned(),
        size,
    })
}

/// The file or folder at `place`, whatever is in it, and what it takes as far as that
/// can be read within `limit`: Xcode has some hundred thousand files, and the user waits.
pub fn whole(place: &Path, limit: Duration) -> Leftover {
    fn add_up(place: &Path, end: Instant) -> Option<u64> {
        if Instant::now() >= end {
            return None;
        }
        let Ok(data) = fs::symlink_metadata(place) else {
            return Some(0);
        };
        let mut size = data.blocks() * 512;
        if data.is_dir() {
            for child in children(place) {
                size += add_up(&child, end)?;
            }
        }
        Some(size)
    }

    Leftover {
        place: place.to_owned(),
        size: add_up(place, Instant::now() + limit),
    }
}

/// A link is no more than a link.
fn measure(place: &Path, identifier: &str) -> Result<u64, Stays> {
    let data = match fs::symlink_metadata(place) {
        Ok(data) => data,
        // Something the app removed just now.
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
        Err(_) => return Err(Stays::Unreadable),
    };
    let mut size = data.blocks() * 512;
    if !data.is_dir() {
        return Ok(size);
    }
    if is_app(place) {
        let inside = super::super::scan::identifier(place).ok_or(Stays::HoldsAnotherApp)?;
        if !(inside.eq_ignore_ascii_case(identifier) || is_within(&inside, identifier)) {
            return Err(Stays::HoldsAnotherApp);
        }
    }
    for entry in fs::read_dir(place).map_err(|_| Stays::Unreadable)? {
        let entry = entry.map_err(|_| Stays::Unreadable)?;
        size += measure(&entry.path(), identifier)?;
    }
    Ok(size)
}

/// Whether the folder at `place` is an app, and not one named after an identifier that
/// ends in ".app". Those of iPhone and iPad have a `Wrapper`.
fn is_app(place: &Path) -> bool {
    place.extension() == Some(OsStr::new("app"))
        && ["Contents", "Wrapper"]
            .iter()
            .any(|inside| place.join(inside).is_dir())
}

/// The identifiers of the apps and extensions inside the app at `app`.
pub fn helpers(app: &Path) -> Vec<String> {
    /// What holds none, and is large.
    const WITHOUT: [&str; 4] = ["Resources", "Developer", "MacOS", "_CodeSignature"];

    fn look(folder: &Path, found: &mut Vec<String>) {
        for place in children(folder) {
            if place.is_symlink() || !place.is_dir() {
                continue;
            }
            if name(&place).is_some_and(|name| WITHOUT.contains(&name)) {
                continue;
            }
            let is_helper = place
                .extension()
                .is_some_and(|kind| ["app", "appex", "xpc"].iter().any(|one| kind == *one));
            if is_helper {
                found.extend(super::super::scan::identifier(&place));
            }
            look(&place, found);
        }
    }

    let mut found = Vec::new();
    look(&app.join("Contents"), &mut found);
    found.sort_unstable();
    found.dedup();
    found
}

pub fn children(folder: &Path) -> Vec<PathBuf> {
    let mut places: Vec<PathBuf> = fs::read_dir(folder)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    places.sort_unstable();
    places
}

pub fn name(place: &Path) -> Option<&str> {
    place.file_name()?.to_str()
}

fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.split('-').map(str::len).eq([8, 4, 4, 4, 12])
        && text
            .chars()
            .all(|one| one == '-' || one.is_ascii_hexdigit())
}

#[cfg(test)]
pub mod tests {
    use std::collections::HashMap;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;
    use crate::testing::Folder;

    const ID: &str = "com.a.app";
    const HOST: &str = "0F9B1A52-7C1E-5D34-9A0B-3C1D2E4F5A6B";

    /// A home folder, and what macOS knows of the apps.
    pub struct Mac {
        pub home: Folder,
        pub apps: HashMap<String, Vec<PathBuf>>,
        pub read_only: Vec<PathBuf>,
    }

    impl Registry for Mac {
        fn places(&self, identifier: &str) -> Vec<PathBuf> {
            self.apps
                .get(&identifier.to_lowercase())
                .cloned()
                .unwrap_or_default()
        }
        fn is_read_only(&self, place: &Path) -> bool {
            self.read_only.iter().any(|disk| place.starts_with(disk))
        }
    }

    impl Mac {
        pub fn new() -> Mac {
            Mac {
                home: Folder::new(),
                apps: HashMap::new(),
                read_only: Vec::new(),
            }
        }

        /// Makes an app at `path` in the home folder that macOS knows.
        pub fn install(&mut self, path: &str, identifier: &str) -> Known {
            let place = self.home.join(path);
            bundle(&place, identifier);
            self.knows(identifier, &place);
            Known {
                names: vec![place.file_stem().unwrap().to_string_lossy().into_owned()],
                path: place,
                identifier: Some(identifier.to_owned()),
                helpers: Vec::new(),
            }
        }

        pub fn knows(&mut self, identifier: &str, place: &Path) {
            self.apps
                .entry(identifier.to_lowercase())
                .or_default()
                .push(place.to_owned());
        }

        /// Makes files in ~/Library.
        pub fn has(&self, files: &[&str]) {
            for file in files {
                let place = self.home.join("Library").join(file);
                fs::create_dir_all(place.parent().unwrap()).unwrap();
                fs::write(place, "x").unwrap();
            }
        }

        fn of(&self, app: &Known) -> Vec<String> {
            let found = of(app, self.home.path(), self, false);
            let identifier = app.identifier.as_deref().unwrap_or_default();
            let stay = |place: &&PathBuf| measured(place, identifier).is_ok();
            self.names(found.agents.iter().chain(&found.others).filter(stay))
        }

        /// Where they are in ~/Library.
        pub fn names<'a>(&self, found: impl IntoIterator<Item = &'a PathBuf>) -> Vec<String> {
            found
                .into_iter()
                .map(|place| {
                    let inside = place.strip_prefix(self.home.join("Library")).unwrap();
                    inside.to_string_lossy().into_owned()
                })
                .collect()
        }
    }

    fn bundle(place: &Path, identifier: &str) {
        fs::create_dir_all(place.join("Contents")).unwrap();
        fs::write(
            place.join("Contents/Info.plist"),
            format!(
                r#"<plist version="1.0"><dict><key>CFBundleIdentifier</key>
                <string>{identifier}</string></dict></plist>"#
            ),
        )
        .unwrap();
    }

    #[test]
    fn finds_the_files_named_after_the_identifier_wherever_macos_puts_them() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        let by_host = format!("Preferences/ByHost/com.a.app.{HOST}.plist");
        let updater = format!("Preferences/ByHost/com.a.app.ShipIt.{HOST}.plist");
        mac.has(&[
            "Application Support/com.a.app/data",
            "Application Scripts/com.a.app/x",
            "Caches/COM.A.App/x",
            "Caches/com.a.app.ShipIt/x",
            "Containers/com.a.app/x",
            "Cookies/com.a.app.binarycookies",
            "HTTPStorages/com.a.app/x",
            "HTTPStorages/com.a.app.binarycookies",
            "Logs/com.a.app/x",
            "Preferences/com.a.app.plist",
            "Saved Application State/com.a.app.savedState/x",
            "WebKit/com.a.app/x",
            &by_host,
            &updater,
        ]);
        assert_eq!(
            mac.of(&app),
            [
                "Application Support/com.a.app",
                "Application Scripts/com.a.app",
                "Caches/COM.A.App",
                "Caches/com.a.app.ShipIt",
                "Containers/com.a.app",
                "Cookies/com.a.app.binarycookies",
                "HTTPStorages/com.a.app",
                "HTTPStorages/com.a.app.binarycookies",
                "Logs/com.a.app",
                "Preferences/com.a.app.plist",
                "Saved Application State/com.a.app.savedState",
                "WebKit/com.a.app",
                &by_host,
                &updater,
            ]
        );
    }

    #[test]
    fn leaves_the_files_of_apps_with_an_identifier_or_a_name_like_it() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        mac.has(&[
            "Application Support/App/data",
            "Caches/com.a.app.beta/x",
            "Caches/com.a.app2/x",
            "Caches/com.a/x",
            "Group Containers/group.com.a.app/x",
            "Preferences/com.a.app",
            "Preferences/com.a.app.beta.plist",
            "Preferences/com.a.app.plist.lockfile",
            "Preferences/ByHost/com.a.app.beta.plist",
            &format!("Preferences/ByHost/com.a.app.beta.{HOST}.plist"),
        ]);
        assert!(mac.of(&app).is_empty());
    }

    #[test]
    fn finds_the_files_of_the_helpers_only_this_app_has() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        for (place, identifier) in [
            ("PlugIns/Share.appex", "com.a.app.Share"),
            (
                "Frameworks/A.framework/Versions/A/Helpers/H.app",
                "com.a.app.helper",
            ),
            ("Library/LoginItems/Alone.app", "com.a.app.alone"),
            ("Helpers/Keystone.app", "com.google.Keystone"),
            ("Resources/Hidden.app", "com.a.app.hidden"),
        ] {
            bundle(&app.path.join("Contents").join(place), identifier);
        }
        let app = Known {
            helpers: helpers(&app.path),
            ..app
        };
        assert_eq!(
            app.helpers,
            [
                "com.a.app.Share",
                "com.a.app.alone",
                "com.a.app.helper",
                "com.google.Keystone"
            ]
        );
        mac.knows("com.a.app.helper", &app.path.join("Contents/x/H.app"));
        mac.install("Applications/Alone.app", "com.a.app.alone");
        mac.has(&[
            "Containers/com.a.app.Share/x",
            "Caches/com.a.app.helper/x",
            "Caches/com.a.app.alone/x",
            "Caches/com.google.Keystone/x",
        ]);
        assert_eq!(
            mac.of(&app),
            ["Caches/com.a.app.helper", "Containers/com.a.app.Share"]
        );
    }

    #[test]
    fn finds_none_while_another_app_has_the_identifier() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        mac.has(&["Caches/com.a.app/x"]);
        assert_eq!(mac.of(&app).len(), 1);
        mac.install("Applications/App beta.app", "com.A.App");
        assert!(mac.of(&app).is_empty());
    }

    #[test]
    fn takes_no_notice_of_copies_nobody_opens() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        mac.has(&["Caches/com.a.app/x"]);
        for copy in [
            ".Trash/App.app",
            "Library/Caches/com.a.app.ShipIt/App.app",
            "Library/Developer/Xcode/Archives/1/App.app",
            "Library/Developer/Xcode/DerivedData/A/App.app",
        ] {
            mac.knows(ID, &mac.home.join(copy));
        }
        mac.knows(ID, Path::new("/private/var/x/AppTranslocation/1/d/App.app"));
        mac.knows(ID, Path::new("/Volumes/App 2.0/App.app"));
        mac.read_only.push("/Volumes/App 2.0".into());
        assert_eq!(mac.of(&app), ["Caches/com.a.app"]);

        // One on another disk can be opened, and one of Steam.
        for used in [
            Path::new("/Volumes/Work/App.app"),
            &mac.home
                .join("Library/Application Support/Steam/steamapps/common/App/App.app"),
        ] {
            let mut mac = Mac::new();
            let app = mac.install("Applications/App.app", ID);
            mac.has(&["Caches/com.a.app/x"]);
            assert_eq!(mac.of(&app), ["Caches/com.a.app"]);
            mac.knows(ID, used);
            assert!(mac.of(&app).is_empty(), "{}", used.display());
        }
    }

    #[test]
    fn takes_an_app_that_the_app_keeps_for_itself_for_no_other_one() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        let app = Known {
            helpers: vec!["com.a.app.helper".to_owned()],
            ..app
        };
        let kept = "Library/Application Support/app/app-0.0.429";
        mac.install(&format!("{kept}/App.app"), ID);
        mac.install(&format!("{kept}/launcher/App.app"), ID);
        mac.install(
            &format!("{kept}/App.app/Contents/Frameworks/App Helper.app"),
            "com.a.app.helper",
        );
        mac.has(&["Caches/com.a.app/x", "Caches/com.a.app.helper/x"]);
        let all = ["Caches/com.a.app", "Caches/com.a.app.helper"];
        assert_eq!(mac.of(&app), all);
        // They are looked at again once the app is in the Trash.
        mac.apps.get_mut(ID).unwrap().remove(0);
        let after = of(&app, mac.home.path(), &mac, true);
        assert_eq!(mac.names(&after.others), all);
        let folder = mac.home.join("Library/Application Support/app");
        assert!(measured(&folder, ID).is_ok());

        // One that is another app stays another.
        mac.install("Applications/App beta.app", ID);
        assert!(mac.of(&app).is_empty());
    }

    #[test]
    fn finds_none_of_an_app_macos_does_not_know() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        mac.has(&["Caches/com.a.app/x"]);
        mac.apps.clear();
        assert!(mac.of(&app).is_empty());
        mac.knows(ID, &mac.home.join(".Trash/App.app"));
        assert!(mac.of(&app).is_empty());

        // Once it was moved, that is what macOS says.
        let after = of(&app, mac.home.path(), &mac, true);
        assert_eq!(mac.names(&after.others), ["Caches/com.a.app"]);
        // But another one may have come.
        mac.install("Applications/App beta.app", ID);
        assert_eq!(of(&app, mac.home.path(), &mac, true), Leftovers::default());
    }

    #[test]
    fn finds_none_by_an_identifier_that_does_not_tell_one_app() {
        for identifier in [
            "",
            " ",
            ".",
            "..",
            "app",
            "com.a.",
            ".com.a",
            "com..a",
            "com.a/b",
            "../com.a",
            "com.a app",
            "com.a.*",
            "com.github.Electron",
            "io.nwjs.nwjs",
        ] {
            let mut mac = Mac::new();
            let app = mac.install("Applications/App.app", identifier);
            mac.has(&["Caches/x", "Caches/com.github.Electron/x", "Caches/app/x"]);
            assert!(mac.of(&app).is_empty(), "{identifier}");
        }
        let mac = Mac::new();
        assert!(mac.of(&Known::default()).is_empty());
    }

    #[test]
    fn leaves_a_folder_with_another_app_in_it() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        mac.has(&[
            "Application Support/com.a.app/x",
            "Caches/com.a.app.ShipIt/x",
        ]);
        let library = mac.home.join("Library");
        // What an updater keeps is the same app.
        bundle(&library.join("Caches/com.a.app.ShipIt/new/App.app"), ID);
        bundle(
            &library.join("Application Support/com.a.app/apps/Game.app"),
            "com.b.game",
        );
        assert_eq!(mac.of(&app), ["Caches/com.a.app.ShipIt"]);
    }

    #[test]
    fn leaves_what_is_a_link_or_cannot_be_read() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        mac.has(&[
            "Caches/com.a.app/x",
            "Elsewhere/x",
            "Logs/com.a.app/x",
            "WebKit/x",
        ]);
        let library = mac.home.join("Library");
        symlink(library.join("Elsewhere"), library.join("WebKit/com.a.app")).unwrap();
        fs::create_dir_all(library.join("Containers")).unwrap();
        symlink(
            library.join("Elsewhere"),
            library.join("Containers/com.a.app"),
        )
        .unwrap();
        // As Chrome's SingletonLock, which leads nowhere.
        symlink("host-123", library.join("Caches/com.a.app/SingletonLock")).unwrap();
        assert_eq!(mac.of(&app), ["Caches/com.a.app", "Logs/com.a.app"]);

        let closed = library.join("Logs/com.a.app/closed");
        fs::create_dir(&closed).unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        // root reads everything.
        if fs::read_dir(&closed).is_err() {
            assert_eq!(mac.of(&app), ["Caches/com.a.app"]);
        }
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn finds_what_starts_the_app_at_login_by_what_it_runs() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        let agents = mac.home.join("Library/LaunchAgents");
        fs::create_dir_all(&agents).unwrap();
        let write = |file: &str, what: String| {
            let text = format!(r#"<plist version="1.0"><dict>{what}</dict></plist>"#);
            fs::write(agents.join(file), text).unwrap();
        };
        let inside = app.path.join("Contents/MacOS/agent");
        let inside = inside.display();
        write(
            "a.plist",
            format!("<key>Program</key><string>{inside}</string>"),
        );
        write(
            "b.plist",
            format!(
                "<key>ProgramArguments</key><array><string>{inside}</string><string>-x</string></array>"
            ),
        );
        write(
            "com.a.app.plist",
            "<key>Program</key><string>/usr/local/bin/tool</string>".to_owned(),
        );
        write(
            "c.plist",
            format!(
                "<key>ProgramArguments</key><array><string>/bin/sh</string><string>{inside}</string></array>"
            ),
        );
        write(
            "d.plist",
            format!(
                "<key>Program</key><string>{}2/x</string>",
                app.path.display()
            ),
        );
        fs::write(agents.join("e.plist"), "broken").unwrap();

        let found = of(&app, mac.home.path(), &mac, false);
        assert_eq!(
            mac.names(&found.agents),
            ["LaunchAgents/a.plist", "LaunchAgents/b.plist"]
        );
        assert!(found.others.is_empty());
    }

    #[test]
    fn counts_what_is_used_on_the_disk_and_asks_for_no_container() {
        let mut mac = Mac::new();
        let app = mac.install("Applications/App.app", ID);
        mac.has(&["Containers/com.a.app/x", "Logs/com.a.app/x"]);
        let logs = mac.home.join("Library/Logs/com.a.app");
        fs::write(logs.join("full"), vec![1; 100_000]).unwrap();
        // A file as large as a disk that holds nothing, as those of virtual machines.
        fs::File::create(logs.join("empty"))
            .unwrap()
            .set_len(1 << 40)
            .unwrap();

        let found = of(&app, mac.home.path(), &mac, false).others;
        let size = |place| measured(place, ID).unwrap().size;
        assert_eq!(size(&found[0]), None);
        let size = size(&found[1]).unwrap();
        assert!((100_000..1_000_000).contains(&size), "{size}");

        let whole = |limit| whole(&logs, limit).size;
        assert_eq!(whole(Duration::from_secs(60)), Some(size));
        assert_eq!(whole(Duration::ZERO), None);
    }
}
