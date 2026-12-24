//! What was copied, kept for as long as the user chose (`period.rs`) in a file of
//! its own: `history.db`, in the folder `clipboard` of Hako's data folder.
//! Passwords are copied too, so the file is encrypted (`key.rs`), and what was
//! deleted is not left in it.
//! `keeping.rs` writes in it what was copied, and the images are in files beside
//! it (`images.rs`). No Tauri types.
//!
//! SQLite leaves what it deletes in the file, even where it writes zeros over
//! it (`secure_delete`), so the file is made again without it: `VACUUM`. That
//! takes about a second for 50 MB, in which nothing else can use the history,
//! so it is not done at each deletion but when Hako starts and in [`tidy`].
//!
//! [`tidy`]: History::tidy

mod digest;
mod files;
pub mod images;
mod keeping;
pub mod key;
mod platform;
#[cfg(test)]
mod testing;

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::{Connection, Params, Transaction, TransactionBehavior, params};
use rusqlite_migration::{M, Migrations};

pub use digest::Digest;
use files::Files;
use key::{Key, Keychain};
pub use platform::TeamKeychain;

use super::message::Content;
use super::read;
use crate::store::{Failure, Store, open_or_start_again};

const FILE_NAME: &str = "history.db";

/// The name of the folder of the images, beside it.
const IMAGES: &str = "images";

/// Every change to the tables, oldest first, as in `store.rs`.
const MIGRATIONS: &[M<'static>] = &[
    // What was copied at one time is a row of `clips`, and each format it was
    // copied in a row of `clip_contents`: a text can come with its styles, and
    // several files can be copied at once, each an item. The formats of an
    // item are in the order they were read in, not the best first.
    //
    // - copied_at: in milliseconds since 1970
    // - source_app: the bundle identifier of the app it was copied from
    // - text: what the list shows and a search looks in
    // - whole: whether all it was copied in is there, or an app was too slow
    // - digest: the same for what counts as the same (`Digest`)
    // - type: the type of the format, such as public.utf8-plain-text
    //
    // An image is a row of `clip_images`, and in a file of its own (`images.rs`).
    //
    // - type: the type of what is in the file, such as public.png
    // - width, height: in pixels, as it is shown
    // - small_file, small_key: the smaller image, once it is made
    M::up(
        "CREATE TABLE clips (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL CHECK (kind IN ('text', 'image', 'files')),
            copied_at INTEGER NOT NULL,
            source_app TEXT,
            whole INTEGER NOT NULL CHECK (whole IN (0, 1)),
            digest BLOB NOT NULL,
            text TEXT NOT NULL
        ) STRICT;
        CREATE INDEX clips_copied_at ON clips (copied_at);
        CREATE INDEX clips_digest ON clips (digest);
        CREATE TABLE clip_contents (
            id INTEGER PRIMARY KEY,
            clip INTEGER NOT NULL REFERENCES clips (id) ON DELETE CASCADE,
            item INTEGER NOT NULL,
            type TEXT NOT NULL,
            data BLOB NOT NULL
        ) STRICT;
        CREATE INDEX clip_contents_clip ON clip_contents (clip);
        CREATE TABLE clip_images (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            clip INTEGER NOT NULL REFERENCES clips (id) ON DELETE CASCADE,
            type TEXT NOT NULL,
            width INTEGER NOT NULL,
            height INTEGER NOT NULL,
            file TEXT NOT NULL,
            key BLOB NOT NULL,
            small_file TEXT,
            small_key BLOB
        ) STRICT;
        CREATE INDEX clip_images_clip ON clip_images (clip);",
    ),
];

/// What was copied, by what the list shows it as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    Image,
    Files,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Image => "image",
            Kind::Files => "files",
        }
    }
}

impl rusqlite::types::FromSql for Kind {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Kind> {
        match value.as_str()? {
            "text" => Ok(Kind::Text),
            "image" => Ok(Kind::Image),
            "files" => Ok(Kind::Files),
            _ => Err(rusqlite::types::FromSqlError::InvalidType),
        }
    }
}

/// What was copied at one time.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub kind: Kind,
    /// In milliseconds since 1970.
    pub copied_at: i64,
    /// The bundle identifier of the app it was copied from.
    pub source_app: Option<String>,
    /// What the list shows and a search looks in.
    pub text: String,
}

/// The open history.
pub struct History {
    store: Store,
    /// Those of the images.
    files: Files,
    /// Whether something was deleted or replaced that may still be in the file.
    left_over: AtomicBool,
}

impl History {
    /// Opens the history in `folder` with the key in `keychain`, making what
    /// is not there. What was copied before `since`, and what was deleted before,
    /// is no longer in the file then.
    ///
    /// A file that is damaged, or that the key does not open, is deleted with
    /// all that is in the folder, and a new one is made: nobody can read it,
    /// and what was copied is not to be left lying about. A file made by a
    /// newer Hako is left as it is, and so is one that cannot be opened for
    /// any other reason, such as a keychain that refuses to give the key.
    pub fn open(folder: &Path, keychain: &impl Keychain, since: i64) -> Result<History, String> {
        let key = key::read_or_make(keychain)?;
        let path = folder.join(FILE_NAME);
        open_or_start_again(
            &path,
            || {
                make_folder(folder).map_err(Failure::Other)?;
                History::try_open(&path, Some(&key), since)
            },
            || {
                std::fs::remove_dir_all(folder)
                    .map_err(|error| format!("could not delete {}: {error}", folder.display()))
            },
        )
    }

    /// Without a key the file is not encrypted, which only the tests that look
    /// for what is left in it want.
    fn try_open(path: &Path, key: Option<&Key>, since: i64) -> Result<History, Failure> {
        let store = Store::try_open(path, &Migrations::from_slice(MIGRATIONS), |connection| {
            configure(connection, key)
        })?;
        let history = History {
            store,
            files: Files::new(path.with_file_name(IMAGES)),
            left_over: AtomicBool::new(false),
        };
        // First, as it reads the whole file, and says when a part is damaged.
        // Deleting what is in such a part fails as if memory had run out.
        history.make_file_again()?;
        history.tidy(since)?;
        // Hako may have stopped before it did.
        history.clean();
        Ok(history)
    }

    /// What was copied `since` then, with its number, the latest first.
    pub fn list(&self, since: i64) -> Result<Vec<(i64, Clip)>, Failure> {
        Ok(self
            .store
            .connection()
            .prepare(
                "SELECT id, kind, copied_at, source_app, text FROM clips
                WHERE copied_at >= ?1 ORDER BY copied_at DESC, id DESC",
            )?
            .query_map([since], |row| {
                Ok((
                    row.get(0)?,
                    Clip {
                        kind: row.get(1)?,
                        copied_at: row.get(2)?,
                        source_app: row.get(3)?,
                        text: row.get(4)?,
                    },
                ))
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Where the files were when they were copied, of all that
    /// [`list`](History::list) gives, by the number of the clip.
    pub fn list_places(&self, since: i64) -> Result<HashMap<i64, Vec<String>>, Failure> {
        let mut places: HashMap<i64, Vec<String>> = HashMap::new();
        for place in self
            .store
            .connection()
            .prepare(
                // The clips first, which CROSS JOIN is for: SQLite would read every
                // format of every clip.
                "SELECT clip, data
                FROM clips CROSS JOIN clip_contents ON clip = clips.id
                WHERE kind = 'files' AND copied_at >= ?1 AND type = ?2 ORDER BY item",
            )?
            .query_map(params![since, read::FILE], |row| {
                Ok((row.get(0)?, row.get::<_, Vec<u8>>(1)?))
            })?
        {
            let (clip, place) = place?;
            let place = String::from_utf8_lossy(&place).into_owned();
            places.entry(clip).or_default().push(place);
        }
        Ok(places)
    }

    /// Whether a text has styles, or anything else that is no text.
    pub fn has_styles(&self, id: i64) -> Result<bool, Failure> {
        Ok(self.store.connection().query_row(
            "SELECT EXISTS (
                SELECT 1 FROM clip_contents JOIN clips ON clips.id = clip
                WHERE clip = ?1 AND kind = 'text' AND type <> ?2
            )",
            params![id, read::TEXT],
            |row| row.get(0),
        )?)
    }

    /// Every format of what was copied, in the order they were read in.
    pub fn contents(&self, id: i64) -> Result<Vec<Content>, Failure> {
        Ok(contents_of(&self.store.connection(), id)?)
    }

    /// Deletes what was copied. It is out of the file after the next
    /// [`tidy`](History::tidy), or when Hako starts again.
    pub fn delete(&self, id: i64) -> Result<(), Failure> {
        self.delete_where("id = ?1", [id])
    }

    /// Deletes everything that was copied, as [`delete`](History::delete) does.
    pub fn delete_all(&self) -> Result<(), Failure> {
        self.delete_where("TRUE", [])
    }

    /// Whether something was deleted that may still be in the file.
    fn has_left_over(&self) -> bool {
        self.left_over.load(Ordering::Relaxed)
    }

    /// How many clips were copied from `since` on, but before `until`.
    pub fn count(&self, since: i64, until: i64) -> Result<usize, Failure> {
        Ok(self.store.connection().query_row(
            "SELECT count(*) FROM clips WHERE copied_at >= ?1 AND copied_at < ?2",
            [since, until],
            |row| row.get(0),
        )?)
    }

    /// Deletes what was copied before `since`, as [`delete`](History::delete) does.
    pub fn delete_before(&self, since: i64) -> Result<(), Failure> {
        self.delete_where("copied_at < ?1", [since])
    }

    /// Deletes what was copied before `since`, and makes the file again when
    /// something was deleted since the last time.
    pub fn tidy(&self, since: i64) -> Result<(), Failure> {
        self.delete_before(since)?;
        if self.has_left_over() {
            self.make_file_again()?;
        }
        Ok(())
    }

    /// For the tests that have writing fail.
    #[cfg(test)]
    pub fn connection(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.store.connection()
    }

    fn delete_where(&self, condition: &str, values: impl Params) -> Result<(), Failure> {
        let deleted = self
            .store
            .connection()
            .execute(&format!("DELETE FROM clips WHERE {condition}"), values)?;
        if deleted > 0 {
            self.mark_left_over();
            self.clean();
        }
        Ok(())
    }

    /// Something was deleted or replaced that is still in the file.
    fn mark_left_over(&self) {
        self.left_over.store(true, Ordering::Relaxed);
    }

    fn make_file_again(&self) -> Result<(), Failure> {
        let connection = self.store.connection();
        connection.execute_batch("VACUUM")?;
        self.left_over.store(false, Ordering::Relaxed);
        Ok(())
    }
}

/// Begins a change that no other Hako can write during. One that begins with
/// reading is refused at once while another writes, and this one waits.
fn begin(connection: &mut Connection) -> Result<Transaction<'_>, Failure> {
    Ok(connection.transaction_with_behavior(TransactionBehavior::Immediate)?)
}

fn contents_of(connection: &Connection, id: i64) -> rusqlite::Result<Vec<Content>> {
    connection
        .prepare("SELECT item, type, data FROM clip_contents WHERE clip = ?1 ORDER BY id")?
        .query_map([id], |row| {
            Ok(Content {
                item: row.get(0)?,
                form: row.get(1)?,
                data: row.get(2)?,
            })
        })?
        .collect()
}

/// Makes `folder` when it is not there, out of the backups of Time Machine:
/// what was deleted would stay in those for months.
fn make_folder(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("could not make {}: {error}", folder.display()))?;
    platform::exclude_from_backup(folder)
}

/// SQLite writes a change to a file beside the database first (a rollback
/// journal), which is gone once the change is made. The one `hako.db` has
/// (WAL) stays, with what was deleted in it. It also waits until the disk has
/// written the change, as a file that a power cut damages is a history lost.
fn configure(connection: &Connection, key: Option<&Key>) -> rusqlite::Result<()> {
    if let Some(key) = key {
        // Before anything else, or SQLite takes the file for one that is not a
        // database.
        connection.pragma_update(None, "key", key.for_sqlcipher())?;
    }
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "fullfsync", true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::path::PathBuf;
    use std::process::{Command, ExitStatus};
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use super::key::testing::Memory;
    use super::testing::{NOW, SINCE, add, holds, html, keep, names_in, plain, text, texts};
    use super::*;
    use crate::clipboard::convert::Converted;
    use crate::clipboard::image::testing::image;
    use crate::clipboard::image::{Image, TIFF};
    use crate::clipboard::message::testing::content;
    use crate::clipboard::period::Period;
    use crate::store;
    use crate::testing::{Folder, initialize_sqlite_slowly};

    fn key(byte: u8) -> Key {
        Key::from_bytes(&[byte; 32]).ok().unwrap()
    }

    fn keychain_with(byte: u8) -> Memory {
        let keychain = Memory::default();
        keychain.key.replace(Some(key(byte)));
        keychain
    }

    #[test]
    fn the_migrations_are_valid() {
        Migrations::from_slice(MIGRATIONS)
            .to_latest(&mut store::connect(store::IN_MEMORY).unwrap())
            .unwrap();
    }

    #[test]
    fn keeps_what_was_copied_for_the_next_run_the_latest_first() {
        let folder = Folder::new();
        let path = folder.join("clipboard");
        let keychain = Memory::default();
        let open = || History::open(&path, &keychain, SINCE).unwrap();
        assert!(open().list(SINCE).unwrap().is_empty());
        let history = open();
        add(&history, NOW - 1, "second");
        add(&history, NOW - 2, "first");
        add(&history, NOW, "third");
        let last = add(&history, NOW, "at the same time");
        drop(history);

        let history = open();

        assert_eq!(
            texts(&history, SINCE),
            ["at the same time", "third", "second", "first"]
        );
        let (clip, contents) = text(NOW, "at the same time");
        assert_eq!(history.list(SINCE).unwrap()[0], (last, clip));
        assert_eq!(history.contents(last).unwrap(), contents);
    }

    #[test]
    fn tells_a_text_with_styles_from_one_without() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let clip = text(NOW, "Hako").0;
        let alone = keep(&history, &clip, &[plain()]);
        let styled = keep(&history, &clip, &[plain(), html("<b>Hako</b>")]);
        let files = Clip {
            kind: Kind::Files,
            ..clip
        };
        let files = keep(&history, &files, &[content(0, read::FILE, b"file:///a")]);

        assert!(history.has_styles(styled).unwrap());
        for id in [alone, files, styled + files] {
            assert!(!history.has_styles(id).unwrap());
        }
    }

    #[test]
    fn lists_where_the_files_of_each_clip_were() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let copy = |copied_at, places: &[&str]| {
            let of_each = |(item, place): (usize, &&str)| {
                [
                    content(item, read::FILE, place.as_bytes()),
                    content(item, "me.koki.hako.bookmark", b"where it is"),
                ]
            };
            let contents: Vec<_> = places.iter().enumerate().flat_map(of_each).collect();
            let clip = Clip {
                kind: Kind::Files,
                ..text(copied_at, "names").0
            };
            keep(&history, &clip, &contents)
        };
        let two = copy(NOW, &["file:///a/b.txt", "file:///a/c/"]);
        let old = copy(SINCE - 1, &["file:///old"]);
        // The place of a file that came with a text is not listed.
        let with_text = keep(
            &history,
            &text(NOW, "Hako").0,
            &[plain(), content(0, read::FILE, b"file:///hako")],
        );

        let places = history.list_places(SINCE).unwrap();

        assert_eq!(places[&two], ["file:///a/b.txt", "file:///a/c/"]);
        assert!(!places.contains_key(&old) && !places.contains_key(&with_text));
    }

    #[test]
    fn the_file_does_not_show_what_was_copied() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        add(&history, NOW, "a password in the clear");
        let path = folder.join(FILE_NAME);

        assert!(!holds(&path, "a password"));
        assert!(!holds(&path, "com.apple.TextEdit"));
        // The first bytes of any file of SQLite that is not encrypted.
        assert!(!holds(&path, "SQLite format 3"));
    }

    #[test]
    fn waits_until_the_disk_has_written_a_change() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let connection = history.store.connection();
        let setting = |name: &str| {
            connection
                .pragma_query_value(None, name, |row| row.get::<_, rusqlite::types::Value>(0))
                .unwrap()
        };

        assert_eq!(setting("journal_mode"), "delete".to_owned().into());
        assert_eq!(setting("synchronous"), 2.into());
        assert_eq!(setting("fullfsync"), 1.into());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn is_out_of_the_backups_also_once_it_was_started_again() {
        let folder = Folder::new();
        let path = folder.join("clipboard");
        for keychain in [keychain_with(1), keychain_with(2)] {
            History::open(&path, &keychain, SINCE).unwrap();

            for excluded in [&path, &path.join(FILE_NAME)] {
                let answer = std::process::Command::new("/usr/bin/tmutil")
                    .arg("isexcluded")
                    .arg(excluded)
                    .output()
                    .unwrap();
                let answer = String::from_utf8_lossy(&answer.stdout).into_owned();
                assert!(answer.starts_with("[Excluded]"), "{answer}");
            }
        }
    }

    /// Not from an OpenSSL that the Mac it was built on has.
    #[cfg(target_os = "macos")]
    #[test]
    fn takes_its_ciphers_from_macos() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();

        let provider: String = history
            .store
            .connection()
            .query_row("PRAGMA cipher_provider", [], |row| row.get(0))
            .unwrap();

        assert_eq!(provider, "commoncrypto");
    }

    /// The text of the clip of a number: of different lengths, up to more
    /// than a page of the file.
    fn numbered(number: i64) -> String {
        let length = usize::try_from(number % 7 * 1500).unwrap();
        format!("<{number:05}>{}", "x".repeat(length))
    }

    /// Which of the first 400 numbers are in the file.
    fn numbers_in(path: &Path) -> Vec<i64> {
        let bytes = std::fs::read(path).unwrap();
        let mut numbers: Vec<i64> = bytes
            .windows(7)
            .filter(|found| found[0] == b'<' && found[6] == b'>')
            .filter_map(|found| std::str::from_utf8(&found[1..6]).ok()?.parse().ok())
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        numbers
    }

    /// A history that is not encrypted, as nothing would be found in one that
    /// is, with two of each three clips of 400 deleted.
    fn with_deleted(path: &Path) -> (History, Vec<i64>) {
        let history = History::try_open(path, None, SINCE).unwrap();
        for number in 0..400 {
            add(&history, NOW, &numbered(number));
            if number % 3 != 0 {
                history.delete(number + 1).unwrap();
            }
        }
        (history, (0..400).filter(|number| number % 3 == 0).collect())
    }

    #[test]
    fn leaves_nothing_of_what_was_deleted_in_the_file_once_tidied() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let (history, kept) = with_deleted(&path);
        // Deleting alone leaves some: were it not so, this would show nothing.
        assert!(numbers_in(&path).len() > kept.len());

        history.tidy(SINCE).unwrap();

        assert_eq!(numbers_in(&path), kept);
        assert_eq!(names_in(folder.path()), [FILE_NAME]);
    }

    #[test]
    fn deletes_everything_and_leaves_nothing_of_it_in_the_file_once_tidied() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let (history, _) = with_deleted(&path);

        history.delete_all().unwrap();

        assert!(history.list(SINCE).unwrap().is_empty());
        assert!(history.has_left_over());
        assert!(!numbers_in(&path).is_empty());
        history.tidy(SINCE).unwrap();
        assert!(!history.has_left_over());
        assert!(numbers_in(&path).is_empty());
    }

    #[test]
    fn deletes_what_is_not_there_any_more_without_a_word() {
        let folder = Folder::new();
        let (history, _) = with_deleted(&folder.join(FILE_NAME));
        history.tidy(SINCE).unwrap();

        history.delete(i64::MAX).unwrap();

        assert!(!history.has_left_over());
    }

    #[test]
    fn leaves_nothing_of_what_was_deleted_in_the_file_when_hako_starts_again() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let (history, kept) = with_deleted(&path);
        drop(history);

        let history = History::try_open(&path, None, SINCE).unwrap();

        assert_eq!(numbers_in(&path), kept);
        assert_eq!(history.list(SINCE).unwrap().len(), kept.len());
    }

    #[test]
    fn deletes_what_was_copied_before_then_with_its_contents() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let history = History::try_open(&path, None, SINCE).unwrap();
        add(&history, SINCE - 1, "too old");
        add(&history, SINCE, "just in time");

        // Not in the list, even before it is deleted.
        assert_eq!(texts(&history, SINCE), ["just in time"]);
        assert!(holds(&path, "too old"));

        history.tidy(SINCE).unwrap();

        assert!(!holds(&path, "too old"));
        assert!(holds(&path, "just in time"));
        drop(history);
        let history = History::try_open(&path, None, SINCE + 1).unwrap();
        assert!(texts(&history, SINCE + 1).is_empty());
        assert!(!holds(&path, "just in time"));
    }

    #[test]
    fn what_is_too_old_goes_by_the_period_it_is_opened_with() {
        let periods = [
            Period::ThreeMonths,
            Period::Month,
            Period::Week,
            Period::Day,
        ];
        let folder = Folder::new();
        let keychain = Memory::default();
        let history = History::open(folder.path(), &keychain, 0).unwrap();
        for period in periods {
            add(&history, period.since(NOW), &format!("{period:?}"));
            add(
                &history,
                period.since(NOW) - 1,
                &format!("too old for a {period:?}"),
            );
        }
        drop(history);

        for (nth, period) in periods.into_iter().enumerate() {
            let since = period.since(NOW);
            drop(History::open(folder.path(), &keychain, since).unwrap());

            let history = History::open(folder.path(), &keychain, 0).unwrap();
            let kept = texts(&history, 0);
            assert_eq!(kept.last(), Some(&format!("{period:?}")));
            assert_eq!(kept.len(), 2 * (periods.len() - nth) - 1);
        }
    }

    #[test]
    fn counts_the_clips_from_one_time_until_before_another() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), 0).unwrap();
        for (nth, copied_at) in [SINCE - 1, SINCE, NOW - 1, NOW].into_iter().enumerate() {
            add(&history, copied_at, &nth.to_string());
        }

        assert_eq!(history.count(SINCE, NOW).unwrap(), 2);
        assert_eq!(history.count(NOW, SINCE).unwrap(), 0);
    }

    /// The pages of a file with 200 clips in it, half of them too old at
    /// `NOW + 1`, and the folder it is in.
    fn encrypted(folder: &Folder) -> (PathBuf, Vec<u8>) {
        let history = History::open(folder.path(), &keychain_with(1), SINCE).unwrap();
        for number in 0..200 {
            let copied_at = if number % 2 == 0 { NOW } else { SINCE };
            add(&history, copied_at, &numbered(number));
        }
        drop(history);
        let path = folder.join(FILE_NAME);
        let bytes = std::fs::read(&path).unwrap();
        (path, bytes)
    }

    /// Checks that Hako starts a new history, and leaves nothing of the old.
    fn starts_again(folder: &Folder, keychain: &Memory) {
        std::fs::create_dir_all(folder.join(IMAGES)).unwrap();
        std::fs::write(folder.join(IMAGES).join("old"), b"old").unwrap();

        let history = History::open(folder.path(), keychain, SINCE + 1).unwrap();

        assert!(history.list(SINCE).unwrap().is_empty());
        assert_eq!(names_in(folder.path()), [FILE_NAME]);
        add(&history, NOW, "new");
        drop(history);
        let history = History::open(folder.path(), keychain, SINCE + 1).unwrap();
        assert_eq!(texts(&history, SINCE), ["new"]);
    }

    #[test]
    fn starts_again_when_there_is_no_key_or_another() {
        for keychain in [Memory::default(), keychain_with(2)] {
            let folder = Folder::new();
            encrypted(&folder);

            starts_again(&folder, &keychain);
        }
    }

    const PAGE: usize = 4096;

    #[test]
    fn starts_again_when_any_page_is_damaged() {
        let folder = Folder::new();
        let (path, bytes) = encrypted(&folder);
        // One in seven, for the time it takes, and the first and the last. The
        // file is made of them all, those of the clips too old among them.
        let pages = bytes.len() / PAGE;
        for page in (0..pages).step_by(7).chain([pages - 1]) {
            let mut damaged = bytes.clone();
            damaged[page * PAGE + 100] ^= 1;
            std::fs::write(&path, damaged).unwrap();

            let history = History::open(folder.path(), &keychain_with(1), SINCE + 1).unwrap();

            assert!(history.list(SINCE).unwrap().is_empty(), "page {page}");
        }
        starts_again(&folder, &keychain_with(2));
    }

    #[test]
    fn starts_again_when_the_file_is_cut_short() {
        for cut in [PAGE * 20, PAGE * 20 + 77] {
            let folder = Folder::new();
            let (path, bytes) = encrypted(&folder);
            std::fs::write(&path, &bytes[..cut]).unwrap();

            starts_again(&folder, &keychain_with(1));
        }
    }

    /// Opens a history that is to be left as it is, and gives the reason.
    fn refuses(folder: &Folder, keychain: &Memory) -> String {
        let before = std::fs::read(folder.join(FILE_NAME)).unwrap();

        let error = History::open(folder.path(), keychain, SINCE)
            .err()
            .expect("it is not opened");

        assert!(std::fs::read(folder.join(FILE_NAME)).unwrap() == before);
        assert!(!error.contains(&"01".repeat(32)), "{error}");
        error
    }

    #[test]
    fn leaves_the_file_as_it_is_when_the_keychain_refuses() {
        let folder = Folder::new();
        encrypted(&folder);

        let error = refuses(
            &folder,
            &Memory {
                refuses_to_read: true,
                ..Memory::default()
            },
        );
        assert_eq!(error, "refused to read");
        let error = refuses(
            &folder,
            &Memory {
                refuses_to_add: true,
                ..Memory::default()
            },
        );
        assert_eq!(error, "refused to add");
    }

    #[test]
    fn leaves_a_file_made_by_a_newer_hako_as_it_is() {
        let folder = Folder::new();
        encrypted(&folder);
        connect(&folder)
            .pragma_update(None, "user_version", 99)
            .unwrap();

        let error = refuses(&folder, &keychain_with(1));

        assert!(error.contains("newer Hako"), "{error}");
    }

    #[test]
    fn leaves_a_file_another_hako_is_writing_as_it_is() {
        let folder = Folder::new();
        encrypted(&folder);
        let other = connect(&folder);
        other.execute_batch("BEGIN IMMEDIATE").unwrap();

        let error = refuses(&folder, &keychain_with(1));

        assert!(error.contains("locked"), "{error}");
    }

    /// Another connection to the history of [`encrypted`].
    fn connect(folder: &Folder) -> Connection {
        let connection = store::connect(folder.join(FILE_NAME)).unwrap();
        configure(&connection, Some(&key(1))).unwrap();
        connection
    }

    /// Copies what is in `folder` as it stands, which is what a Hako that is
    /// stopped then leaves.
    fn stopped(folder: &Folder) -> Folder {
        let copy = Folder::new();
        for name in names_in(folder.path()) {
            std::fs::copy(folder.join(&name), copy.join(&name)).unwrap();
        }
        copy
    }

    #[test]
    fn keeps_what_was_there_when_hako_stops_while_writing() {
        let folder = Folder::new();
        encrypted(&folder);
        let connection = connect(&folder);
        // Few enough that SQLite writes to the file before the end.
        connection.pragma_update(None, "cache_size", 5).unwrap();
        for change in [
            "INSERT INTO clips (kind, copied_at, whole, digest, text)
            VALUES ('text', 1797000000000, 1, x'00', 'half');
            UPDATE clips SET text = 'changed' || text;",
            "DELETE FROM clips;",
        ] {
            connection
                .execute_batch(&format!("BEGIN; {change}"))
                .unwrap();
            let copy = stopped(&folder);
            connection.execute_batch("ROLLBACK").unwrap();
            assert_eq!(names_in(copy.path()).len(), 2, "there is a journal");

            let history = History::open(copy.path(), &keychain_with(1), SINCE).unwrap();

            let expected: Vec<String> = (0..200)
                .rev()
                .filter(|number| number % 2 == 0)
                .chain((0..200).rev().filter(|number| number % 2 == 1))
                .map(numbered)
                .collect();
            assert!(texts(&history, SINCE) == expected);
        }
    }

    /// A history made by the SQLCipher of a Hako before this one, 4.20.0: one
    /// that a later one cannot read would be deleted.
    const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/history");

    /// Copies the files of the history in one folder to another.
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to.join(IMAGES)).unwrap();
        std::fs::copy(from.join(FILE_NAME), to.join(FILE_NAME)).unwrap();
        for name in names_in(&from.join(IMAGES)) {
            let name = Path::new(IMAGES).join(name);
            std::fs::copy(from.join(&name), to.join(&name)).unwrap();
        }
    }

    fn picture(copied_at: i64) -> (Clip, Image) {
        let clip = Clip {
            kind: Kind::Image,
            text: String::new(),
            ..text(copied_at, "").0
        };
        (clip, image(TIFF, 300, 200, "from before"))
    }

    #[test]
    fn reads_the_history_of_a_hako_before_this_one() {
        let folder = Folder::new();
        copy(FIXTURE.as_ref(), folder.path());

        let history = History::open(folder.path(), &keychain_with(1), SINCE).unwrap();

        let (clip, contents) = text(NOW, "from before");
        let list = history.list(SINCE).unwrap();
        let (pictured, tiff) = picture(NOW - 1);
        assert_eq!(list, [(1, clip), (2, pictured)]);
        assert_eq!(history.contents(1).unwrap(), contents);
        let id = history.images(2).unwrap()[0].id;
        assert_eq!(history.image(id).unwrap(), Some(tiff));
        assert_eq!(history.small_image(id).unwrap().unwrap(), b"small");
    }

    /// Makes the file again, after a change to the tables made before anything
    /// keeps a history: `cargo test make_the_fixture -- --ignored`.
    #[test]
    #[ignore = "writes fixtures/history"]
    fn make_the_fixture() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &keychain_with(1), SINCE).unwrap();
        add(&history, NOW, "from before");
        let (clip, tiff) = picture(NOW - 1);
        let clip = history.keep_images(&clip, vec![tiff]).unwrap();
        let converted = Converted {
            small: b"small".to_vec(),
            png: None,
        };
        let id = history.images(clip).unwrap()[0].id;
        history.converted(id, converted).unwrap();
        drop(history);
        let _ = std::fs::remove_dir_all(FIXTURE);
        copy(folder.path(), FIXTURE.as_ref());
    }

    /// Has [`plays_a_hako_that_quits_while_it_keeps`] do so, in this folder.
    const QUITS_IN: &str = "HAKO_TEST_QUITS_IN";

    /// How many clips that Hako has kept before it quits, and goes on keeping.
    const KEPT_FIRST: usize = 5;

    /// What it ends with, which the tests do not end with on their own.
    const QUIT: i32 = 42;

    /// Set to have another process end it, as Homebrew does with one that hangs.
    const TERMINATED: &str = "HAKO_TEST_TERMINATED";

    /// Not a test: the tests below start this one again as another process.
    #[test]
    fn plays_a_hako_that_quits_while_it_keeps() {
        let Some(folder) = std::env::var_os(QUITS_IN) else {
            return;
        };
        let path = PathBuf::from(folder).join(FILE_NAME);
        let history = History::try_open(&path, Some(&key(1)), SINCE).unwrap();
        let (sender, kept) = channel();
        thread::spawn(move || {
            for number in 0..u32::MAX {
                add(&history, NOW, &number.to_string());
                let _ = sender.send(());
            }
        });
        assert_eq!(kept.iter().take(KEPT_FIRST).count(), KEPT_FIRST);
        if std::env::var_os(TERMINATED).is_some() {
            // It goes on keeping for as long as `kill` takes to start.
            let _ = Command::new("kill")
                .arg(std::process::id().to_string())
                .status();
            // The signal may take a moment to end it.
            thread::sleep(Duration::from_secs(10));
        }
        crate::quit::end_at_once(QUIT);
    }

    /// Has a Hako end while it keeps clips, and checks how it ended and the history
    /// it leaves.
    fn end_while_it_keeps(terminated: bool, as_expected: impl Fn(ExitStatus) -> bool) {
        let folder = Folder::new();
        let mut hako = Command::new(std::env::current_exe().unwrap());
        hako.args([
            "--exact",
            "clipboard::history::tests::plays_a_hako_that_quits_while_it_keeps",
        ])
        .env(QUITS_IN, folder.path());
        if terminated {
            hako.env(TERMINATED, "1");
        }
        let ended = hako.output().unwrap();

        assert!(as_expected(ended.status), "{ended:?}");
        // Unlike `open`, this does not start a broken one again.
        let history = History::try_open(&folder.join(FILE_NAME), Some(&key(1)), SINCE).unwrap();
        let texts = texts(&history, SINCE);
        let kept = texts.len();
        assert!(kept >= KEPT_FIRST);
        assert!(
            texts
                .into_iter()
                .eq((0..kept).rev().map(|number| number.to_string()))
        );
    }

    #[test]
    fn quitting_while_a_clip_is_kept_neither_crashes_nor_breaks_the_history() {
        // On a Mac, an exit that runs the handlers crashes only some of the times.
        for _ in 0..80 {
            end_while_it_keeps(false, |status| status.code() == Some(QUIT));
        }
    }

    #[test]
    fn being_terminated_while_a_clip_is_kept_does_not_break_the_history() {
        for _ in 0..80 {
            end_while_it_keeps(true, |status| status.signal() == Some(libc::SIGTERM));
        }
    }

    /// Has [`plays_a_hako_that_opens_its_databases_at_once`] do so, in this folder.
    const OPENS_IN: &str = "HAKO_TEST_OPENS_IN";

    /// Not a test: the test below starts this one again as another process.
    #[test]
    fn plays_a_hako_that_opens_its_databases_at_once() {
        let Some(folder) = std::env::var_os(OPENS_IN).map(PathBuf::from) else {
            return;
        };
        let (sender, begun) = channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                initialize_sqlite_slowly(sender);
                Store::open(&folder.join(store::FILE_NAME), Ok).unwrap();
            });
            begun.recv().unwrap();
            let history =
                History::open(&folder.join("clipboard"), &keychain_with(1), SINCE).unwrap();
            add(&history, NOW, "a cat");
            assert_eq!(texts(&history, SINCE), ["a cat"]);
        });
    }

    /// SQLCipher refuses the key while another thread opens the first database of
    /// the process.
    #[test]
    fn keeps_what_was_copied_while_another_database_is_opened() {
        let folder = Folder::new();
        let ended = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "clipboard::history::tests::plays_a_hako_that_opens_its_databases_at_once",
            ])
            .env(OPENS_IN, folder.path())
            .output()
            .unwrap();

        assert!(ended.status.success(), "{ended:?}");
        assert!(folder.join("clipboard").join(FILE_NAME).exists());
    }
}
