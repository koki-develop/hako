//! The record as one file to hand to someone: what every file of the record
//! holds, oldest first, below which Hako and which macOS it is of. It is made in
//! the downloads folder, where macOS lets an app make a file without asking the
//! user. Reading the folder would ask, so it is not looked into.

mod platform;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};
use tauri_plugin_log::TimezoneStrategy;

use crate::base::items::Outcome;
use crate::base::launcher;
use crate::support::dialog::{self, Dialog};
use crate::support::icon::with_pool;
use crate::support::logging::{FILE_NAME, home, without_home};
use crate::support::system;

/// Makes the file from the launcher, whose place the Finder takes. When it cannot
/// be made, the keyboard goes back to the app that had it.
pub fn show_file(app: &AppHandle) -> Outcome {
    let (outcome, report) = Outcome::later();
    hand_on(app, |app, shown| {
        match &shown {
            // The Finder takes the keyboard, so this hides the window alone.
            Ok(()) => launcher::hide_window(app),
            Err(_) => launcher::hide(app),
        }
        report.send(shown);
    });
    outcome
}

/// Makes the file from the hotkey, whatever is in front. The Finder takes the place of the
/// launcher too, where that shows.
pub fn show_file_by_hotkey(app: &AppHandle) {
    hand_on(app, |app, shown| match shown {
        Ok(()) => launcher::give_way(app),
        Err(_) => launcher::hide(app),
    });
}

/// Makes the file from the settings, which stay as they are.
#[tauri::command]
pub fn show_log_file(app: AppHandle) {
    hand_on(&app, |_, _| {});
}

/// Makes the file and shows it in the Finder, or says in a dialog that it cannot
/// be made. `then` runs on the main thread, after the Finder was asked and before
/// the dialog shows.
fn hand_on(app: &AppHandle, then: impl FnOnce(&AppHandle, Result<(), String>) + Send + 'static) {
    let app = app.clone();
    // The record is up to 5 MB, and the dialog waits for the user.
    std::thread::spawn(move || {
        let made = with_pool(|| make(&app))
            .map_err(|error| format!("failed to make a file of the record: {error}"));
        match &made {
            Ok(_) => log::info!("made a file of the record in the downloads folder"),
            Err(error) => log::error!("{error}"),
        }
        let failed = made.is_err();
        let handle = app.clone();
        system::on_main_thread(&app, move || {
            let shown = made.map(|file| system::show_in_finder(&file));
            then(&handle, shown);
        });
        if failed {
            dialog::show(&Dialog {
                title: "ログファイルの作成に失敗しました".to_owned(),
                message: "元のログは ~/Library/Logs/me.koki.hako にあります。".to_owned(),
                accept: "OK",
                decline: None,
            });
        }
    });
}

/// Makes the file, and gives where it is.
fn make(app: &AppHandle) -> Result<PathBuf, String> {
    let paths = app.path();
    let downloads = paths
        .download_dir()
        .map_err(|error| format!("could not find the downloads folder: {error}"))?;
    let record = paths
        .app_log_dir()
        .map_err(|error| format!("could not find the folder of the record: {error}"))
        .and_then(|folder| {
            read(&folder).map_err(|error| format!("could not read the record: {error}"))
        })?;
    let hako = format!("Hako {} ({})", app.package_info().version, crate::commit());
    let text = text(&hako, &platform::system(), &record, &home(app));
    let now = TimezoneStrategy::UseLocal.get_now();
    let (year, month, day) = now.to_calendar_date();
    let file = downloads.join(file_name((year, month.into(), day), now.to_hms()));
    write(&file, &text).map_err(|error| format!("could not write it: {error}"))?;
    Ok(file)
}

/// What the files of the record in the folder hold, oldest first.
fn read(folder: &Path) -> io::Result<String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        // As the plugin names a file it sets aside, by the time it did.
        if name.starts_with(&format!("{FILE_NAME}_")) && name.ends_with(".log") {
            files.push(name);
        }
    }
    files.sort();
    files.push(format!("{FILE_NAME}.log"));

    let mut record = String::new();
    for file in files {
        let held = fs::read(folder.join(file))?;
        record.push_str(&String::from_utf8_lossy(&held));
        // As when Hako was stopped while it wrote a line.
        if !record.is_empty() && !record.ends_with('\n') {
            record.push('\n');
        }
    }
    Ok(record)
}

/// What the file holds: which Hako and which system it is of, and the record.
fn text(hako: &str, system: &str, record: &str, home: &str) -> String {
    // What an earlier Hako recorded still has the home folder in it.
    let record = without_home(record, home);
    format!("{hako}\n{system}\n\n{record}")
}

/// The name of a file made then: the date, and the hours, minutes and seconds.
fn file_name((year, month, day): (i32, u8, u8), (hour, minute, second): (u8, u8, u8)) -> String {
    // The Finder shows a colon as a slash, so the time has none, as in the names
    // of screenshots.
    format!("Hako ログ {year}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02}.txt")
}

/// Writes the file whole, or leaves none.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(text.as_bytes()).inspect_err(|_| {
        // What failed is worth telling, and not that this did as well.
        let _ = fs::remove_file(path);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn reads_the_files_of_the_record_oldest_first() {
        let folder = Folder::new();
        for (name, held) in [
            ("hako.log", "5\n"),
            ("hako_2026-12-22_09-00-00.log", "2\n"),
            ("hako_2026-12-22_10-00-00_1.log", "4\n"),
            ("hako_2026-12-22_10-00-00.log", "3\n"),
            ("hako_2025-12-31_23-59-59.log", "1\n"),
        ] {
            fs::write(folder.join(name), held).unwrap();
        }

        assert_eq!(read(folder.path()).unwrap(), "1\n2\n3\n4\n5\n");
    }

    #[test]
    fn reads_no_other_file_of_the_folder() {
        let folder = Folder::new();
        fs::write(folder.join("hako.log"), "1\n").unwrap();
        fs::write(folder.join(".DS_Store"), "x").unwrap();
        fs::write(folder.join("hako_notes.txt"), "x").unwrap();
        fs::write(folder.join("other.log"), "x").unwrap();

        assert_eq!(read(folder.path()).unwrap(), "1\n");
    }

    #[test]
    fn reads_a_record_with_a_line_cut_off_and_bytes_that_are_no_text() {
        let folder = Folder::new();
        fs::write(folder.join("hako_2026-12-22_10-00-00.log"), b"cut \xff").unwrap();
        fs::write(folder.join("hako.log"), "next\n").unwrap();

        assert_eq!(read(folder.path()).unwrap(), "cut \u{fffd}\nnext\n");
    }

    #[test]
    fn has_no_record_to_read_without_the_file_written_to() {
        let folder = Folder::new();
        fs::write(folder.join("hako_2026-12-22_10-00-00.log"), "1\n").unwrap();

        assert!(read(folder.path()).is_err());
        assert!(read(&folder.join("gone")).is_err());
    }

    #[test]
    fn starts_with_the_versions_and_has_no_home_folder() {
        let record = "opened /Users/someone/Applications/A.app\nopened ~/Applications/B.app\n";

        assert_eq!(
            text(
                "Hako 1.2.3 (abc1234)",
                "macOS 27.0.1",
                record,
                "/Users/someone"
            ),
            "Hako 1.2.3 (abc1234)\nmacOS 27.0.1\n\n\
             opened ~/Applications/A.app\nopened ~/Applications/B.app\n"
        );
    }

    #[test]
    fn names_the_file_by_the_time_with_every_number_as_long() {
        assert_eq!(
            file_name((2027, 1, 2), (3, 4, 5)),
            "Hako ログ 2027-01-02 03.04.05.txt"
        );
    }

    #[test]
    fn writes_the_file_anew_when_it_is_there() {
        let folder = Folder::new();
        let file = folder.join("a.txt");
        write(&file, "a longer text").unwrap();
        write(&file, "text").unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "text");
    }

    #[test]
    fn makes_no_file_in_a_folder_that_is_gone() {
        let folder = Folder::new();

        assert!(write(&folder.join("gone/a.txt"), "text").is_err());
    }

    /// Linux has a file that opens and takes nothing, as a full disk does.
    #[cfg(target_os = "linux")]
    #[test]
    fn leaves_no_file_that_could_not_be_written_whole() {
        let folder = Folder::new();
        let file = folder.join("a.txt");
        std::os::unix::fs::symlink("/dev/full", &file).unwrap();

        assert!(write(&file, "text").is_err());
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    }
}
