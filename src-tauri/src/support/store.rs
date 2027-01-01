//! What Hako remembers from one run to the next: one SQLite file, `hako.db`,
//! in Hako's data folder. Each part of Hako that remembers something keeps its
//! own tables there, and the migrations that make and change them are listed
//! here, in order, one list for the whole of the file. No Tauri types.
//!
//! The file holds what Hako learns on this Mac, such as which items were
//! opened. Settings are kept apart from it, and so is the clipboard history,
//! which has an encrypted file of its own (`clipboard/history.rs`). Both files
//! are opened, and started again when they are broken, by what is here.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode};
use rusqlite_migration::{M, MigrationDefinitionError, Migrations};

/// The name of the file in Hako's data folder.
pub const FILE_NAME: &str = "hako.db";

/// Every change to the tables, oldest first. A migration that has shipped is
/// never edited: a change is a new one at the end. Which of them a file has
/// had is kept in SQLite's `user_version`, which nothing else may touch.
const MIGRATIONS: &[M<'static>] = &[
    // The items opened from the launcher: the id of the item and when it was
    // opened, in milliseconds since 1970. See usage.rs.
    M::up(
        "CREATE TABLE item_uses (
            item TEXT NOT NULL,
            used_at INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX item_uses_used_at ON item_uses (used_at);",
    ),
    // The emoji and symbols that were taken: how much each counted when it last was, in
    // milliseconds since 1970. See features/emoji/uses.rs.
    M::up(
        "CREATE TABLE emoji_uses (
            emoji TEXT PRIMARY KEY,
            weight REAL NOT NULL,
            used_at INTEGER NOT NULL
        ) STRICT;",
    ),
];

/// What SQLite takes for a database in memory instead of a file.
#[cfg(test)]
pub const IN_MEMORY: &str = ":memory:";

/// How long a write waits for another connection to the file to finish, as
/// when Hako is started twice.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// The open database. One connection, which every clone of it shares.
#[derive(Clone)]
pub struct Store {
    connection: Arc<Mutex<Connection>>,
}

impl Store {
    /// Opens the database at `path`, making it and its folder if they are not
    /// there, brings its tables up to date, and hands it to `start`, which
    /// reads what Hako remembers from it.
    ///
    /// A file that is not a database, or is damaged, is set aside next to it
    /// and a new one is made: what it held is lost, which is better than
    /// remembering nothing from then on. SQLite opens a file without reading
    /// all of it, so the damage may show only when `start` reads: it is handed
    /// the new one then. A file made by a newer Hako is left as it is, and so
    /// is one that cannot be opened or read for any other reason.
    pub fn open<T>(path: &Path, start: impl Fn(Store) -> Result<T, Failure>) -> Result<T, String> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|error| format!("could not make {}: {error}", folder.display()))?;
        }
        open_or_start_again(
            path,
            || Store::try_open(path, &migrations(), configure).and_then(&start),
            || set_aside(path),
        )
    }

    /// A database in memory, gone when it is dropped.
    #[cfg(test)]
    pub fn in_memory() -> Store {
        let mut connection = connect(IN_MEMORY).expect("an in-memory database opens");
        migrations()
            .to_latest(&mut connection)
            .expect("the migrations apply to an empty database");
        Store {
            connection: Arc::new(Mutex::new(connection)),
        }
    }

    /// Opens the file at `path`, sets the connection up with `configure`, and
    /// brings its tables up to date with `migrations`.
    pub fn try_open(
        path: &Path,
        migrations: &Migrations<'static>,
        configure: impl FnOnce(&Connection) -> rusqlite::Result<()>,
    ) -> Result<Store, Failure> {
        let mut connection = connect(path)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        configure(&connection)?;
        migrations.to_latest(&mut connection)?;
        Ok(Store {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// The connection, for one piece of work. Hold it no longer than that:
    /// every other user of the database waits for it.
    pub fn connection(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding it leaves nothing half done: SQLite rolls back
        // a transaction that was not committed.
        self.connection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Opens the file at `path`, one at a time. Every database of Hako is opened
/// here: SQLite counts as ready before SQLCipher is, and SQLCipher refuses the key
/// where another thread is still opening the first database of the process.
///
/// The lock can go once SQLCipher is 4.21.0 or later, which rusqlite has from
/// 0.44, and is built with `SQLITE_EXTRA_INIT_MUTEXED`, with which 4.20.0 hangs.
#[expect(clippy::disallowed_methods, reason = "the others go through this")]
pub fn connect(path: impl AsRef<Path>) -> rusqlite::Result<Connection> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    let _alone = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Connection::open(path)
}

/// Does `open`, which opens the database at `path`. When that is broken,
/// `clear` takes it out of the way, and `open` is done once more.
pub fn open_or_start_again<T>(
    path: &Path,
    open: impl Fn() -> Result<T, Failure>,
    clear: impl FnOnce() -> Result<(), String>,
) -> Result<T, String> {
    match open() {
        Err(Failure::Broken(error)) => {
            log::error!(
                "{} is not a database Hako can read ({error}); starting a new one",
                path.display()
            );
            clear()?;
            open().map_err(Failure::into_message)
        }
        opened => opened.map_err(Failure::into_message),
    }
}

/// The migrations, as rusqlite_migration runs them.
fn migrations() -> Migrations<'static> {
    Migrations::from_slice(MIGRATIONS)
}

/// WAL lets a write go on while another connection reads, and NORMAL is the
/// level of syncing SQLite recommends with it: a crash loses no data, a power
/// cut at most the last writes.
fn configure(connection: &Connection) -> rusqlite::Result<()> {
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

/// Why opening or reading the file failed.
#[derive(Debug)]
pub enum Failure {
    /// The file is not a database, or is damaged.
    Broken(String),
    /// Anything else: the file is in use, cannot be written, was made by a
    /// newer Hako, and so on.
    Other(String),
}

impl Failure {
    /// The same failure, which says what was being done.
    pub fn during(self, doing: &str) -> Failure {
        match self {
            Failure::Broken(message) => Failure::Broken(format!("{doing}: {message}")),
            Failure::Other(message) => Failure::Other(format!("{doing}: {message}")),
        }
    }

    pub fn into_message(self) -> String {
        match self {
            Failure::Broken(message) | Failure::Other(message) => message,
        }
    }
}

impl From<rusqlite::Error> for Failure {
    fn from(error: rusqlite::Error) -> Failure {
        // SQLite does not look at the text it hands out, nor at what kind of
        // value a damaged row says it has. The tables are STRICT, so a value
        // of another kind than its column's was not written by Hako.
        let broken = matches!(
            error.sqlite_error_code(),
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
        ) || matches!(
            error,
            rusqlite::Error::Utf8Error(..) | rusqlite::Error::InvalidColumnType(..)
        );
        if broken {
            Failure::Broken(error.to_string())
        } else {
            Failure::Other(error.to_string())
        }
    }
}

impl From<rusqlite_migration::Error> for Failure {
    fn from(error: rusqlite_migration::Error) -> Failure {
        match error {
            rusqlite_migration::Error::RusqliteError { err, .. } => Failure::from(err),
            rusqlite_migration::Error::MigrationDefinition(
                MigrationDefinitionError::DatabaseTooFarAhead,
            ) => Failure::Other("the database was made by a newer Hako".to_owned()),
            other => Failure::Other(other.to_string()),
        }
    }
}

/// Moves the file at `path` and the two files SQLite keeps beside it to the
/// same names with `.broken` added, over the ones set aside before.
fn set_aside(path: &Path) -> Result<(), String> {
    for suffix in ["", "-wal", "-shm"] {
        let from = with_suffix(path, suffix);
        let to = with_suffix(&from, ".broken");
        match std::fs::rename(&from, &to) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!("could not set {} aside: {error}", from.display()));
            }
        }
    }
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    /// Opens the database, and reads nothing from it.
    fn open(path: &Path) -> Result<Store, String> {
        Store::open(path, Ok)
    }

    fn count_uses(store: &Store) -> i64 {
        store
            .connection()
            .query_row("SELECT count(*) FROM item_uses", [], |row| row.get(0))
            .unwrap()
    }

    fn add_use(store: &Store) {
        store
            .connection()
            .execute(
                "INSERT INTO item_uses (item, used_at) VALUES ('app:/a', 1)",
                [],
            )
            .unwrap();
    }

    #[test]
    fn the_migrations_are_valid() {
        migrations()
            .to_latest(&mut connect(IN_MEMORY).unwrap())
            .unwrap();
    }

    #[test]
    fn makes_the_file_and_its_folder_with_the_tables() {
        let folder = Folder::new();
        let path = folder.join("data").join(FILE_NAME);
        let store = open(&path).unwrap();
        assert!(path.exists());
        assert_eq!(count_uses(&store), 0);
    }

    #[test]
    fn keeps_what_was_written_when_opened_again() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        add_use(&open(&path).unwrap());
        assert_eq!(count_uses(&open(&path).unwrap()), 1);
    }

    /// Hako kept this file in SQLite itself, 3.54.1, before it had SQLCipher.
    #[test]
    fn reads_the_file_of_a_hako_before_sqlcipher_and_leaves_it_unencrypted() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        std::fs::copy(
            concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/hako.db"),
            &path,
        )
        .unwrap();

        let store = open(&path).unwrap();
        assert_eq!(count_uses(&store), 3);
        add_use(&store);
        drop(store);

        assert_eq!(count_uses(&open(&path).unwrap()), 4);
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"SQLite format 3\0"));
    }

    #[test]
    fn writes_ahead_of_the_file() {
        let folder = Folder::new();
        let store = open(&folder.join(FILE_NAME)).unwrap();
        let mode: String = store
            .connection()
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    fn sets_aside_a_file_that_is_not_a_database_and_starts_again() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let junk = vec![b'x'; 4096];
        std::fs::write(&path, &junk).unwrap();
        // What SQLite kept beside it does not belong to the new file.
        std::fs::write(with_suffix(&path, "-wal"), b"wal").unwrap();

        let store = open(&path).unwrap();

        assert_eq!(count_uses(&store), 0);
        assert_eq!(std::fs::read(with_suffix(&path, ".broken")).unwrap(), junk);
        add_use(&store);
        assert_eq!(count_uses(&store), 1);
    }

    #[test]
    fn leaves_a_file_made_by_a_newer_hako_as_it_is() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        {
            let store = open(&path).unwrap();
            add_use(&store);
            store
                .connection()
                .pragma_update(None, "user_version", 99)
                .unwrap();
        }

        let error = open(&path).err().expect("a newer file is not opened");

        assert!(error.contains("newer Hako"), "{error}");
        assert!(!with_suffix(&path, ".broken").exists());
        let connection = connect(&path).unwrap();
        let uses: i64 = connection
            .query_row("SELECT count(*) FROM item_uses", [], |row| row.get(0))
            .unwrap();
        assert_eq!(uses, 1);
    }

    #[test]
    fn leaves_a_file_it_cannot_open_for_another_reason_as_it_is() {
        let folder = Folder::new();
        // A folder where the file should be: SQLite cannot open it, and it is
        // not a damaged database.
        let path = folder.join(FILE_NAME);
        std::fs::create_dir(&path).unwrap();

        assert!(open(&path).is_err());
        assert!(path.is_dir());
        assert!(!with_suffix(&path, ".broken").exists());
    }
}
