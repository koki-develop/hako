//! A trial, not for merge (DEV-415): the keychain code of Hako as it is, one
//! step per run, its answer written to a log. The key itself is never written.
use std::io::Write;

use rusqlite::Connection;

#[path = "."]
mod clipboard {
    #[path = "."]
    pub mod history {
        #[path = "../../src-tauri/src/clipboard/history/key.rs"]
        pub mod key;
        #[path = "../../src-tauri/src/clipboard/history/platform.rs"]
        pub mod platform;
    }
}
use clipboard::history::key::{Added, Key, Keychain, read_or_make};
use clipboard::history::platform::TeamKeychain;

fn keyed(path: &str, key: &Key) -> rusqlite::Result<Connection> {
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "key", key.for_sqlcipher())?;
    connection.query_row("SELECT count(*) FROM sqlite_master", [], |row| {
        row.get::<_, i64>(0)
    })?;
    Ok(connection)
}

fn read(db: &str) -> Result<String, String> {
    let Some(key) = TeamKeychain::HISTORY.read()? else {
        return Ok("no key".to_owned());
    };
    keyed(db, &key)
        .and_then(|connection| {
            connection.query_row("SELECT text FROM trial", [], |row| row.get::<_, String>(0))
        })
        .map(|text| format!("key read, database opened: {text}"))
        .map_err(|error| format!("key read, database NOT opened: {error}"))
}

fn run(what: &str, db: &str) -> Result<String, String> {
    match what {
        "make" => {
            let key = read_or_make(&TeamKeychain::HISTORY)?;
            keyed(db, &key)
                .and_then(|connection| {
                    connection.execute_batch(
                        "CREATE TABLE trial (text TEXT); INSERT INTO trial VALUES ('from the first build')",
                    )
                })
                .map_err(|error| error.to_string())?;
            Ok("key made, database made".to_owned())
        }
        "read" => read(db),
        "add-again" => {
            let other = Key::from_bytes(&[9; 32])?;
            let added = match TeamKeychain::HISTORY.add(&other)? {
                Added::Kept => "KEPT the second key",
                Added::AlreadyThere => "second key refused",
            };
            Ok(format!("{added}; {}", read(db)?))
        }
        other => Err(format!("unknown: {other}")),
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [log, what, db] = &arguments[..] else {
        std::process::exit(2);
    };
    let answer = run(what, db).unwrap_or_else(|error| format!("ERROR {error}"));
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .unwrap();
    writeln!(file, "[{}] {what}: {answer}", env!("TRIAL_BUILD")).unwrap();
}
