//! What was copied, kept for 30 days in a file of its own: `history.db`, in
//! the folder `clipboard` of Hako's data folder. Passwords are copied too, so
//! the file is encrypted (`key.rs`), and what was deleted is not left in it.
//! No Tauri types.
//!
//! SQLite leaves what it deletes in the file, even where it writes zeros over
//! it (`secure_delete`), so the file is made again without it: `VACUUM`. That
//! takes about a second for 50 MB, in which nothing else can use the history,
//! so it is not done at each deletion but when Hako starts and in [`tidy`].
//!
//! [`tidy`]: History::tidy

mod key;
mod platform;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::{Connection, Params, params};
use rusqlite_migration::{M, Migrations};

use key::{Key, Keychain};
pub use platform::TeamKeychain;

use crate::store::{Failure, Store, open_or_start_again};

const FILE_NAME: &str = "history.db";

/// How long what was copied is kept, in milliseconds: 30 days.
const KEPT: i64 = 30 * 24 * 60 * 60 * 1000;

/// Every change to the tables, oldest first, as in `store.rs`. Nothing keeps a
/// history yet, so until something does (DEV-420), a change to the tables is
/// made in the one that makes them, and `fixtures/history.db` is made again.
const MIGRATIONS: &[M<'static>] = &[
    // What was copied at one time is a row of `clips`, and each format it was
    // copied in a row of `clip_contents`: a text can come with its styles, and
    // several files can be copied at once, each an item. The formats of an
    // item are in the order they were given in, the best first.
    //
    // - copied_at: in milliseconds since 1970
    // - source_app: the bundle identifier of the app it was copied from
    // - text: what the list shows and a search looks in
    // - type: the type of the format, such as public.utf8-plain-text
    M::up(
        "CREATE TABLE clips (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL CHECK (kind IN ('text', 'image', 'files')),
            copied_at INTEGER NOT NULL,
            source_app TEXT,
            text TEXT NOT NULL
        ) STRICT;
        CREATE INDEX clips_copied_at ON clips (copied_at);
        CREATE TABLE clip_contents (
            id INTEGER PRIMARY KEY,
            clip INTEGER NOT NULL REFERENCES clips (id) ON DELETE CASCADE,
            item INTEGER NOT NULL,
            type TEXT NOT NULL,
            data BLOB NOT NULL
        ) STRICT;
        CREATE INDEX clip_contents_clip ON clip_contents (clip);",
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

/// One format of what was copied.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    /// Which of the things copied at once it is a format of, from 0.
    pub item: i64,
    /// The type of the format, such as `public.utf8-plain-text`.
    pub format: String,
    pub data: Vec<u8>,
}

/// The open history.
pub struct History {
    store: Store,
    /// Whether something was deleted that may still be in the file.
    left_over: AtomicBool,
}

impl History {
    /// Opens the history in `folder` with the key in `keychain`, making what
    /// is not there. What is older than 30 days at `now`, and what was deleted
    /// before, is no longer in the file then.
    ///
    /// A file that is damaged, or that the key does not open, is deleted with
    /// all that is in the folder, and a new one is made: nobody can read it,
    /// and what was copied is not to be left lying about. A file made by a
    /// newer Hako is left as it is, and so is one that cannot be opened for
    /// any other reason, such as a keychain that refuses to give the key.
    pub fn open(folder: &Path, keychain: &impl Keychain, now: i64) -> Result<History, String> {
        let key = key::read_or_make(keychain)?;
        let path = folder.join(FILE_NAME);
        open_or_start_again(
            &path,
            || {
                make_folder(folder).map_err(Failure::Other)?;
                History::try_open(&path, Some(&key), now)
            },
            || {
                std::fs::remove_dir_all(folder)
                    .map_err(|error| format!("could not delete {}: {error}", folder.display()))
            },
        )
    }

    pub fn trial(path: &Path, now: i64) -> History {
        let key = Key::from_bytes(&[7; 32]).unwrap_or_else(|_| unreachable!());
        History::try_open(path, Some(&key), now).unwrap_or_else(|_| unreachable!())
    }

    pub fn trial_add(&self, clips: &[Clip]) {
        let mut connection = self.store.connection();
        let transaction = connection.transaction().expect("trial");
        for clip in clips {
            transaction
                .execute(
                    "INSERT INTO clips (kind, copied_at, source_app, text) VALUES (?1, ?2, ?3, ?4)",
                    params![clip.kind.name(), clip.copied_at, clip.source_app, clip.text],
                )
                .expect("trial");
        }
        transaction.commit().expect("trial");
    }

    /// Without a key the file is not encrypted, which only the tests that look
    /// for what is left in it want.
    fn try_open(path: &Path, key: Option<&Key>, now: i64) -> Result<History, Failure> {
        let store = Store::try_open(path, &Migrations::from_slice(MIGRATIONS), |connection| {
            configure(connection, key)
        })?;
        let history = History {
            store,
            left_over: AtomicBool::new(false),
        };
        // First, as it reads the whole file, and says when a part is damaged.
        // Deleting what is in such a part fails as if memory had run out.
        history.make_file_again()?;
        history.tidy(now)?;
        Ok(history)
    }

    /// Keeps what was copied, with every format it was copied in, and gives
    /// its number.
    pub fn add(&self, clip: &Clip, contents: &[Content]) -> Result<i64, Failure> {
        let mut connection = self.store.connection();
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO clips (kind, copied_at, source_app, text) VALUES (?1, ?2, ?3, ?4)",
            params![clip.kind.name(), clip.copied_at, clip.source_app, clip.text],
        )?;
        let id = transaction.last_insert_rowid();
        for content in contents {
            transaction.execute(
                "INSERT INTO clip_contents (clip, item, type, data) VALUES (?1, ?2, ?3, ?4)",
                params![id, content.item, content.format, content.data],
            )?;
        }
        transaction.commit()?;
        Ok(id)
    }

    /// What was copied in the 30 days before `now`, with its number, the
    /// latest first.
    pub fn list(&self, now: i64) -> Result<Vec<(i64, Clip)>, Failure> {
        Ok(self
            .store
            .connection()
            .prepare(
                "SELECT id, kind, copied_at, source_app, text FROM clips
                WHERE copied_at >= ?1 ORDER BY copied_at DESC, id DESC",
            )?
            .query_map([now - KEPT], |row| {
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

    /// Every format of what was copied, in the order they were given in.
    pub fn contents(&self, id: i64) -> Result<Vec<Content>, Failure> {
        Ok(self
            .store
            .connection()
            .prepare("SELECT item, type, data FROM clip_contents WHERE clip = ?1 ORDER BY id")?
            .query_map([id], |row| {
                Ok(Content {
                    item: row.get(0)?,
                    format: row.get(1)?,
                    data: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?)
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
    pub fn has_left_over(&self) -> bool {
        self.left_over.load(Ordering::Relaxed)
    }

    /// Deletes what is older than 30 days at `now`, and makes the file again
    /// when something was deleted since the last time.
    pub fn tidy(&self, now: i64) -> Result<(), Failure> {
        self.delete_where("copied_at < ?1", [now - KEPT])?;
        if self.has_left_over() {
            self.make_file_again()?;
        }
        Ok(())
    }

    fn delete_where(&self, condition: &str, values: impl Params) -> Result<(), Failure> {
        let deleted = self
            .store
            .connection()
            .execute(&format!("DELETE FROM clips WHERE {condition}"), values)?;
        if deleted > 0 {
            self.left_over.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    fn make_file_again(&self) -> Result<(), Failure> {
        let connection = self.store.connection();
        connection.execute_batch("VACUUM")?;
        self.left_over.store(false, Ordering::Relaxed);
        Ok(())
    }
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
    use std::path::PathBuf;

    use super::key::testing::Memory;
    use super::*;
    use crate::testing::Folder;

    /// Some time in December 2026.
    const NOW: i64 = 1_797_000_000_000;

    /// 30 days in milliseconds.
    const MONTH: i64 = 2_592_000_000;

    fn key(byte: u8) -> Key {
        Key::from_bytes(&[byte; 32]).ok().unwrap()
    }

    fn keychain_with(byte: u8) -> Memory {
        let keychain = Memory::default();
        keychain.key.replace(Some(key(byte)));
        keychain
    }

    fn text(copied_at: i64, text: &str) -> (Clip, Vec<Content>) {
        (
            Clip {
                kind: Kind::Text,
                copied_at,
                source_app: Some("com.apple.TextEdit".to_owned()),
                text: text.to_owned(),
            },
            vec![content(0, "public.utf8-plain-text", text.as_bytes())],
        )
    }

    fn content(item: i64, format: &str, data: &[u8]) -> Content {
        Content {
            item,
            format: format.to_owned(),
            data: data.to_vec(),
        }
    }

    fn add(history: &History, copied_at: i64, content: &str) -> i64 {
        let (clip, contents) = text(copied_at, content);
        history.add(&clip, &contents).unwrap()
    }

    fn texts(history: &History, now: i64) -> Vec<String> {
        history
            .list(now)
            .unwrap()
            .into_iter()
            .map(|(_, clip)| clip.text)
            .collect()
    }

    fn holds(path: &Path, text: &str) -> bool {
        std::fs::read(path)
            .unwrap()
            .windows(text.len())
            .any(|bytes| bytes == text.as_bytes())
    }

    /// The names of what is in `folder`.
    fn files(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_migrations_are_valid() {
        Migrations::from_slice(MIGRATIONS).validate().unwrap();
    }

    #[test]
    fn keeps_what_was_copied_for_the_next_run_the_latest_first() {
        let folder = Folder::new();
        let path = folder.join("clipboard");
        let keychain = Memory::default();
        let open = || History::open(&path, &keychain, NOW).unwrap();
        assert!(open().list(NOW).unwrap().is_empty());
        let history = open();
        add(&history, NOW - 1, "second");
        add(&history, NOW - 2, "first");
        add(&history, NOW, "third");
        let last = add(&history, NOW, "at the same time");
        drop(history);

        let history = open();

        assert_eq!(
            texts(&history, NOW),
            ["at the same time", "third", "second", "first"]
        );
        let (clip, contents) = text(NOW, "at the same time");
        assert_eq!(history.list(NOW).unwrap()[0], (last, clip));
        assert_eq!(history.contents(last).unwrap(), contents);
    }

    #[test]
    fn keeps_every_format_of_a_text_and_every_file_copied_at_once() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), NOW).unwrap();
        let styled = vec![
            content(0, "public.rtf", b"{\\rtf1 \\b Hako}"),
            content(0, "public.html", b"<b>Hako</b>"),
            content(0, "public.utf8-plain-text", b"Hako"),
        ];
        let files = vec![
            content(0, "public.file-url", b"file:///a"),
            content(1, "public.file-url", b"file:///b"),
            content(2, "public.file-url", b"file:///c"),
        ];

        let styled_id = history.add(&text(NOW, "Hako").0, &styled).unwrap();
        let files_clip = Clip {
            kind: Kind::Files,
            source_app: None,
            ..text(NOW, "a b c").0
        };
        let files_id = history.add(&files_clip, &files).unwrap();

        assert_eq!(history.contents(styled_id).unwrap(), styled);
        assert_eq!(history.contents(files_id).unwrap(), files);
        assert_eq!(history.list(NOW).unwrap()[0].1, files_clip);
    }

    #[test]
    fn the_file_does_not_show_what_was_copied() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), NOW).unwrap();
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
        let history = History::open(folder.path(), &Memory::default(), NOW).unwrap();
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
            History::open(&path, &keychain, NOW).unwrap();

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
        let history = History::open(folder.path(), &Memory::default(), NOW).unwrap();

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
        let history = History::try_open(path, None, NOW).unwrap();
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

        history.tidy(NOW).unwrap();

        assert_eq!(numbers_in(&path), kept);
        assert_eq!(files(folder.path()), [FILE_NAME]);
    }

    #[test]
    fn deletes_everything_and_leaves_nothing_of_it_in_the_file_once_tidied() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let (history, _) = with_deleted(&path);

        history.delete_all().unwrap();

        assert!(history.list(NOW).unwrap().is_empty());
        assert!(history.has_left_over());
        assert!(!numbers_in(&path).is_empty());
        history.tidy(NOW).unwrap();
        assert!(!history.has_left_over());
        assert!(numbers_in(&path).is_empty());
    }

    #[test]
    fn deletes_what_is_not_there_any_more_without_a_word() {
        let folder = Folder::new();
        let (history, _) = with_deleted(&folder.join(FILE_NAME));
        history.tidy(NOW).unwrap();

        history.delete(i64::MAX).unwrap();

        assert!(!history.has_left_over());
    }

    #[test]
    fn leaves_nothing_of_what_was_deleted_in_the_file_when_hako_starts_again() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let (history, kept) = with_deleted(&path);
        drop(history);

        let history = History::try_open(&path, None, NOW).unwrap();

        assert_eq!(numbers_in(&path), kept);
        assert_eq!(history.list(NOW).unwrap().len(), kept.len());
    }

    #[test]
    fn deletes_what_is_more_than_30_days_old_with_its_contents() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let history = History::try_open(&path, None, NOW).unwrap();
        add(&history, NOW - MONTH - 1, "too old");
        add(&history, NOW - MONTH, "just in time");

        // Not in the list, even before it is deleted.
        assert_eq!(texts(&history, NOW), ["just in time"]);
        assert!(holds(&path, "too old"));

        history.tidy(NOW).unwrap();

        assert!(!holds(&path, "too old"));
        assert!(holds(&path, "just in time"));
        drop(history);
        let history = History::try_open(&path, None, NOW + 1).unwrap();
        assert!(texts(&history, NOW + 1).is_empty());
        assert!(!holds(&path, "just in time"));
    }

    /// The pages of a file with 200 clips in it, half of them too old at
    /// `NOW + 1`, and the folder it is in.
    fn encrypted(folder: &Folder) -> (PathBuf, Vec<u8>) {
        let history = History::open(folder.path(), &keychain_with(1), NOW).unwrap();
        for number in 0..200 {
            let copied_at = if number % 2 == 0 { NOW } else { NOW - MONTH };
            add(&history, copied_at, &numbered(number));
        }
        drop(history);
        let path = folder.join(FILE_NAME);
        let bytes = std::fs::read(&path).unwrap();
        (path, bytes)
    }

    /// Checks that Hako starts a new history, and leaves nothing of the old.
    fn starts_again(folder: &Folder, keychain: &Memory) {
        // A picture of a clip will be in the folder as well (DEV-418).
        std::fs::write(folder.join("picture"), b"old").unwrap();

        let history = History::open(folder.path(), keychain, NOW + 1).unwrap();

        assert!(history.list(NOW).unwrap().is_empty());
        assert_eq!(files(folder.path()), [FILE_NAME]);
        add(&history, NOW, "new");
        drop(history);
        let history = History::open(folder.path(), keychain, NOW + 1).unwrap();
        assert_eq!(texts(&history, NOW), ["new"]);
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

            let history = History::open(folder.path(), &keychain_with(1), NOW + 1).unwrap();

            assert!(history.list(NOW).unwrap().is_empty(), "page {page}");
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

        let error = History::open(folder.path(), keychain, NOW)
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
        let connection = Connection::open(folder.join(FILE_NAME)).unwrap();
        configure(&connection, Some(&key(1))).unwrap();
        connection
    }

    /// Copies what is in `folder` as it stands, which is what a Hako that is
    /// stopped then leaves.
    fn stopped(folder: &Folder) -> Folder {
        let copy = Folder::new();
        for name in files(folder.path()) {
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
            "INSERT INTO clips (kind, copied_at, text) VALUES ('text', 1797000000000, 'half');
            UPDATE clips SET text = 'changed' || text;",
            "DELETE FROM clips;",
        ] {
            connection
                .execute_batch(&format!("BEGIN; {change}"))
                .unwrap();
            let copy = stopped(&folder);
            connection.execute_batch("ROLLBACK").unwrap();
            assert_eq!(files(copy.path()).len(), 2, "there is a journal");

            let history = History::open(copy.path(), &keychain_with(1), NOW).unwrap();

            let expected: Vec<String> = (0..200)
                .rev()
                .filter(|number| number % 2 == 0)
                .chain((0..200).rev().filter(|number| number % 2 == 1))
                .map(numbered)
                .collect();
            assert!(texts(&history, NOW) == expected);
        }
    }

    /// A history made by the SQLCipher of a Hako before this one, 4.20.0: one
    /// that a later one cannot read would be deleted.
    const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/history.db");

    #[test]
    fn reads_the_history_of_a_hako_before_this_one() {
        let folder = Folder::new();
        std::fs::copy(FIXTURE, folder.join(FILE_NAME)).unwrap();

        let history = History::open(folder.path(), &keychain_with(1), NOW).unwrap();

        let (clip, contents) = text(NOW, "from before");
        let list = history.list(NOW).unwrap();
        assert_eq!(list, [(1, clip)]);
        assert_eq!(history.contents(1).unwrap(), contents);
    }

    /// Makes the file again, after a change to the tables made before anything
    /// keeps a history: `cargo test make_the_fixture -- --ignored`.
    #[test]
    #[ignore = "writes fixtures/history.db"]
    fn make_the_fixture() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &keychain_with(1), NOW).unwrap();
        add(&history, NOW, "from before");
        drop(history);
        std::fs::copy(folder.join(FILE_NAME), FIXTURE).unwrap();
    }

    #[test]
    fn keeps_a_clip_with_all_its_contents_or_not_at_all() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), NOW).unwrap();
        history
            .store
            .connection()
            .execute_batch(
                "CREATE TRIGGER fails BEFORE INSERT ON clip_contents WHEN new.item = 1
                BEGIN SELECT RAISE(ABORT, 'stopped'); END",
            )
            .unwrap();
        let (clip, mut contents) = text(NOW, "two");
        contents.push(content(1, "public.utf8-plain-text", b"two"));

        assert!(history.add(&clip, &contents).is_err());

        assert!(history.list(NOW).unwrap().is_empty());
        let left: i64 = history
            .store
            .connection()
            .query_row("SELECT count(*) FROM clip_contents", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }
}
