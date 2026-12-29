//! Installing an extension from a file the user opened: they are asked first, in a window of
//! its own, and its folder goes to the others once they agree. One that is there already goes
//! to the Trash for it. Nothing in the file is run. Files are taken one after the other
//! (`queue`).

mod queue;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::thread;

use serde::Serialize;
use tauri::{AppHandle, Manager, Url, WebviewWindow, Window, WindowEvent};

use super::listing::icon_of;
use super::manifest::Extension;
use super::{State, folder, lock, package};
use crate::base::icons::{self, Subject};
use crate::base::{items, windows};
use crate::support::system::on_main_thread;
use crate::support::trash::trash;
use queue::Queue;

/// The label `tauri.conf.json` gives the window.
const LABEL: &str = "install";

/// Where a file is unpacked, beside the extensions, so that its folder only has to be moved.
/// They are not looked for in one that starts with a dot.
const UNPACKED: &str = ".installing";

#[derive(Default)]
pub struct Installing {
    queue: Mutex<Queue<Asked>>,
    /// Held while something is done to what is unpacked.
    unpacked: Mutex<()>,
}

/// What the window is about: a file, and the extension in it, if it holds one.
#[derive(Clone, Debug)]
struct Asked {
    file: PathBuf,
    extension: Option<Extension>,
}

/// The same as the page has it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Question {
    /// What the file is called.
    file: String,
    extension: Option<Found>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Found {
    name: String,
    title: String,
    /// The address of its icon.
    icon: String,
    /// Whether one that is called like it is there, and goes for it.
    replaces: bool,
}

/// The user opened files with Hako, which macOS can say before Hako has started.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn opened(app: &AppHandle, addresses: &[Url]) {
    let files: Vec<_> = addresses
        .iter()
        .filter_map(|address| address.to_file_path().ok())
        .collect();
    queue(app).add(files);
    go_on(app);
}

/// Hako has started and shows nothing that is to be done first. Says whether the user opened a
/// file, which is asked about in the place of the launcher.
pub fn start(app: &AppHandle) -> bool {
    let waits = queue(app).start();
    go_on(app);
    waits
}

/// Whether an extension is unpacked, asked about or installed.
pub fn is_busy(app: &AppHandle) -> bool {
    queue(app).is_busy()
}

/// Asks about the next file, if there is one and none is asked about.
fn go_on(app: &AppHandle) {
    let Some(file) = queue(app).next() else {
        return;
    };
    // Not as macOS tells of it, as there may be no record yet then.
    log::info!("a file was opened with Hako");
    let app = app.clone();
    thread::spawn(move || {
        let extension = {
            let _alone = lock(&installing(&app).unpacked);
            folder(&app).and_then(|folder| unpack(&file, &folder))
        };
        if let Err(error) = &extension {
            log::error!("a file cannot be installed: {error}");
        }
        let extension = extension.ok();
        let handle = app.clone();
        on_main_thread(&app, move || {
            queue(&handle).ask(Asked { file, extension });
            if windows::open(&handle, LABEL) {
                windows::hide_buttons(&handle, LABEL);
            } else {
                closed(&handle);
            }
        });
    });
}

/// It is the turn of the next file, once nothing of this one is left.
fn closed(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        {
            let _alone = lock(&installing(&app).unpacked);
            let cleared =
                folder(&app).and_then(|folder| clear(&folder).map_err(|error| error.to_string()));
            if let Err(error) = cleared {
                log::error!("failed to remove what was unpacked: {error}");
            }
        }
        queue(&app).answered();
        go_on(&app);
    });
}

/// The window closed, whether the user agreed or not.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == LABEL && matches!(event, WindowEvent::Destroyed) {
        closed(window.app_handle());
    }
}

/// What the window is to ask, or nothing when it is to close.
#[tauri::command]
pub fn read_install(app: AppHandle) -> Result<Option<Question>, String> {
    let folder = folder(&app)?;
    let asked = queue(&app).asked().cloned();
    Ok(asked.map(|asked| question(&asked, &folder)))
}

fn question(asked: &Asked, folder: &Path) -> Question {
    let file = asked.file.file_name().unwrap_or_default();
    Question {
        file: file.to_string_lossy().into_owned(),
        extension: asked.extension.as_ref().map(|extension| Found {
            name: extension.name.clone(),
            title: extension.title.clone(),
            icon: icon_of(extension),
            replaces: is_there(&folder.join(&extension.name)),
        }),
    }
}

/// The page is this tall with what it asks, in points. Its window stays in the middle.
#[tauri::command]
pub fn fit_install(window: WebviewWindow, height: f64) -> Result<(), String> {
    windows::fit(&window, height).map_err(|error| error.to_string())
}

/// The user agreed: the extension goes to the others, and the window closes.
#[tauri::command]
pub async fn install_extension(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    let asked = queue(&app).asked().cloned();
    let Some(extension) = asked.and_then(|asked| asked.extension) else {
        return Err("no extension is asked about".to_owned());
    };
    tauri::async_runtime::spawn_blocking(move || {
        let name = &extension.name;
        let put = {
            let _alone = lock(&installing(&app).unpacked);
            folder(&app).and_then(|folder| put(&extension, &folder, trash))
        };
        match put {
            Ok(Put::Added) => log::info!("installed the extension {name}"),
            Ok(Put::Replaced) => log::info!("replaced the extension {name}"),
            Err(error) => {
                log::error!("failed to install the extension {name}: {error}");
                return Err(error);
            }
        }
        items::refresh(&app);
        window.close().map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("no extension could be installed: {error}"))?
}

/// The user does not want it, or was told that it cannot be installed.
#[tauri::command]
pub fn leave_install(window: WebviewWindow) {
    if let Err(error) = window.close() {
        log::error!("failed to close the window of {LABEL}: {error}");
    }
}

/// The file with the icon of the extension that is asked about, if that is what the part of
/// an address after the host asks for.
pub fn icon(app: &AppHandle, address_path: &str) -> Option<PathBuf> {
    let Subject::File(path) = icons::subject_in(address_path)? else {
        return None;
    };
    let queue = queue(app);
    let extension = queue.asked()?.extension.as_ref()?;
    (extension.icon == path).then_some(path)
}

fn installing(app: &AppHandle) -> &Installing {
    &app.state::<State>().inner().installing
}

fn queue(app: &AppHandle) -> MutexGuard<'_, Queue<Asked>> {
    lock(&installing(app).queue)
}

/// Unpacks the file beside the extensions in `folder`, in the place of the one before.
fn unpack(file: &Path, folder: &Path) -> Result<Extension, String> {
    let into = folder.join(UNPACKED);
    let made = clear(folder).and_then(|()| fs::create_dir_all(&into));
    made.map_err(|error| format!("there is no place to unpack it: {error}"))?;
    package::unpack(file, &into)
}

/// Removes what was unpacked.
fn clear(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder.join(UNPACKED)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// How an extension got to the others.
#[derive(Debug, PartialEq, Eq)]
enum Put {
    Added,
    /// One that was called like it went to the Trash.
    Replaced,
}

/// Moves what was unpacked to the others in `folder`.
fn put(
    extension: &Extension,
    folder: &Path,
    trash: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Put, String> {
    let place = folder.join(&extension.name);
    // The one before does not go for one that is gone itself, as when the user removed it
    // while they were asked.
    if !is_there(&extension.folder) {
        return Err("what was unpacked is gone".to_owned());
    }
    let put = if is_there(&place) {
        trash(&place)?;
        Put::Replaced
    } else {
        Put::Added
    };
    fs::rename(&extension.folder, &place).map_err(|error| error.to_string())?;
    Ok(put)
}

/// Whether anything is there, also a link that leads nowhere.
fn is_there(place: &Path) -> bool {
    place.symlink_metadata().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    /// An extension as it is unpacked in `folder`, in a folder that is called otherwise.
    fn unpacked(folder: &Path) -> Extension {
        let place = folder.join(UNPACKED).join("npm-main");
        fs::create_dir_all(&place).unwrap();
        fs::write(place.join("new"), "").unwrap();
        Extension {
            name: "npm".to_owned(),
            title: "npm パッケージを検索".to_owned(),
            icon: place.join("icon.svg"),
            script: place.join("search.sh"),
            folder: place,
        }
    }

    fn refuse(_: &Path) -> Result<(), String> {
        Err("no".to_owned())
    }

    #[test]
    fn puts_an_extension_beside_the_others() {
        let folder = Folder::new();
        let extension = unpacked(folder.path());
        fs::create_dir(folder.join("npm-too")).unwrap();
        assert_eq!(put(&extension, folder.path(), refuse), Ok(Put::Added));
        assert!(folder.join("npm/new").exists() && folder.join("npm-too").exists());
    }

    #[test]
    fn has_the_one_that_is_called_like_it_go_first() {
        let folder = Folder::new();
        let extension = unpacked(folder.path());
        fs::create_dir(folder.join("npm")).unwrap();
        fs::write(folder.join("npm/old"), "").unwrap();
        let thrown = folder.join("thrown");
        let result = put(&extension, folder.path(), |place| {
            assert_eq!(place, folder.join("npm"));
            fs::rename(place, &thrown).map_err(|error| error.to_string())
        });
        assert_eq!(result, Ok(Put::Replaced));
        assert!(folder.join("npm/new").exists() && !folder.join("npm/old").exists());
        assert!(thrown.join("old").exists());
    }

    #[test]
    fn leaves_the_one_that_cannot_go() {
        let folder = Folder::new();
        let extension = unpacked(folder.path());
        fs::create_dir(folder.join("npm")).unwrap();
        fs::write(folder.join("npm/old"), "").unwrap();
        assert_eq!(put(&extension, folder.path(), refuse), Err("no".to_owned()));
        assert!(folder.join("npm/old").exists() && !folder.join("npm/new").exists());
    }

    #[test]
    fn leaves_the_one_that_is_there_when_nothing_can_take_its_place() {
        let folder = Folder::new();
        let extension = unpacked(folder.path());
        fs::create_dir(folder.join("npm")).unwrap();
        clear(folder.path()).unwrap();
        let result = put(&extension, folder.path(), |_| {
            panic!("it went to the Trash")
        });
        assert!(result.unwrap_err().contains("gone"));
        assert!(folder.join("npm").exists());
    }

    #[test]
    fn unpacks_in_the_place_of_the_one_before_and_leaves_the_others() {
        let folder = Folder::new();
        fs::create_dir(folder.join("npm")).unwrap();
        let before = unpacked(folder.path());
        let package = folder.join("some.hakoext");
        fs::write(&package, "no zip").unwrap();
        assert!(unpack(&package, folder.path()).is_err());
        assert!(!before.folder.exists() && folder.join("npm").exists());

        clear(folder.path()).unwrap();
        clear(folder.path()).unwrap();
        assert!(!folder.join(UNPACKED).exists());
    }

    #[test]
    fn tells_the_page_what_it_asks() {
        let folder = Folder::new();
        let extension = unpacked(folder.path());
        let mut asked = Asked {
            file: PathBuf::from("/Users/koki/Downloads/npm (1).hakoext"),
            extension: Some(extension),
        };
        let found = question(&asked, folder.path()).extension.unwrap();
        assert_eq!(
            (found.name.as_str(), found.title.as_str(), found.replaces),
            ("npm", "npm パッケージを検索", false)
        );
        fs::create_dir(folder.join("npm")).unwrap();
        let found = question(&asked, folder.path()).extension.unwrap();
        assert!(found.replaces);

        asked.extension = None;
        assert_eq!(
            question(&asked, folder.path()),
            Question {
                file: "npm (1).hakoext".to_owned(),
                extension: None,
            }
        );
    }
}
