//! The files that were copied on this Mac, for the clipboard history: how each
//! is remembered, and where it is now. No Tauri types.
//!
//! What is in a file is never read, as macOS asks the user before an app reads
//! one on the desktop or in the documents. What is done here works even where
//! reading is denied.
//!
//! A disk that does not answer, as one of a server that is gone, holds up
//! whoever asks it anything. So the files are touched only in a process of its
//! own: the one that reads the clipboard (`read.rs`), or the executable of Hako
//! started with [`ARGUMENT`], which says where files are now and ends.

mod platform;

use std::fmt;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use percent_encoding::percent_decode_str;
use unicode_normalization::UnicodeNormalization;

use crate::support::clipboard::FILE;
use crate::support::clipboard::message::{self, End, Sender};
use crate::support::system::end_this_process_after;

pub use platform::Mac;

/// What Hako is started with to say where files are now. It is told which ones
/// through standard input, as every app can see the arguments of a process.
const ARGUMENT: &str = "--find-copied-files";

/// How long looking for the files of one copy can take.
const LIMIT: Duration = Duration::from_secs(5);

/// The form of the bookmark of a file. It is Hako's own, and is never put on
/// the clipboard.
pub const BOOKMARK: &str = "me.koki.hako.bookmark";

/// The folders that things thrown away go to: of the disk macOS is on and of
/// iCloud Drive, and of any other disk.
const TRASH: [&str; 2] = [".Trash", ".Trashes"];

/// A file, or a folder, that was copied.
#[derive(Clone, PartialEq)]
pub struct File {
    /// Its URL when it was copied, which ends with "/" for a folder.
    pub place: String,
    /// What macOS finds it with after it was moved or renamed.
    pub bookmark: Vec<u8>,
}

/// Without where it is, so that the name of a file never gets into the record.
impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a file (bookmark of {} bytes)", self.bookmark.len())
    }
}

/// What macOS knows of the files on its disks. Whoever asks waits for the disk.
pub trait Disk {
    /// The file of a URL as it was copied. The Finder copies one that has a
    /// number in place of the path, which means nothing once the Mac restarted.
    fn file(&self, url: &str) -> Option<File>;
    /// The URL of where the file of a bookmark is now.
    fn find(&self, bookmark: &[u8]) -> Option<String>;
}

/// The files of the URLs that were copied together, or None when one of them
/// cannot be remembered: pasting the others would leave it out silently. Called
/// in the process that reads the clipboard.
pub fn remember<'a>(
    disk: &impl Disk,
    urls: impl IntoIterator<Item = &'a str>,
) -> Option<Vec<File>> {
    urls.into_iter().map(|url| disk.file(url)).collect()
}

/// The name of the file at the place, as it is shown and searched for.
pub fn name(place: &str) -> String {
    let name = place.trim_end_matches('/').rsplit_once('/');
    // The disk macOS is on has no name in its URL.
    name.map_or_else(|| "/".to_owned(), |(_, name)| readable(name))
}

/// The folder the file at the place is in, as someone writes it who is at home in
/// the folder `home`.
pub fn folder(place: &str, home: Option<&str>) -> String {
    let path = readable(place.strip_prefix("file://").unwrap_or(place));
    let path = path.trim_end_matches('/');
    let folder = match path.rsplit_once('/') {
        Some(("", _)) | None => "/",
        Some((folder, _)) => folder,
    };
    let at_home = home.and_then(|home| folder.strip_prefix(home));
    match at_home {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("~{rest}"),
        _ => folder.to_owned(),
    }
}

/// What is the same for the same files copied again, in any order. Apps write
/// the URL of a file differently: with or without the "/" of a folder, and with
/// "が" as one character or as two.
pub fn identity<'a>(places: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut places: Vec<String> = places
        .into_iter()
        .map(|place| readable(place.trim_end_matches('/')))
        .collect();
    places.sort_unstable();
    places
}

fn readable(url: &str) -> String {
    percent_decode_str(url).decode_utf8_lossy().nfc().collect()
}

/// Where each file is now, by its bookmark, or None for one that is gone or in
/// the trash. When a disk does not answer in time, that is None for all of them:
/// they are pasted together or not at all.
pub fn find(bookmarks: Vec<Vec<u8>>) -> io::Result<Vec<Option<String>>> {
    let executable = std::env::current_exe()?;
    find_with(this_executable(&executable), bookmarks, LIMIT)
}

/// The command that starts this executable to say where files are now.
fn this_executable(path: &Path) -> Command {
    let mut command = Command::new(path);
    command.arg(ARGUMENT);
    command
}

fn find_with(
    mut command: Command,
    bookmarks: Vec<Vec<u8>>,
    limit: Duration,
) -> io::Result<Vec<Option<String>>> {
    let mut process = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let pipes = process.stdin.take().zip(process.stdout.take());
    let mut places = vec![None; bookmarks.len()];
    let (sender, answer) = mpsc::channel();
    // A disk can hold the process up so that not even the system can end it.
    // Only this thread waits for it then.
    thread::spawn(move || {
        let received = pipes.map(|(to, from)| {
            // It fails when the process ended already, which its answer tells.
            let _ = ask(to, &bookmarks);
            message::receive(from)
        });
        let status = process.wait();
        // It fails when the answer came too late.
        let _ = sender.send((received.unwrap_or_default(), status));
    });
    let Ok((received, status)) = answer.recv_timeout(limit) else {
        log::error!(
            "did not find out where {} copied files are: it took too long",
            places.len()
        );
        return Ok(places);
    };
    if received.end.is_none() {
        let ended = status.map_or_else(|error| error.to_string(), |status| status.to_string());
        log::error!(
            "did not find out where {} copied files are: the process that looks for them ended with {ended}",
            places.len()
        );
    }
    for found in received.contents {
        if let Some(place) = places.get_mut(found.item) {
            *place = String::from_utf8(found.data).ok();
        }
    }
    Ok(places)
}

fn ask(to: impl Write, bookmarks: &[Vec<u8>]) -> io::Result<()> {
    let mut sender = Sender::new(to);
    for (item, bookmark) in bookmarks.iter().enumerate() {
        sender.content(item, BOOKMARK, bookmark)?;
    }
    sender.ended(End::Whole)
}

/// Says on standard output where the files that standard input tells of are, if
/// this process was started for that, and says whether it was.
pub fn find_if_asked(mut arguments: impl Iterator<Item = String>) -> bool {
    if !arguments.any(|argument| argument == ARGUMENT) {
        return false;
    }
    end_this_process_after(LIMIT);
    // It fails when Hako is gone, and then nobody waits for it.
    let _ = answer(&Mac, io::stdin().lock(), io::stdout().lock());
    true
}

fn answer(disk: &impl Disk, from: impl Read, to: impl Write) -> io::Result<()> {
    let asked = message::receive(from).contents;
    let mut sender = Sender::new(to);
    for file in asked {
        if let Some(place) = find_on(disk, &file.data) {
            sender.content(file.item, FILE, place.as_bytes())?;
        }
    }
    sender.ended(End::Whole)
}

/// Where the file is, unless it was thrown away.
fn find_on(disk: &impl Disk, bookmark: &[u8]) -> Option<String> {
    disk.find(bookmark)
        .filter(|place| !place.split('/').any(|folder| TRASH.contains(&folder)))
}

#[cfg(test)]
pub mod testing {
    use super::{Disk, File};

    /// Remembers a file by its URL alone, and has some of them moved, thrown
    /// away or deleted since.
    pub struct Fake;

    pub const REPORT: &str = "file:///Users/koki/Desktop/report.pdf";
    pub const PHOTO: &str = "file:///Users/koki/Desktop/photo.png";
    pub const FOLDER: &str = "file:///Users/koki/Desktop/bills/";
    pub const MOVED: &str = "file:///Users/koki/Desktop/moved.pdf";
    pub const MOVED_TO: &str = "file:///Users/koki/Documents/moved.pdf";
    pub const DELETED: &str = "file:///Users/koki/Desktop/deleted.pdf";

    impl Disk for Fake {
        fn file(&self, url: &str) -> Option<File> {
            (url != DELETED).then(|| File {
                place: url.to_owned(),
                bookmark: url.as_bytes().to_owned(),
            })
        }

        fn find(&self, bookmark: &[u8]) -> Option<String> {
            match std::str::from_utf8(bookmark).unwrap() {
                DELETED => None,
                MOVED => Some(MOVED_TO.to_owned()),
                place => Some(place.to_owned()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::time::Instant;

    use super::testing::{DELETED, FOLDER, Fake, MOVED, MOVED_TO, PHOTO, REPORT};
    use super::*;

    /// Longer than any of these takes, unless it hangs.
    const PATIENCE: Duration = Duration::from_secs(20);

    fn places(files: &[File]) -> Vec<&str> {
        files.iter().map(|file| file.place.as_str()).collect()
    }

    fn bookmarks(places: &[&str]) -> Vec<Vec<u8>> {
        places
            .iter()
            .map(|place| place.as_bytes().to_owned())
            .collect()
    }

    #[test]
    fn says_which_folder_a_file_is_in() {
        for (place, folder_of_it) in [
            (REPORT, "~/Desktop"),
            (FOLDER, "~/Desktop"),
            ("file:///Users/koki/a.txt", "~"),
            ("file:///Users/koki/%E8%A6%8B%E7%A9%8D/a%20b.pdf", "~/見積"),
            ("file:///Users/kokichi/a.txt", "/Users/kokichi"),
            ("file:///Volumes/USB/", "/Volumes"),
            ("file:///Applications", "/"),
        ] {
            assert_eq!(folder(place, Some("/Users/koki")), folder_of_it, "{place}");
        }
        assert_eq!(folder(REPORT, None), "/Users/koki/Desktop");
    }

    #[test]
    fn remembers_all_that_was_copied_together() {
        let files = remember(&Fake, [REPORT, PHOTO, FOLDER]).unwrap();
        assert_eq!(places(&files), [REPORT, PHOTO, FOLDER]);
    }

    #[test]
    fn remembers_none_when_one_cannot_be() {
        assert_eq!(remember(&Fake, [REPORT, DELETED, PHOTO]), None);
    }

    #[test]
    fn the_name_is_the_last_part_of_the_place() {
        for (place, expected) in [
            (REPORT, "report.pdf"),
            (FOLDER, "bills"),
            ("file:///Volumes/USB/", "USB"),
            ("file:///", "/"),
            ("file:///Applications/TextEdit.app/", "TextEdit.app"),
            ("file:///a/100%25%20off.txt", "100% off.txt"),
            // "が" as two characters, as macOS writes it in a URL it makes of a
            // path, is found with "が" as one, as it is typed.
            ("file:///a/%E3%81%8B%E3%82%99.txt", "が.txt"),
        ] {
            assert_eq!(name(place), expected, "{place}");
        }
    }

    #[test]
    fn the_same_files_are_the_same_however_they_were_copied() {
        for (one, other) in [
            (vec![REPORT, PHOTO], vec![PHOTO, REPORT]),
            (vec![FOLDER], vec!["file:///Users/koki/Desktop/bills"]),
            (
                vec!["file:///a/%E3%81%8C.txt"],
                vec!["file:///a/%E3%81%8B%E3%82%99.txt"],
            ),
        ] {
            assert_eq!(identity(one.clone()), identity(other), "{one:?}");
        }
    }

    #[test]
    fn other_files_are_not_the_same() {
        for (one, other) in [
            (vec![REPORT, PHOTO], vec![REPORT]),
            (
                vec![REPORT],
                vec!["file:///Users/koki/Documents/report.pdf"],
            ),
        ] {
            assert_ne!(identity(one.clone()), identity(other), "{one:?}");
        }
    }

    #[test]
    fn a_file_in_the_trash_is_gone() {
        for place in [
            "file:///Users/koki/.Trash/report.pdf",
            "file:///Users/koki/.Trash/bills/report.pdf",
            "file:///Users/koki/Library/Mobile%20Documents/com~apple~CloudDocs/.Trash/report.pdf",
            "file:///Volumes/USB/.Trashes/501/report.pdf",
        ] {
            assert_eq!(find_on(&Fake, place.as_bytes()), None, "{place}");
        }
        for place in [REPORT, "file:///Users/koki/Trash/report.pdf"] {
            assert_eq!(
                find_on(&Fake, place.as_bytes()).as_deref(),
                Some(place),
                "{place}"
            );
        }
    }

    #[test]
    fn says_nothing_of_a_file_when_it_is_recorded() {
        let file = Fake.file(REPORT).unwrap();
        assert_eq!(format!("{file:?}"), "a file (bookmark of 37 bytes)");
    }

    /// What a process plays in the place of the one that looks for files.
    const PLAYS: &str = "HAKO_TEST_PLAYS_FINDING";
    const ANSWERS: &str = "answers";
    const HANGS: &str = "hangs";
    const FAILS: &str = "fails";

    /// As the tests of `recorder.rs` do it: this test starts itself again, and
    /// the pipe it answers through is handed on as another file, as `cargo
    /// test` prints to standard output on its own.
    fn plays(part: &str) -> Command {
        let mut command = Command::new("sh");
        command
            .args(["-c", r#"exec "$0" --exact "$1" 3>&1 1>/dev/null"#])
            .arg(std::env::current_exe().unwrap())
            .arg("features::clipboard::files::tests::plays_the_process_that_finds")
            .env(PLAYS, part);
        command
    }

    #[test]
    fn plays_the_process_that_finds() {
        let Ok(part) = std::env::var(PLAYS) else {
            return;
        };
        let pipe = OpenOptions::new().write(true).open("/dev/fd/3").unwrap();
        match part.as_str() {
            ANSWERS => answer(&Fake, io::stdin().lock(), pipe).unwrap(),
            HANGS => thread::sleep(PATIENCE / 2),
            FAILS => std::process::exit(3),
            _ => unreachable!(),
        }
    }

    #[test]
    fn says_of_each_file_where_it_is() {
        let found = find_with(
            plays(ANSWERS),
            bookmarks(&[REPORT, DELETED, MOVED]),
            PATIENCE,
        );
        assert_eq!(
            found.unwrap(),
            [Some(REPORT.to_owned()), None, Some(MOVED_TO.to_owned())]
        );
    }

    #[test]
    fn finds_more_files_than_a_pipe_holds() {
        let place = format!("{REPORT}{}", "x".repeat(1000));
        let found = find_with(
            plays(ANSWERS),
            vec![place.as_bytes().to_owned(); 1000],
            PATIENCE,
        );
        assert_eq!(found.unwrap(), vec![Some(place); 1000]);
    }

    #[test]
    fn a_disk_that_does_not_answer_is_not_waited_for() {
        let started = Instant::now();
        // More than a pipe holds, so that the process does not take all of it.
        let found = find_with(
            plays(HANGS),
            vec![vec![0; 1000]; 1000],
            Duration::from_millis(500),
        );
        assert_eq!(found.unwrap(), vec![None; 1000]);
        assert!(started.elapsed() < PATIENCE / 4, "{:?}", started.elapsed());
    }

    #[test]
    fn files_are_gone_when_the_process_fails() {
        let found = find_with(plays(FAILS), bookmarks(&[REPORT]), PATIENCE);
        assert_eq!(found.unwrap(), [None]);
    }

    #[test]
    fn a_process_that_cannot_be_started_is_an_error() {
        let command = Command::new("/there/is/no/such/file");
        assert!(find_with(command, bookmarks(&[REPORT]), PATIENCE).is_err());
    }

    #[test]
    fn starts_hako_itself_to_find_files() {
        let command = this_executable("/Applications/Hako.app/Contents/MacOS/hako".as_ref());
        assert_eq!(command.get_args().collect::<Vec<_>>(), [ARGUMENT]);
    }

    #[test]
    fn only_the_argument_asks_for_files() {
        assert!(!find_if_asked(["hako".to_owned()].into_iter()));
    }
}
