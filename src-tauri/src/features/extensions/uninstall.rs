//! Uninstalling an extension from the launcher: the user is asked first, on a screen of its
//! own, and its folder goes to the Trash once they agree.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::MutexGuard;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::listing::{Extensions, icon_of};
use super::manifest::Extension;
use super::{State, folder, lock, turn_to};
use crate::base::items::Outcome;
use crate::base::launcher::{self, Screen};
use crate::support::system::on_main_thread;
use crate::support::trash::trash;

/// The extension that the user is asked about, and the list it is in.
#[derive(Clone)]
pub struct Uninstalling {
    name: String,
    asked: Asked,
    listed: Extensions,
}

/// The extension as the page asks about it, with the address of its icon.
#[derive(Clone, Debug, Serialize)]
pub struct Asked {
    title: String,
    icon: String,
}

/// Turns the launcher to the question whether to uninstall the extension.
pub fn ask(app: &AppHandle, extension: Extension, listed: Extensions) -> Outcome {
    turn_to(app, Screen::UninstallExtension, move |app| {
        *uninstalling(app) = Some(Uninstalling {
            asked: Asked {
                icon: icon_of(&extension),
                title: extension.title,
            },
            name: extension.name,
            listed,
        });
    })
}

fn uninstalling(app: &AppHandle) -> MutexGuard<'_, Option<Uninstalling>> {
    lock(&app.state::<State>().inner().uninstalling)
}

/// The page turns to another screen.
pub fn turn_away(app: &AppHandle) {
    *uninstalling(app) = None;
}

/// The extension that the page is to ask about, or nothing when it is not to any more.
#[tauri::command]
pub fn read_extension_uninstall(app: AppHandle) -> Option<Asked> {
    uninstalling(&app).as_ref().map(|one| one.asked.clone())
}

/// The user agreed: the extension goes to the Trash, and the launcher back to the items.
#[tauri::command]
pub async fn uninstall_extension(app: AppHandle) -> Result<(), String> {
    let Some(Uninstalling { name, listed, .. }) = uninstalling(&app).clone() else {
        return Ok(());
    };
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let folder = folder(&handle)?;
        match remove(&folder, &name, trash) {
            Ok(Went::ToTheTrash) => log::info!("moved the extension {name} to the Trash"),
            Ok(Went::Before) => log::info!("the extension {name} is gone already"),
            Err(error) => {
                log::error!("failed to uninstall the extension {name}: {error}");
                return Err(error);
            }
        }
        // Before the items show again, which would still have it for a moment.
        listed.list_now(&handle, &folder);
        let app = handle.clone();
        on_main_thread(&handle, move || {
            // The user may be asked about another one by now.
            let is_asked = uninstalling(&app)
                .as_ref()
                .is_some_and(|one| one.name == name);
            if is_asked {
                go_back(&app);
            }
        });
        Ok(())
    })
    .await
    .map_err(|error| format!("no extension could be uninstalled: {error}"))?
}

/// What became of an extension that the user wanted gone.
#[derive(Debug, PartialEq, Eq)]
enum Went {
    ToTheTrash,
    /// It was not there any more.
    Before,
}

/// Has the extension called `name` in `folder` go. Where its folder is a link, that goes
/// alone.
fn remove(
    folder: &Path,
    name: &str,
    trash: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Went, String> {
    let place = folder.join(name);
    match place.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Went::Before),
        _ => trash(&place).map(|()| Went::ToTheTrash),
    }
}

/// The user does not want it, or was told that it did not go.
#[tauri::command]
pub fn leave_extension_uninstall(app: AppHandle) {
    go_back(&app);
}

/// Back to the items, unless the launcher shows something else, or nothing, by now.
fn go_back(app: &AppHandle) {
    if launcher::is_at(app, Screen::UninstallExtension) == Some(true) {
        launcher::show(app, Screen::Items);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::testing::Folder;

    #[test]
    fn has_the_folder_of_the_extension_go_and_no_other() {
        let folder = Folder::new();
        for name in ["npm", "npm-too"] {
            fs::create_dir(folder.join(name)).unwrap();
        }
        let mut went = None;
        let result = remove(folder.path(), "npm", |place| {
            went = Some(place.to_owned());
            Ok(())
        });
        assert_eq!(result, Ok(Went::ToTheTrash));
        assert_eq!(went, Some(folder.join("npm")));
    }

    #[test]
    fn has_the_link_go_and_not_where_it_leads() {
        let folder = Folder::new();
        for leads_to in ["elsewhere", "gone"] {
            let link = folder.join("npm");
            symlink(folder.join(leads_to), &link).unwrap();
            let mut went = None;
            remove(folder.path(), "npm", |place| {
                went = Some(place.to_owned());
                fs::remove_file(place).map_err(|error| error.to_string())
            })
            .unwrap();
            assert_eq!(went, Some(link));
        }
    }

    #[test]
    fn is_done_when_the_extension_is_gone_already() {
        let folder = Folder::new();
        let result = remove(folder.path(), "npm", |_| Err("nothing to move".to_owned()));
        assert_eq!(result, Ok(Went::Before));
    }

    #[test]
    fn says_why_the_extension_stays() {
        let folder = Folder::new();
        fs::create_dir(folder.join("npm")).unwrap();
        let result = remove(folder.path(), "npm", |_| Err("no".to_owned()));
        assert_eq!(result, Err("no".to_owned()));
    }
}
