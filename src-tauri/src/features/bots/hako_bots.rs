//! Hako Bots, the app the Bots work in (`runner/`, `bots/`). Hako comes with it,
//! and keeps a copy outside: macOS takes whatever runs inside Hako.app for Hako,
//! and the Bots are to have permissions of their own. No Tauri types.
//!
//! The copy is in `hako-bots` of Hako's data folder:
//!
//! - `Hako Bots.app`: the same as the one in Hako.app, or it is made again
//!   before it is used.
//! - `new`: one that is on its way, or was when Hako quit.
//! - `lock`: whoever holds it changes the app and `new`.
//! - `running`: Hako Bots holds it for as long as it runs (`runner/src/app.rs`).

use std::ffi::OsString;
use std::fs::{self, File, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use hako_runner::app::Why;
use hako_runner::messages::{Message, What};
use hako_runner::{HakoBots, Over, Said};

use crate::support::lock::lock;
use crate::support::{backup, bundle};

const APP: &str = "Hako Bots.app";
const EXECUTABLE: &str = "Contents/MacOS/hako-bots";

/// Starts Hako Bots, for all the Bots there are. `tell` gets what it says, on
/// another thread. After [`Said::Over`] this is to be called again.
///
/// `data` is Hako's data folder.
pub fn start(data: &Path, tell: impl Fn(Said) + Send + 'static) -> Result<HakoBots, String> {
    let inside = bundle::path()?.join("Contents/Helpers").join(APP);
    start_from(&inside, data, tell)
}

/// Whether the Hako Bots that runs is the one that comes with this Hako, given that it was
/// started from the copy.
pub fn is_current(data: &Path) -> bool {
    bundle::path().is_ok_and(|bundle| {
        let inside = bundle.join("Contents/Helpers").join(APP);
        is_same(&inside, &data.join("hako-bots").join(APP))
    })
}

fn start_from(
    inside: &Path,
    data: &Path,
    tell: impl Fn(Said) + Send + 'static,
) -> Result<HakoBots, String> {
    let copy = copy(inside, &data.join("hako-bots"))?;
    HakoBots::start(
        &inside.join(EXECUTABLE),
        &copy.join(EXECUTABLE),
        recorded(tell),
    )
    .map_err(|error| format!("could not start Hako Bots: {error}"))
}

/// Has what goes wrong in the record too.
pub fn recorded(tell: impl Fn(Said) + Send + 'static) -> impl Fn(Said) + Send + 'static {
    move |said| {
        record(&said);
        tell(said);
    }
}

fn record(said: &Said) {
    match said {
        Said::Over(Over::Itself(Why::Closed)) => log::info!("Hako Bots ended"),
        Said::Over(over) => log::error!("Hako Bots ended: {over}"),
        Said::Message(Message {
            what: What::Unknown,
            ..
        }) => log::error!("Hako Bots was asked for something it does not know"),
        Said::Message(_) => {}
    }
}

/// Gives the copy of `app` in `folder`, which is made when there is none that is
/// the same.
fn copy(app: &Path, folder: &Path) -> Result<PathBuf, String> {
    // It can be made again.
    backup::make_folder_left_out(folder)?;
    let _lock =
        lock(folder).map_err(|error| format!("could not lock the copy of Hako Bots: {error}"))?;
    let copy = folder.join(APP);
    if !is_same(app, &copy) {
        let new = folder.join("new");
        remove(&new)
            .and_then(|()| copy_folder(app, &new))
            .and_then(|()| remove(&copy))
            .and_then(|()| fs::rename(&new, &copy))
            .map_err(|error| format!("could not copy Hako Bots to {}: {error}", copy.display()))?;
        log::info!("copied Hako Bots");
    }
    Ok(copy)
}

/// Whether both have the same files, with the same in them, and can be run
/// alike. What cannot be read is not the same.
fn is_same(one: &Path, other: &Path) -> bool {
    let (Ok(kind), Ok(other_kind)) = (fs::symlink_metadata(one), fs::symlink_metadata(other))
    else {
        return false;
    };
    if kind.is_dir() && other_kind.is_dir() {
        let (Ok(names), Ok(other_names)) = (names(one), names(other)) else {
            return false;
        };
        return names == other_names
            && names
                .iter()
                .all(|name| is_same(&one.join(name), &other.join(name)));
    }
    kind.is_file()
        && other_kind.is_file()
        && mode(&kind) == mode(&other_kind)
        && matches!((fs::read(one), fs::read(other)), (Ok(one), Ok(other)) if one == other)
}

/// The names of what is in `folder`, in order.
fn names(folder: &Path) -> io::Result<Vec<OsString>> {
    let mut names = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}

/// What a copy of the file has for its permissions, which is whether it can be
/// run.
fn mode(file: &fs::Metadata) -> u32 {
    if file.permissions().mode() & 0o100 == 0 {
        0o644
    } else {
        0o755
    }
}

/// Only with what is in the files: `fs::copy` would bring along the mark of a
/// download, for which macOS asks the user before it runs the copy.
fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for name in names(from)? {
        let (from, to) = (from.join(&name), to.join(&name));
        let kind = fs::symlink_metadata(&from)?;
        if kind.is_dir() {
            copy_folder(&from, &to)?;
            continue;
        }
        let mut file = File::create_new(&to)?;
        file.write_all(&fs::read(&from)?)?;
        file.set_permissions(Permissions::from_mode(mode(&kind)))?;
    }
    Ok(())
}

/// Removes whatever is at `path`, and not what a link there leads to.
fn remove(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(kind) if kind.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{MetadataExt, symlink};
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::testing::Folder;

    /// Becomes what it is given, and else says something and waits for the end.
    const SCRIPT: &str = r#"#!/bin/sh
if [ $# = 1 ]; then exec "$1"; fi
echo '{"conversation":"bot","what":"NotRunning"}'
cat >/dev/null
"#;

    /// Makes the app `folder` has for the one in Hako.app.
    fn make_app(folder: &Folder) -> PathBuf {
        let app = folder.join("Hako.app/Contents/Helpers").join(APP);
        write(&app.join("Contents/Info.plist"), "plist", 0o644);
        write(
            &app.join("Contents/_CodeSignature/CodeResources"),
            "signed",
            0o644,
        );
        write(&app.join(EXECUTABLE), SCRIPT, 0o755);
        app
    }

    fn write(file: &Path, content: &str, mode: u32) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
        fs::set_permissions(file, Permissions::from_mode(mode)).unwrap();
    }

    fn inode(file: &Path) -> u64 {
        fs::metadata(file).unwrap().ino()
    }

    #[test]
    fn makes_a_copy_and_leaves_it_while_it_is_the_same() {
        let folder = Folder::new();
        let app = make_app(&folder);
        let made = copy(&app, &folder.join("hako-bots")).unwrap();
        assert_eq!(made, folder.join("hako-bots/Hako Bots.app"));
        assert!(is_same(&app, &made));
        let first = inode(&made);

        copy(&app, &folder.join("hako-bots")).unwrap();
        assert_eq!(inode(&made), first);
    }

    #[test]
    fn makes_it_again_when_it_is_not_the_same() {
        type Change = fn(&Path);
        let changes: [(&str, Change); 9] = [
            ("another version", |app| {
                write(&app.join(EXECUTABLE), "older", 0o755);
            }),
            ("a file is missing", |app| {
                fs::remove_file(app.join("Contents/Info.plist")).unwrap();
            }),
            ("a file more", |app| {
                write(&app.join("Contents/more"), "", 0o644);
            }),
            ("it cannot be run", |app| {
                fs::set_permissions(app.join(EXECUTABLE), Permissions::from_mode(0o644)).unwrap();
            }),
            ("a file is a link to the same", |app| {
                let file = app.join(EXECUTABLE);
                fs::rename(&file, app.with_file_name("moved")).unwrap();
                symlink(app.with_file_name("moved"), file).unwrap();
            }),
            ("a file is a folder", |app| {
                fs::remove_file(app.join(EXECUTABLE)).unwrap();
                fs::create_dir(app.join(EXECUTABLE)).unwrap();
            }),
            ("it is a link to the same", |app| {
                fs::rename(app, app.with_file_name("moved")).unwrap();
                symlink(app.with_file_name("moved"), app).unwrap();
            }),
            ("it is a file", |app| {
                fs::remove_dir_all(app).unwrap();
                fs::write(app, "").unwrap();
            }),
            ("the last one was not done", |app| {
                fs::rename(app, app.with_file_name("new")).unwrap();
            }),
        ];
        for (what, change) in changes {
            let folder = Folder::new();
            let app = make_app(&folder);
            let made = copy(&app, &folder.join("hako-bots")).unwrap();
            change(&made);
            assert!(!is_same(&app, &made), "{what}");

            copy(&app, &folder.join("hako-bots")).unwrap();
            assert!(is_same(&app, &made), "{what}");
            assert!(!folder.join("hako-bots/new").exists(), "{what}");
        }
    }

    #[test]
    fn removes_a_link_and_not_what_it_leads_to() {
        let folder = Folder::new();
        let app = make_app(&folder);
        write(&folder.join("theirs/file"), "theirs", 0o644);
        fs::create_dir(folder.join("hako-bots")).unwrap();
        for name in ["new", APP] {
            symlink(folder.join("theirs"), folder.join("hako-bots").join(name)).unwrap();
        }
        symlink(folder.join("theirs/file"), folder.join("hako-bots/lock")).unwrap();
        copy(&app, &folder.join("hako-bots")).unwrap();
        assert_eq!(fs::read(folder.join("theirs/file")).unwrap(), b"theirs");
    }

    #[test]
    fn makes_one_when_it_is_asked_for_twice_at_once() {
        let folder = Folder::new();
        let app = make_app(&folder);
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let made = copy(&app, &folder.join("hako-bots")).unwrap();
                    assert!(is_same(&app, &made));
                });
            }
        });
    }

    #[test]
    fn says_so_when_there_is_none_to_copy() {
        let folder = Folder::new();
        let error = start_from(&folder.join("none"), folder.path(), |_| {})
            .err()
            .unwrap();
        assert!(error.starts_with("could not copy Hako Bots to "), "{error}");
        assert!(error.contains("hako-bots/Hako Bots.app: "), "{error}");
        // The tests do not run in an app.
        assert!(start(folder.path(), |_| {}).is_err());
    }

    #[test]
    fn starts_the_one_in_hako_with_the_copy() {
        let folder = Folder::new();
        let app = make_app(&folder);
        // And the next one, once that is over.
        for _ in 0..2 {
            let (tell, said) = channel();
            let bot =
                start_from(&app, folder.path(), move |what| tell.send(what).unwrap()).unwrap();
            let next = || said.recv_timeout(Duration::from_secs(30)).unwrap();
            assert_eq!(
                next(),
                Said::Message(Message {
                    conversation: "bot".into(),
                    what: What::NotRunning,
                })
            );
            drop(bot);
            assert_eq!(next(), Said::Over(Over::Itself(Why::Closed)));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn has_neither_the_mark_of_a_download_nor_backups() {
        use std::process::Command;

        fn has(mark: &str, path: &Path) -> bool {
            Command::new("xattr")
                .args(["-p", mark])
                .arg(path)
                .output()
                .unwrap()
                .status
                .success()
        }

        let folder = Folder::new();
        let app = make_app(&folder);
        let marked = Command::new("xattr")
            .args(["-r", "-w", "com.apple.quarantine", "0081;00000000;Safari;"])
            .arg(&app)
            .status()
            .unwrap();
        assert!(marked.success() && has("com.apple.quarantine", &app.join(EXECUTABLE)));

        let made = copy(&app, &folder.join("hako-bots")).unwrap();
        for path in [&made, &made.join(EXECUTABLE)] {
            assert!(!has("com.apple.quarantine", path));
        }
        assert!(has(
            "com.apple.metadata:com_apple_backup_excludeItem",
            &folder.join("hako-bots")
        ));
    }
}
