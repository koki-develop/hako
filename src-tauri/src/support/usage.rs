//! Which items were opened from the launcher, and how much each counts now.
//!
//! Each opening is kept in the database, by the id of its item, whatever kind
//! the item is. In memory each item has a weight: every opening adds 1, and a
//! weight halves every 30 days, so an item opened often long ago counts less
//! than one opened a few times lately. Searches read the weights in memory
//! alone, so typing never waits for the disk. No Tauri types.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::params;

use crate::support::store::{Failure, Store};

/// The time it takes a weight to halve, in milliseconds: 30 days, as in
/// Firefox's address bar.
const HALF_LIFE: f64 = 30.0 * DAY as f64;

/// Openings older than this are deleted: by then one counts for less than
/// 1/4000.
const KEPT: i64 = 365 * DAY;

const DAY: i64 = 24 * 60 * 60 * 1000;

/// The time now, in milliseconds since 1970.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// An item's weight as it was at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weight {
    pub value: f64,
    pub at: i64,
}

impl Weight {
    /// The weight at `now`. A time before the weight's, as after the clock
    /// was put back, counts as no time at all.
    pub fn at(self, now: i64) -> f64 {
        let elapsed = (now - self.at).max(0) as f64;
        self.value * (-elapsed / HALF_LIFE).exp2()
    }

    /// The weight after one more opening at `now`.
    pub fn opened(self, now: i64) -> Weight {
        Weight {
            value: self.at(now) + 1.0,
            at: self.at.max(now),
        }
    }
}

/// The weight of each item at one time.
pub struct Weights(HashMap<String, f64>);

impl Weights {
    /// The weight of the item with `id`: 0 when it was never opened.
    pub fn of(&self, id: &str) -> f64 {
        self.0.get(id).copied().unwrap_or(0.0)
    }
}

/// The openings of the launcher's items.
#[derive(Default)]
pub struct Usage {
    /// The database, once it is open. Until then, or when it cannot be
    /// opened, openings are remembered in memory alone, for this run.
    store: OnceLock<Store>,
    weights: Mutex<HashMap<String, Weight>>,
}

impl Usage {
    /// Starts keeping openings in `store`, which has those that were `kept`. Once.
    pub fn attach(&self, store: Store, kept: Kept) {
        if self.store.set(store).is_err() {
            log::error!("the openings already have a database");
            return;
        }
        let mut weights = self.lock();
        for (item, at) in kept.0 {
            let weight = weights.entry(item).or_insert(Weight { value: 0.0, at });
            *weight = weight.opened(at);
        }
    }

    /// Records that the item with `id` was opened at `now`: in the database
    /// first, so that what the launcher shows has been kept, then in memory.
    /// A failure to keep it is returned, and it is remembered for this run
    /// all the same.
    pub fn record(&self, id: &str, now: i64) -> Result<(), String> {
        let kept = self
            .store
            .get()
            .map_or(Ok(()), |store| write(store, id, now));
        let mut weights = self.lock();
        let weight = weights.entry(id.to_owned()).or_insert(Weight {
            value: 0.0,
            at: now,
        });
        *weight = weight.opened(now);
        kept
    }

    /// The weight of every item at `now`.
    pub fn weights(&self, now: i64) -> Weights {
        Weights(
            self.lock()
                .iter()
                .map(|(id, weight)| (id.clone(), weight.at(now)))
                .collect(),
        )
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Weight>> {
        self.weights
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The openings in a database, oldest first: the item, and when.
pub struct Kept(Vec<(String, i64)>);

/// Deletes the openings too old to count, and reads the rest. It is apart from
/// [`Usage::attach`] so that nothing is kept in a database before all that Hako remembers
/// in it could be read: [`Store::open`] makes a new one when it is damaged.
pub fn read(store: &Store, now: i64) -> Result<Kept, Failure> {
    let connection = store.connection();
    forget_old(&connection, now)?;
    read_all(&connection)
        .map(Kept)
        .map_err(|error| Failure::from(error).during("could not read the openings"))
}

fn read_all(connection: &rusqlite::Connection) -> rusqlite::Result<Vec<(String, i64)>> {
    connection
        .prepare("SELECT item, used_at FROM item_uses ORDER BY used_at")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// Keeps one opening, and deletes the openings too old to count.
fn write(store: &Store, id: &str, now: i64) -> Result<(), String> {
    let connection = store.connection();
    connection
        .execute(
            "INSERT INTO item_uses (item, used_at) VALUES (?1, ?2)",
            params![id, now],
        )
        .map_err(|error| format!("could not keep an opening: {error}"))?;
    forget_old(&connection, now).map_err(Failure::into_message)
}

fn forget_old(connection: &rusqlite::Connection, now: i64) -> Result<(), Failure> {
    connection
        .execute(
            "DELETE FROM item_uses WHERE used_at < ?1",
            params![now - KEPT],
        )
        .map(drop)
        .map_err(|error| Failure::from(error).during("could not delete old openings"))
}

#[cfg(test)]
mod tests {
    use std::io::{Seek, SeekFrom, Write};
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::support::store::{FILE_NAME, Store};
    use crate::testing::Folder;

    /// Some time in December 2026.
    const NOW: i64 = 1_797_000_000_000;

    fn close(actual: f64, expected: f64) -> bool {
        (actual - expected).abs() < 1e-9
    }

    fn opened_at(times: &[i64]) -> Usage {
        let usage = Usage::default();
        for &at in times {
            usage.record("app:/a", at).unwrap();
        }
        usage
    }

    #[test]
    fn tells_the_time_in_milliseconds() {
        // From December 2026 to 2286: in seconds it would be less, in microseconds more.
        assert!((NOW..10_000_000_000_000).contains(&now()), "{}", now());
    }

    #[test]
    fn an_opening_now_weighs_one_and_halves_every_30_days() {
        let usage = opened_at(&[NOW]);
        assert!(close(usage.weights(NOW).of("app:/a"), 1.0));
        assert!(close(usage.weights(NOW + 30 * DAY).of("app:/a"), 0.5));
        assert!(close(usage.weights(NOW + 60 * DAY).of("app:/a"), 0.25));
    }

    #[test]
    fn halves_after_30_days_in_milliseconds() {
        let usage = opened_at(&[NOW]);
        assert!(close(usage.weights(NOW + 2_592_000_000).of("app:/a"), 0.5));
    }

    #[test]
    fn weighs_nothing_for_an_item_never_opened() {
        assert!(close(Usage::default().weights(NOW).of("app:/a"), 0.0));
    }

    #[test]
    fn adds_up_the_openings() {
        let usage = opened_at(&[NOW - 30 * DAY, NOW, NOW]);
        assert!(close(usage.weights(NOW).of("app:/a"), 2.5));
    }

    #[test]
    fn counts_two_openings_yesterday_above_ten_three_months_ago() {
        let usage = Usage::default();
        for _ in 0..10 {
            usage.record("app:/old", NOW - 90 * DAY).unwrap();
        }
        for _ in 0..2 {
            usage.record("app:/new", NOW - DAY).unwrap();
        }
        let weights = usage.weights(NOW);
        assert!(close(weights.of("app:/old"), 1.25));
        assert!(weights.of("app:/new") > weights.of("app:/old"));
    }

    #[test]
    fn keeps_halving_while_hako_keeps_running() {
        let usage = opened_at(&[NOW]);
        // Read once, as a search would, then 30 days later.
        let _ = usage.weights(NOW + DAY);
        assert!(close(usage.weights(NOW + 30 * DAY).of("app:/a"), 0.5));
    }

    #[test]
    fn counts_an_opening_after_the_clock_went_back_as_one() {
        let usage = opened_at(&[NOW + 10 * DAY]);
        assert!(close(usage.weights(NOW).of("app:/a"), 1.0));
        usage.record("app:/a", NOW).unwrap();
        assert!(close(usage.weights(NOW).of("app:/a"), 2.0));
    }

    #[test]
    fn keeps_the_openings_in_the_database_for_the_next_run() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let first = Usage::default();
        Store::open(&path, |store| attach(&first, store)).unwrap();
        first.record("app:/a", NOW - 30 * DAY).unwrap();
        first.record("app:/a", NOW).unwrap();
        drop(first);

        let next = Usage::default();
        Store::open(&path, |store| attach(&next, store)).unwrap();

        assert!(close(next.weights(NOW).of("app:/a"), 1.5));
    }

    /// The times left in the database once it was opened with openings at
    /// `times`.
    fn kept_of(times: &[i64]) -> Vec<i64> {
        let store = Store::in_memory();
        for at in times {
            store
                .connection()
                .execute(
                    "INSERT INTO item_uses (item, used_at) VALUES ('app:/a', ?1)",
                    params![at],
                )
                .unwrap();
        }
        let usage = Usage::default();
        attach(&usage, store).unwrap();

        let connection = usage.store.get().unwrap().connection();
        let mut statement = connection.prepare("SELECT used_at FROM item_uses").unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn deletes_openings_older_than_a_year() {
        assert_eq!(
            kept_of(&[NOW - 366 * DAY, NOW - 364 * DAY]),
            [NOW - 364 * DAY]
        );
    }

    #[test]
    fn deletes_an_opening_once_it_is_more_than_365_days_old() {
        // In milliseconds, as the database has it.
        let year = 31_536_000_000;

        assert_eq!(kept_of(&[NOW - year - 1, NOW - year]), [NOW - year]);
    }

    #[test]
    fn remembers_openings_for_the_run_without_a_database() {
        let usage = Usage::default();
        usage.record("app:/a", NOW).unwrap();
        assert!(close(usage.weights(NOW).of("app:/a"), 1.0));
    }

    #[test]
    fn keeps_nothing_in_a_database_whose_openings_cannot_be_read() {
        let store = Store::in_memory();
        store
            .connection()
            .execute("DROP TABLE item_uses", [])
            .unwrap();
        let usage = Usage::default();
        assert!(attach(&usage, store).is_err());

        assert!(usage.store.get().is_none());
        usage.record("app:/a", NOW).unwrap();
        assert!(close(usage.weights(NOW).of("app:/a"), 1.0));
    }

    /// The path of a database in `folder` with 2,000 openings in it, more
    /// than one page of the file holds, once `change` has been at it.
    fn database(folder: &Folder, change: impl FnOnce(&rusqlite::Connection)) -> PathBuf {
        let path = folder.join(FILE_NAME);
        let store = Store::open(&path, Ok).unwrap();
        let connection = store.connection();
        connection
            .execute(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
                INSERT INTO item_uses (item, used_at) SELECT 'app:/Applications/a', ?1 - i FROM n",
                params![NOW],
            )
            .unwrap();
        change(&connection);
        drop(connection);
        path
    }

    /// Writes nothing but zeros over the last page of the openings.
    fn damage(path: &Path) {
        let connection = crate::support::store::connect(path).unwrap();
        let (page, size): (u32, u32) = connection
            .query_row(
                "SELECT max(pageno), max(pgsize) FROM dbstat WHERE name = 'item_uses'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        drop(connection);
        let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        file.seek(SeekFrom::Start(u64::from(page - 1) * u64::from(size)))
            .unwrap();
        file.write_all(&vec![0; size as usize]).unwrap();
    }

    fn attach(usage: &Usage, store: Store) -> Result<(), Failure> {
        let kept = read(&store, NOW)?;
        usage.attach(store, kept);
        Ok(())
    }

    fn open(path: &Path) -> Result<Usage, String> {
        let usage = Usage::default();
        Store::open(path, |store| attach(&usage, store))?;
        Ok(usage)
    }

    fn set_aside(path: &Path) -> bool {
        path.with_extension("db.broken").exists()
    }

    /// Checks that Hako sets the database aside, and remembers from then on.
    fn starts_again(path: &Path) {
        let usage = open(path).unwrap();
        assert!(set_aside(path));
        assert!(close(usage.weights(NOW).of("app:/a"), 0.0));
        usage.record("app:/a", NOW).unwrap();
        drop(usage);

        assert!(close(open(path).unwrap().weights(NOW).of("app:/a"), 1.0));
    }

    #[test]
    fn starts_again_when_a_page_of_the_openings_is_damaged() {
        let folder = Folder::new();
        let path = database(&folder, |_| {});
        damage(&path);

        starts_again(&path);
    }

    #[test]
    fn starts_again_when_the_index_has_an_opening_the_table_does_not() {
        let folder = Folder::new();
        // The index is hidden from SQLite while an opening is deleted.
        let path = database(&folder, |connection| {
            connection
                .execute_batch(
                    "PRAGMA writable_schema = ON;
                    CREATE TEMP TABLE hidden AS
                        SELECT * FROM sqlite_schema WHERE name = 'item_uses_used_at';
                    DELETE FROM sqlite_schema WHERE name = 'item_uses_used_at';
                    PRAGMA writable_schema = RESET;
                    DELETE FROM item_uses WHERE rowid = 1000;
                    PRAGMA writable_schema = ON;
                    INSERT INTO sqlite_schema SELECT * FROM hidden;
                    PRAGMA writable_schema = RESET;",
                )
                .unwrap();
        });

        starts_again(&path);
    }

    #[test]
    fn starts_again_when_the_text_of_an_opening_is_damaged() {
        let folder = Folder::new();
        let path = database(&folder, |connection| {
            connection
                .execute(
                    "UPDATE item_uses SET item = CAST(x'ff' AS TEXT) WHERE rowid = 1000",
                    [],
                )
                .unwrap();
        });

        starts_again(&path);
    }

    #[test]
    fn starts_again_when_an_opening_is_of_another_kind_than_its_column() {
        let folder = Folder::new();
        // SQLite takes the value while it does not know the table is STRICT.
        let path = database(&folder, |connection| {
            connection
                .execute_batch(
                    "PRAGMA writable_schema = ON;
                    UPDATE sqlite_schema SET sql = replace(sql, 'STRICT', '')
                        WHERE name = 'item_uses';
                    PRAGMA writable_schema = RESET;
                    UPDATE item_uses SET item = x'00' WHERE rowid = 1000;
                    PRAGMA writable_schema = ON;
                    UPDATE sqlite_schema SET sql = sql || 'STRICT' WHERE name = 'item_uses';
                    PRAGMA writable_schema = RESET;",
                )
                .unwrap();
        });

        starts_again(&path);
    }

    #[test]
    fn leaves_a_database_it_cannot_read_for_another_reason_as_it_is() {
        let folder = Folder::new();
        let path = database(&folder, |connection| {
            connection.execute("DROP TABLE item_uses", []).unwrap();
        });

        assert!(open(&path).is_err());
        assert!(!set_aside(&path));
    }

    #[test]
    fn leaves_a_database_made_by_a_newer_hako_as_it_is_even_when_damaged() {
        let folder = Folder::new();
        let path = database(&folder, |connection| {
            connection.pragma_update(None, "user_version", 99).unwrap();
        });
        damage(&path);

        let error = open(&path).err().expect("a newer database is not opened");

        assert!(error.contains("newer Hako"), "{error}");
        assert!(!set_aside(&path));
    }

    #[test]
    fn remembers_an_opening_it_could_not_keep_and_says_so() {
        let usage = Usage::default();
        attach(&usage, Store::in_memory()).unwrap();
        usage
            .store
            .get()
            .unwrap()
            .connection()
            .execute("DROP TABLE item_uses", [])
            .unwrap();

        assert!(usage.record("app:/a", NOW).is_err());
        assert!(close(usage.weights(NOW).of("app:/a"), 1.0));
    }
}
