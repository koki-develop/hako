//! The extensions there are, as one source of the launcher's items. Their folder is read
//! again each time the launcher shows, so that whoever writes an extension sees it at once.
//! One that is wrong is not listed, which the record says, and keeps back no other.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::SystemTime;

use tauri::http::header::CONTENT_TYPE;
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, UriSchemeResponder};

use super::manifest::{self, Extension};
use crate::base::icons::{self, Changed, Subject};
use crate::base::items::{self, Action, Item, Listed, Outcome, Source};

/// The kind of the items the extensions are listed as. The key of one is its name.
const KIND: &str = "extension";

/// The extensions, as a source of the launcher's items. Clones share one list.
#[derive(Clone, Default)]
pub struct Extensions(Arc<Catalog>);

#[derive(Default)]
struct Catalog {
    /// Nothing until they were looked for once.
    listing: Mutex<Option<Arc<Listing>>>,
    reading: Mutex<Reading>,
}

/// Whether the folder is being read, and is to be read again after that.
#[derive(Default)]
struct Reading {
    now: bool,
    again: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Listing {
    extensions: Vec<Extension>,
    items: Arc<[Item]>,
    /// What is wrong with those that are not listed.
    wrong: Vec<String>,
}

impl Extensions {
    fn listing(&self) -> Option<Arc<Listing>> {
        lock(&self.0.listing).clone()
    }

    fn find(&self, name: &str) -> Option<Extension> {
        let listing = self.listing()?;
        let found = listing.extensions.iter().find(|found| found.name == name);
        found.cloned()
    }

    /// Lists what is in their folder now, and answers once it did.
    pub fn list_now(&self, app: &AppHandle, folder: &Path) {
        if self.0.list(read(folder)) {
            items::changed(app);
        }
    }

    /// The file with the icon of an extension in the list, if that is what the part of an
    /// address after the host asks for.
    pub fn icon(&self, address_path: &str) -> Option<PathBuf> {
        let Subject::File(path) = icons::subject_in(address_path)? else {
            return None;
        };
        let listing = self.listing()?;
        let icons = listing.extensions.iter().map(|found| &found.icon);
        icons.into_iter().find(|icon| **icon == path).cloned()
    }
}

impl Source for Extensions {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn listed(&self) -> Listed {
        self.listing().map_or_else(Listed::not_yet, |listing| {
            Listed::complete(Arc::clone(&listing.items))
        })
    }

    /// The folder can be a link to a disk that does not answer.
    fn is_waited_for(&self) -> bool {
        false
    }

    fn refresh(&self, app: &AppHandle) {
        let folder = match super::folder(app) {
            Ok(folder) => folder,
            Err(error) => {
                log::error!("failed to find the folder of the extensions: {error}");
                return;
            }
        };
        if !self.0.begin() {
            return;
        }
        let catalog = Arc::clone(&self.0);
        let app = app.clone();
        thread::spawn(move || {
            loop {
                if catalog.list(read(&folder)) {
                    items::changed(&app);
                }
                if !catalog.goes_on() {
                    break;
                }
            }
        });
    }

    fn run(&self, app: &AppHandle, name: &str) -> Outcome {
        let Some(extension) = self.find(name) else {
            log::error!("failed to open an extension, as it is not listed");
            return Outcome::now(Err("no such extension".to_owned()));
        };
        super::open(app, extension)
    }

    fn has_actions(&self) -> bool {
        true
    }

    fn actions(&self, name: &str) -> Vec<Action> {
        match self.find(name) {
            Some(_) => vec![Action::UninstallExtension],
            None => Vec::new(),
        }
    }

    /// Asks the user about the one thing there is to do.
    fn act(&self, app: &AppHandle, name: &str, _action: Action) -> Outcome {
        let Some(extension) = self.find(name) else {
            log::error!("failed to act on an extension, as it is not listed");
            return Outcome::now(Err("no such extension".to_owned()));
        };
        super::uninstall::ask(app, extension, self.clone())
    }
}

impl Catalog {
    /// Says whether to read the folder now. While it is being read, it is read once more
    /// after that instead.
    fn begin(&self) -> bool {
        let mut reading = lock(&self.reading);
        reading.again = reading.now;
        !std::mem::replace(&mut reading.now, true)
    }

    /// The folder was read. Says whether to read it again.
    fn goes_on(&self) -> bool {
        let mut reading = lock(&self.reading);
        reading.now = std::mem::take(&mut reading.again);
        reading.now
    }

    /// Lists what was read, and says whether the items are others than before. What is
    /// wrong is recorded once and not each time it is read.
    fn list(&self, read: Listing) -> bool {
        let mut listing = lock(&self.listing);
        let before = listing.as_deref();
        for wrong in &read.wrong {
            if before.is_none_or(|before| !before.wrong.contains(wrong)) {
                log::error!("an extension is not listed: {wrong}");
            }
        }
        let is_new = before.is_none_or(|before| before.items != read.items);
        *listing = Some(Arc::new(read));
        is_new
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads every extension in the folder, which there may not be.
fn read(folder: &Path) -> Listing {
    let mut listing = Listing::default();
    let places = match places(folder) {
        Ok(places) => places,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => {
            let wrong = format!("their folder cannot be read: {error}");
            listing.wrong.push(wrong);
            Vec::new()
        }
    };
    for place in places {
        match manifest::read(&place) {
            Ok(extension) => listing.extensions.push(extension),
            Err(error) => {
                let name = place.file_name().unwrap_or_default().to_string_lossy();
                listing.wrong.push(format!("{name}: {error}"));
            }
        }
    }
    listing.items = listing.extensions.iter().map(item).collect();
    listing
}

/// The folders in it, by their names. What macOS or an editor hides there is no extension.
fn places(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut places = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let is_hidden = entry.file_name().as_encoded_bytes().starts_with(b".");
        if !is_hidden && entry.path().is_dir() {
            places.push(entry.path());
        }
    }
    places.sort();
    Ok(places)
}

/// The address a page asks for the icon at.
pub fn icon_of(extension: &Extension) -> String {
    let modified = fs::metadata(&extension.icon).and_then(|icon| icon.modified());
    let changed = Changed {
        folder: modified.unwrap_or(SystemTime::UNIX_EPOCH),
        ..Changed::NEVER
    };
    icons::address(&Subject::File(extension.icon.clone()), changed, 0)
}

/// It is found by its title, and by its name, which can be in other letters.
fn item(extension: &Extension) -> Item {
    Item::new(
        KIND,
        &extension.name,
        extension.title.clone(),
        std::slice::from_ref(&extension.name),
        icon_of(extension),
    )
}

/// Hands the page the icon as it is in its file. `given` is called once the page has it.
pub fn serve_icon(
    icon: PathBuf,
    responder: UriSchemeResponder,
    given: impl FnOnce() + Send + 'static,
) {
    thread::spawn(move || {
        let picture = fs::read(&icon).inspect_err(|error| {
            log::error!("failed to read {}: {error}", icon.display());
        });
        responder.respond(response(&icon, picture.ok()));
        given();
    });
}

fn response(icon: &Path, picture: Option<Vec<u8>>) -> Response<Vec<u8>> {
    let is_svg = icon
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    let response = match picture {
        Some(picture) => Response::builder()
            .status(StatusCode::OK)
            .header(
                CONTENT_TYPE,
                if is_svg { "image/svg+xml" } else { "image/png" },
            )
            .body(picture),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new()),
    };
    response.expect("a status and a header that are constants make a response")
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::support::search::Searchable;
    use crate::testing::Folder;

    fn write(folder: &Path, name: &str, title: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("icon.svg"), "<svg/>").unwrap();
        fs::write(folder.join("search.sh"), "").unwrap();
        fs::write(
            folder.join("extension.json"),
            format!(
                r#"{{ "name": "{name}", "title": "{title}", "icon": "icon.svg", "run": "search.sh" }}"#
            ),
        )
        .unwrap();
    }

    fn titles(listing: &Listing) -> Vec<&str> {
        listing.items.iter().map(Searchable::name).collect()
    }

    #[test]
    fn lists_none_without_their_folder() {
        let folder = Folder::new();
        assert_eq!(read(&folder.join("extensions")), Listing::default());
    }

    #[test]
    fn says_that_their_folder_cannot_be_read() {
        let folder = Folder::new();
        fs::write(folder.join("extensions"), "").unwrap();
        let listing = read(&folder.join("extensions"));
        assert!(listing.items.is_empty());
        assert_eq!(listing.wrong.len(), 1);
    }

    #[test]
    fn lists_the_others_beside_one_that_is_wrong() {
        let folder = Folder::new();
        write(&folder.join("npm"), "npm", "npm パッケージを検索");
        write(&folder.join("brew"), "brew", "Homebrew");
        write(&folder.join("called-otherwise"), "other", "Other");
        fs::create_dir(folder.join("empty")).unwrap();
        fs::create_dir(folder.join(".git")).unwrap();
        fs::write(folder.join(".DS_Store"), "").unwrap();
        symlink(folder.join("gone"), folder.join("link")).unwrap();

        let listing = read(folder.path());
        assert_eq!(titles(&listing), ["Homebrew", "npm パッケージを検索"]);
        let wrong: Vec<_> = listing
            .wrong
            .iter()
            .map(|wrong| wrong.split(':').next().unwrap())
            .collect();
        assert_eq!(wrong, ["called-otherwise", "empty"]);
    }

    #[test]
    fn is_found_by_its_title_and_its_name() {
        let folder = Folder::new();
        write(&folder.join("npm"), "npm", "パッケージを検索");
        let listing = read(folder.path());
        for typed in ["npm", "パッケージ"] {
            let found = crate::support::search::search([listing.items.iter()], typed, |_| 0.0);
            assert_eq!(found.len(), 1, "{typed}");
        }
    }

    #[test]
    fn has_listed_them_once_the_folder_was_read() {
        let extensions = Extensions::default();
        assert!(!extensions.listed().complete);
        assert!(extensions.0.list(Listing::default()));
        assert!(extensions.listed().complete);
    }

    #[test]
    fn says_when_the_items_are_others() {
        let folder = Folder::new();
        write(&folder.join("npm"), "npm", "npm");
        let catalog = Catalog::default();
        assert!(catalog.list(read(folder.path())));
        assert!(!catalog.list(read(folder.path())));
        write(&folder.join("npm"), "npm", "npm パッケージを検索");
        assert!(catalog.list(read(folder.path())));
    }

    #[test]
    fn offers_to_uninstall_what_is_listed_alone() {
        let folder = Folder::new();
        write(&folder.join("npm"), "npm", "npm");
        let extensions = Extensions::default();
        assert!(extensions.has_actions());
        assert!(extensions.actions("npm").is_empty());
        extensions.0.list(read(folder.path()));
        assert_eq!(extensions.actions("npm"), [Action::UninstallExtension]);
        assert!(extensions.actions("brew").is_empty());
    }

    #[test]
    fn reads_the_folder_once_more_when_asked_while_it_does() {
        let catalog = Catalog::default();
        assert!(catalog.begin());
        assert!(!catalog.begin());
        assert!(!catalog.begin());
        assert!(catalog.goes_on());
        assert!(!catalog.goes_on());
        assert!(catalog.begin());
        assert!(!catalog.goes_on());
    }

    #[test]
    fn hands_out_the_icons_of_what_is_listed_alone() {
        let folder = Folder::new();
        write(&folder.join("npm"), "npm", "npm");
        let extensions = Extensions::default();
        extensions.0.list(read(folder.path()));

        let address = extensions.listed().items[0].icon().to_owned();
        let path = address
            .strip_prefix("icon://localhost")
            .and_then(|rest| rest.split('?').next())
            .unwrap();
        let icon = extensions.icon(path).unwrap();
        assert!(icon.ends_with("npm/icon.svg"));
        assert_eq!(extensions.icon("/%2Fetc%2Fpasswd"), None);

        let given = response(&icon, fs::read(&icon).ok());
        assert_eq!(given.headers()[CONTENT_TYPE], "image/svg+xml");
        assert_eq!(given.body(), b"<svg/>");
        let given = response(Path::new("icon.PNG"), Some(Vec::new()));
        assert_eq!(given.headers()[CONTENT_TYPE], "image/png");
        assert_eq!(response(&icon, None).status(), StatusCode::NOT_FOUND);
    }
}
