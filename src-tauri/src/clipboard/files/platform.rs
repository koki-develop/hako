//! What only macOS can tell of the files on its disks.

#[cfg(target_os = "macos")]
mod imp {
    use std::ptr;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2_foundation::{
        NSData, NSString, NSURL, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions,
    };

    use crate::clipboard::files::{Disk, File};

    pub struct Mac;

    impl Disk for Mac {
        fn file(&self, url: &str) -> Option<File> {
            autoreleasepool(|_| {
                let path = NSURL::URLWithString(&NSString::from_str(url))?
                    .filePathURL()?
                    .path()?;
                // It looks at the disk, and ends the URL of a folder with "/".
                let url = NSURL::fileURLWithPath(&path);
                // Without what would let another app read the file.
                let options = NSURLBookmarkCreationOptions::WithoutImplicitSecurityScope;
                let bookmark = url
                    .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
                        options, None, None,
                    )
                    .ok()?;
                Some(File {
                    place: address(&url)?,
                    bookmark: bookmark.to_vec(),
                })
            })
        }

        /// macOS looks where the file was first, and takes another that has its
        /// name there now for it.
        fn find(&self, bookmark: &[u8]) -> Option<String> {
            autoreleasepool(|_| {
                // Looking for a file on a disk that is not there would mount it,
                // and ask for the password of a server.
                let options = NSURLBookmarkResolutionOptions::WithoutUI
                    | NSURLBookmarkResolutionOptions::WithoutMounting
                    | NSURLBookmarkResolutionOptions::WithoutImplicitStartAccessing;
                // SAFETY: null is allowed where it would say whether the
                // bookmark is stale.
                let url = unsafe {
                    NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                        &NSData::with_bytes(bookmark),
                        options,
                        None,
                        ptr::null_mut(),
                    )
                };
                address(&url.ok()?)
            })
        }
    }

    fn address(url: &Retained<NSURL>) -> Option<String> {
        url.absoluteString().map(|address| address.to_string())
    }
}

// Linux has no bookmarks.
#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::clipboard::files::{Disk, File};

    pub struct Mac;

    impl Disk for Mac {
        fn file(&self, _url: &str) -> Option<File> {
            None
        }

        fn find(&self, _bookmark: &[u8]) -> Option<String> {
            None
        }
    }
}

pub use imp::*;

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::{Barrier, Mutex, MutexGuard, PoisonError};
    use std::time::Instant;

    use objc2_foundation::{NSFileManager, NSString, NSURL};

    use super::Mac;
    use crate::clipboard::files::{Disk, File, LIMIT, find_on, identity};
    use crate::testing::Folder;

    fn url(path: &Path) -> String {
        NSURL::fileURLWithPath(&NSString::from_str(path.to_str().unwrap()))
            .absoluteString()
            .unwrap()
            .to_string()
    }

    /// The URL as the Finder copies it, with a number in place of the path.
    fn numbered(path: &Path) -> String {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str().unwrap()))
            .fileReferenceURL()
            .unwrap()
            .absoluteString()
            .unwrap()
            .to_string();
        assert!(url.starts_with("file:///.file/id="), "{url}");
        url
    }

    /// Whether the file is where the path says, however macOS writes it.
    fn is_at(place: Option<String>, path: &Path) -> bool {
        // The folder of the tests is behind a link, and macOS says what is
        // behind it.
        let path = path.canonicalize().unwrap();
        place.is_some_and(|place| identity([place.as_str()]) == identity([url(&path).as_str()]))
    }

    fn write(path: PathBuf) -> PathBuf {
        fs::write(&path, "before").unwrap();
        path
    }

    fn copied(path: &Path) -> File {
        Mac.file(&numbered(path)).expect("the file is remembered")
    }

    #[test]
    fn a_number_becomes_the_place_of_the_file() {
        let folder = Folder::new();
        let file = write(folder.join("見積が.txt"));
        assert!(is_at(Some(copied(&file).place), &file));
        let inner = folder.join("請求書");
        fs::create_dir(&inner).unwrap();
        let place = copied(&inner).place;
        assert!(place.ends_with('/'), "{place}");
        assert!(is_at(Some(place), &inner));
    }

    #[test]
    fn a_path_is_the_same_file_as_its_number() {
        let folder = Folder::new();
        // A path through a link stays one, and is another file to Hako.
        let file = write(folder.join("見積が.txt")).canonicalize().unwrap();
        let by_path = Mac.file(&url(&file)).unwrap();
        assert_eq!(
            identity([by_path.place.as_str()]),
            identity([copied(&file).place.as_str()])
        );
    }

    #[test]
    fn what_is_not_a_file_that_is_there_is_not_remembered() {
        let folder = Folder::new();
        let file = write(folder.join("gone.txt"));
        let number = numbered(&file);
        fs::remove_file(&file).unwrap();
        for gone in [number, url(&file), "https://example.com/a.txt".to_owned()] {
            assert_eq!(Mac.file(&gone), None, "{gone}");
        }
    }

    #[test]
    fn finds_a_file_that_was_renamed_and_moved() {
        let folder = Folder::new();
        fs::create_dir_all(folder.join("from")).unwrap();
        fs::create_dir_all(folder.join("to")).unwrap();
        let (file, moved) = (write(folder.join("from/a.txt")), folder.join("to/b.txt"));
        let bookmark = copied(&file).bookmark;
        fs::rename(&file, &moved).unwrap();
        assert!(is_at(find_on(&Mac, &bookmark), &moved));
        // And once the folder it is in was renamed.
        fs::rename(folder.join("to"), folder.join("renamed")).unwrap();
        assert!(is_at(
            find_on(&Mac, &bookmark),
            &folder.join("renamed/b.txt")
        ));
    }

    #[test]
    fn finds_what_has_the_name_of_the_file_where_it_was() {
        let folder = Folder::new();
        let file = write(folder.join("a.txt"));
        let bookmark = copied(&file).bookmark;
        // As most apps save: a new file takes the place of the one before.
        fs::rename(write(folder.join("new")), &file).unwrap();
        assert!(is_at(find_on(&Mac, &bookmark), &file));
        // And another file, while the one that was copied is elsewhere.
        let bookmark = copied(&file).bookmark;
        fs::rename(&file, folder.join("elsewhere.txt")).unwrap();
        write(file.clone());
        assert!(is_at(find_on(&Mac, &bookmark), &file));
    }

    /// macOS then has neither the path nor the number of the one copied.
    #[test]
    fn does_not_find_a_file_that_was_moved_and_then_saved_as_another() {
        let folder = Folder::new();
        let (file, moved) = (write(folder.join("a.txt")), folder.join("b.txt"));
        let bookmark = copied(&file).bookmark;
        fs::rename(&file, &moved).unwrap();
        fs::rename(write(folder.join("new")), &moved).unwrap();
        assert_eq!(find_on(&Mac, &bookmark), None);
    }

    #[test]
    fn does_not_find_a_file_that_is_deleted_or_in_the_trash() {
        let folder = Folder::new();
        let file = write(folder.join("a.txt"));
        let bookmark = copied(&file).bookmark;
        fs::remove_file(&file).unwrap();
        assert_eq!(find_on(&Mac, &bookmark), None);

        let file = write(folder.join("hako-test-of-the-trash.txt"));
        let bookmark = copied(&file).bookmark;
        let mut thrown = None;
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(
                &NSURL::fileURLWithPath(&NSString::from_str(file.to_str().unwrap())),
                Some(&mut thrown),
            )
            .unwrap();
        let found = (Mac.find(&bookmark), find_on(&Mac, &bookmark));
        let thrown = thrown.unwrap().path().unwrap().to_string();
        fs::remove_file(thrown).unwrap();
        assert!(found.0.is_some(), "macOS finds it in the trash");
        assert_eq!(found.1, None);
    }

    #[test]
    fn remembers_and_finds_a_thousand_files_in_time() {
        let folder = Folder::new();
        let files: Vec<PathBuf> = (0..1000)
            .map(|number| write(folder.join(format!("{number}.txt"))))
            .collect();
        let started = Instant::now();
        let bookmarks: Vec<Vec<u8>> = files.iter().map(|file| copied(file).bookmark).collect();
        let remembered = started.elapsed();
        assert!(remembered < LIMIT, "{remembered:?}");
        assert!(
            bookmarks
                .iter()
                .all(|bookmark| find_on(&Mac, bookmark).is_some())
        );
        let found = started.elapsed() - remembered;
        assert!(found < LIMIT, "{found:?}");
    }

    /// A disk of its own, in a file.
    struct Usb {
        folder: Folder,
        _alone: Option<MutexGuard<'static, ()>>,
    }

    impl Usb {
        fn new(format: &str) -> Usb {
            static PLUGGED_IN: Mutex<()> = Mutex::new(());
            let usb = Usb {
                _alone: std::env::var_os("HAKO_PROBE_BEFORE")
                    .is_none()
                    .then(|| PLUGGED_IN.lock().unwrap_or_else(PoisonError::into_inner)),
                folder: Folder::new(),
            };
            let made = ["image", "create", "blank", "--fs", format, "--size", "50m"];
            diskutil(&made, &[&usb.image()]);
            fs::create_dir(usb.path()).unwrap();
            usb.plug_in();
            usb
        }

        fn image(&self) -> PathBuf {
            self.folder.join("usb.dmg")
        }

        fn path(&self) -> PathBuf {
            self.folder.join("usb")
        }

        fn plug_in(&self) {
            diskutil(
                &["image", "attach", "--nobrowse", "--mountPoint"],
                &[&self.path(), &self.image()],
            );
        }

        fn pull_out(&self) {
            diskutil(&["eject"], &[&self.path()]);
        }
    }

    impl Drop for Usb {
        fn drop(&mut self) {
            // It fails when it is out already.
            let _ = Command::new("diskutil")
                .arg("eject")
                .arg(self.path())
                .output();
        }
    }

    fn diskutil(arguments: &[&str], paths: &[&Path]) {
        let output = Command::new("diskutil")
            .args(arguments)
            .args(paths)
            .output()
            .unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
    }

    #[test]
    fn a_file_is_gone_while_its_disk_is() {
        for format in ["APFS", "ExFAT"] {
            let usb = Usb::new(format);
            let file = write(usb.path().join("a.txt"));
            let bookmark = copied(&file).bookmark;
            usb.pull_out();
            let started = Instant::now();
            assert_eq!(find_on(&Mac, &bookmark), None, "{format}");
            assert!(
                started.elapsed() < LIMIT,
                "{format}: {:?}",
                started.elapsed()
            );
            usb.plug_in();
            assert!(is_at(find_on(&Mac, &bookmark), &file), "{format}");
        }
    }

    #[test]
    fn finds_a_moved_file_only_on_a_disk_with_numbers_for_files() {
        for (format, finds) in [("APFS", true), ("ExFAT", false)] {
            let usb = Usb::new(format);
            let (file, moved) = (write(usb.path().join("a.txt")), usb.path().join("b.txt"));
            let bookmark = copied(&file).bookmark;
            fs::rename(&file, &moved).unwrap();
            let found = find_on(&Mac, &bookmark);
            if finds {
                assert!(is_at(found, &moved), "{format}");
            } else {
                assert_eq!(found, None, "{format}");
            }
        }
    }

    #[test]
    #[expect(clippy::print_stderr, reason = "a probe, not for merge")]
    fn probe_of_two_tests_at_once() {
        let Ok(times) = std::env::var("HAKO_PROBE_TIMES") else {
            return;
        };
        let start = Barrier::new(2);
        for time in 0..times.parse::<usize>().unwrap() {
            std::thread::scope(|scope| {
                // As a_file_is_gone_while_its_disk_is does.
                let kept = scope.spawn(|| {
                    start.wait();
                    let usb = Usb::new("ExFAT");
                    let folder = usb.path().canonicalize().unwrap();
                    let bookmark = copied(&write(usb.path().join("a.txt"))).bookmark;
                    usb.pull_out();
                    let gone = find_on(&Mac, &bookmark);
                    usb.plug_in();
                    let back = find_on(&Mac, &bookmark);
                    (folder, gone, back)
                });
                // As finds_a_moved_file_only_on_a_disk_with_numbers_for_files.
                let renamed = scope.spawn(|| {
                    start.wait();
                    let usb = Usb::new("ExFAT");
                    let folder = usb.path().canonicalize().unwrap();
                    let (file, moved) = (write(usb.path().join("a.txt")), usb.path().join("b.txt"));
                    let bookmark = copied(&file).bookmark;
                    fs::rename(&file, &moved).unwrap();
                    let found = find_on(&Mac, &bookmark);
                    let there = found
                        .as_ref()
                        .map(|url| Path::new(url.strip_prefix("file://").unwrap()).exists());
                    (folder, found, there)
                });
                let (kept, gone, back) = kept.join().unwrap();
                let (own, found, there) = renamed.join().unwrap();
                let verdict = match &found {
                    None => "passes",
                    Some(url) if url.contains(kept.to_str().unwrap()) => {
                        "FAILS: a.txt of the other test"
                    }
                    Some(url) if url.contains(own.to_str().unwrap()) => {
                        "FAILS: a.txt of its own disk"
                    }
                    Some(_) => "FAILS: elsewhere",
                };
                let other = if gone.is_some() {
                    ", and the disk that is out: FAILS"
                } else {
                    ""
                };
                let back = back.is_some_and(|url| url.contains(kept.to_str().unwrap()));
                eprintln!("probe {time}: {verdict} exists={there:?}{other} back={back}");
            });
        }
    }

    /// The folder whose files a process may not read, which is what macOS does
    /// until the user lets an app read those on the desktop.
    const CLOSED: &str = "HAKO_TEST_CLOSED_FOLDER";

    #[test]
    fn needs_no_permission_to_read_the_files() {
        let folder = Folder::new();
        write(folder.join("a.txt"));
        let closed = folder.path().canonicalize().unwrap();
        let status = Command::new("/usr/bin/sandbox-exec")
            .arg("-p")
            .arg(format!(
                "(version 1)(allow default)(deny file-read-data (subpath {closed:?}))"
            ))
            .arg(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "clipboard::files::platform::tests::works_without_reading",
            ])
            .env(CLOSED, &closed)
            .status()
            .unwrap();
        assert!(status.success(), "{status}");
    }

    #[test]
    fn works_without_reading() {
        let Some(closed) = std::env::var_os(CLOSED).map(PathBuf::from) else {
            return;
        };
        let (file, moved) = (closed.join("a.txt"), closed.join("b.txt"));
        assert!(fs::read(&file).is_err(), "the file could be read");
        let bookmark = copied(&file).bookmark;
        fs::rename(&file, &moved).unwrap();
        assert!(is_at(find_on(&Mac, &bookmark), &moved));
    }
}
