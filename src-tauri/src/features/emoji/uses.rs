//! Which emoji and symbols were taken, and how much each counts now, as `usage.rs` counts
//! the items of the launcher. Of each one row is kept: how much it counted when it was
//! last taken, and when that was. Not each time it was, nor what it was found with or went
//! into. No Tauri types.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use rusqlite::{Connection, params};

use crate::support::store::{Failure, Store};
use crate::support::usage::Weight;

/// Those in a database.
pub struct Kept(HashMap<String, Weight>);

pub fn read(store: &Store) -> Result<Kept, Failure> {
    read_all(&store.connection())
        .map(Kept)
        .map_err(|error| Failure::from(error).during("could not read the emoji that were used"))
}

fn read_all(connection: &Connection) -> rusqlite::Result<HashMap<String, Weight>> {
    connection
        .prepare("SELECT emoji, weight, used_at FROM emoji_uses")?
        .query_map([], |row| {
            let weight = Weight {
                value: row.get(1)?,
                at: row.get(2)?,
            };
            Ok((row.get(0)?, weight))
        })?
        .collect()
}

#[derive(Default)]
pub struct Uses {
    /// The database, once it is open. Until then, or when it cannot be opened, they are
    /// remembered in memory alone, for this run.
    store: OnceLock<Store>,
    weights: Mutex<HashMap<String, Weight>>,
}

impl Uses {
    /// Starts keeping them in `store`, which has those that were `kept`. Once, before the
    /// user can take any.
    pub fn attach(&self, store: Store, kept: Kept) {
        if self.store.set(store).is_err() {
            log::error!("the emoji already have a database");
            return;
        }
        *self.lock() = kept.0;
    }

    /// The one with `text`, without the color of a skin, was taken at `now`. A failure to
    /// keep that is returned, and it is remembered for this run all the same.
    pub fn record(&self, text: &str, now: i64) -> Result<(), String> {
        let weight = {
            let mut weights = self.lock();
            let weight = weights
                .get(text)
                .copied()
                .unwrap_or(Weight {
                    value: 0.0,
                    at: now,
                })
                .opened(now);
            weights.insert(text.to_owned(), weight);
            weight
        };
        // Finding them does not wait for the disk.
        let Some(store) = self.store.get() else {
            return Ok(());
        };
        store
            .connection()
            .execute(
                "INSERT OR REPLACE INTO emoji_uses (emoji, weight, used_at) VALUES (?1, ?2, ?3)",
                params![text, weight.value, weight.at],
            )
            .map(drop)
            .map_err(|error| format!("could not keep that an emoji was used: {error}"))
    }

    /// How much each counts at `now`. One that was never taken is not among them.
    pub fn weights(&self, now: i64) -> HashMap<String, f64> {
        self.lock()
            .iter()
            .map(|(text, weight)| (text.clone(), weight.at(now)))
            .collect()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Weight>> {
        self.weights.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::store::FILE_NAME;
    use crate::testing::Folder;

    const DAY: i64 = 24 * 60 * 60 * 1000;
    const NOW: i64 = 1_797_000_000_000;

    fn open(folder: &Folder) -> Uses {
        let uses = Uses::default();
        Store::open(&folder.join(FILE_NAME), |store| {
            let kept = read(&store)?;
            uses.attach(store, kept);
            Ok(())
        })
        .unwrap();
        uses
    }

    fn close(one: f64, other: f64) -> bool {
        (one - other).abs() < 1e-9
    }

    #[test]
    fn counts_for_half_after_thirty_days() {
        let uses = Uses::default();
        uses.record("🎉", NOW).unwrap();
        uses.record("🎉", NOW).unwrap();
        assert!(close(uses.weights(NOW)["🎉"], 2.0));
        assert!(close(uses.weights(NOW + 30 * DAY)["🎉"], 1.0));
    }

    #[test]
    fn counts_no_less_once_the_clock_was_put_back() {
        let uses = Uses::default();
        uses.record("🎉", NOW).unwrap();
        uses.record("🎉", NOW - DAY).unwrap();
        assert!(close(uses.weights(NOW - DAY)["🎉"], 2.0));
    }

    #[test]
    fn are_there_in_the_next_run() {
        let folder = Folder::new();
        let first = open(&folder);
        first.record("🎉", NOW - 30 * DAY).unwrap();
        first.record("🎉", NOW).unwrap();
        first.record("★", NOW).unwrap();
        drop(first);

        let weights = open(&folder).weights(NOW);
        assert!(close(weights["🎉"], 1.5));
        assert!(close(weights["★"], 1.0));
        assert_eq!(weights.len(), 2);
    }

    #[test]
    fn are_kept_in_the_database_of_a_hako_that_had_none() {
        let folder = Folder::new();
        std::fs::copy(
            concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/hako.db"),
            folder.join(FILE_NAME),
        )
        .unwrap();
        let uses = open(&folder);
        assert!(uses.weights(NOW).is_empty());
        uses.record("🎉", NOW).unwrap();
        drop(uses);
        assert!(close(open(&folder).weights(NOW)["🎉"], 1.0));
    }

    /// However often it was, the database has one time of it: the last.
    #[test]
    fn one_row_is_kept_of_each() {
        let folder = Folder::new();
        let uses = open(&folder);
        for day in 0..5 {
            uses.record("🎉", NOW + day * DAY).unwrap();
        }
        let times: Vec<i64> = uses
            .store
            .get()
            .unwrap()
            .connection()
            .prepare("SELECT used_at FROM emoji_uses")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(times, [NOW + 4 * DAY]);
    }

    #[test]
    fn are_remembered_for_the_run_without_a_database() {
        let uses = Uses::default();
        uses.record("🎉", NOW).unwrap();
        assert!(close(uses.weights(NOW)["🎉"], 1.0));
    }

    #[test]
    fn a_database_without_their_table_cannot_be_read() {
        let store = Store::in_memory();
        store
            .connection()
            .execute("DROP TABLE emoji_uses", [])
            .unwrap();
        assert!(read(&store).is_err());
    }
}
