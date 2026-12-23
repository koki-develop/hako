//! The record Hako keeps of what it did and what failed, for finding out
//! afterwards why something did not work on a Mac nobody was watching.

mod export;
mod home;
mod platform;

use std::panic::{self, PanicHookInfo};

use log::LevelFilter;
use tauri::{AppHandle, Manager};
use tauri_plugin_log::{Builder, RotationStrategy, Target, TargetKind, TimezoneStrategy};

pub use export::show_file;
use home::WithoutHome;

/// The name of the file the record is kept in, without ".log". It goes in the
/// folder macOS keeps the logs of apps in, `~/Library/Logs/<identifier>/`.
const FILE_NAME: &str = "hako";

/// A file of the record is set aside once it reaches this many bytes.
const MAX_FILE_SIZE: u128 = 1_000_000;

/// How many set-aside files are kept. With the one written to, the record
/// stays under 5 MB, and the oldest lines go first.
const KEPT_FILES: usize = 4;

/// Where the failures the page reports are recorded as coming from.
const PAGE_TARGET: &str = "page";

/// The longest message from the page that is recorded, in characters.
const MAX_PAGE_MESSAGE: usize = 1000;

/// Starts keeping the record: in its file and on standard error, or on
/// standard error alone when the file cannot be kept. Panics from then on are
/// recorded too. What fails before `setup` runs, while Tauri makes the windows
/// and the plugins, is not in the record.
pub fn start(app: &AppHandle) {
    let (level, logger, failure) = match record(
        [
            Target::new(TargetKind::Stderr),
            Target::new(TargetKind::LogDir {
                file_name: Some(FILE_NAME.to_owned()),
            }),
        ],
        app,
    ) {
        Ok((level, logger)) => (level, logger, None),
        Err(error) => {
            let (level, logger) = record([Target::new(TargetKind::Stderr)], app)
                .expect("a record on standard error alone opens no file");
            (level, logger, Some(error))
        }
    };
    let logger = WithoutHome {
        home: home(app),
        kept_by: logger,
    };
    tauri_plugin_log::attach_logger(level, Box::new(logger)).expect("the record is started once");
    if let Some(error) = failure {
        log::error!(
            "could not keep the record in a file, so it goes to standard error alone: {error}"
        );
    }
    record_panics();
}

/// A record kept at `targets`. The plugin the builder also makes is left out:
/// it lets the page record through the plugin's own command, which the page
/// does not use.
fn record(
    targets: impl IntoIterator<Item = Target>,
    app: &AppHandle,
) -> Result<(LevelFilter, Box<dyn log::Log>), tauri_plugin_log::Error> {
    let (_plugin, level, logger) = Builder::new()
        .targets(targets)
        .level(LevelFilter::Info)
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .max_file_size(MAX_FILE_SIZE)
        .rotation_strategy(RotationStrategy::KeepSome(KEPT_FILES))
        .split(app)?;
    Ok((level, logger))
}

/// The home folder of the user, or nothing when it cannot be found.
fn home(app: &AppHandle) -> String {
    app.path()
        .home_dir()
        .map(|home| home.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Records each panic as an error, then lets it go on as it would have.
pub fn record_panics() {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        log::error!("{}", panic_message(info));
        previous(info);
    }));
}

/// What a panic said, and where.
fn panic_message(info: &PanicHookInfo) -> String {
    let message = info.payload_as_str().unwrap_or("no message");
    match info.location() {
        Some(location) => format!("panicked at {location}: {message}"),
        None => format!("panicked: {message}"),
    }
}

/// Records a failure the page did not handle itself.
#[tauri::command]
pub fn record_page_error(message: String) {
    log::error!(target: PAGE_TARGET, "{}", one_line(&message));
}

/// The message on one line, cut to [`MAX_PAGE_MESSAGE`] characters, so that
/// one failure is one line of the record and cannot fill it.
fn one_line(message: &str) -> String {
    let mut line: String = message
        .split(['\n', '\r'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" / ");
    if line.chars().count() > MAX_PAGE_MESSAGE {
        line = line.chars().take(MAX_PAGE_MESSAGE).collect();
        line.push('…');
    }
    line
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, Once};

    use log::{Level, Log, Metadata, Record};

    use super::*;

    /// What was recorded while the tests ran, by every test at once.
    static RECORDS: Mutex<Vec<(Level, String)>> = Mutex::new(Vec::new());

    struct Recorder;

    impl Log for Recorder {
        fn enabled(&self, _metadata: &Metadata) -> bool {
            true
        }
        fn log(&self, record: &Record) {
            RECORDS
                .lock()
                .unwrap()
                .push((record.level(), record.args().to_string()));
        }
        fn flush(&self) {}
    }

    /// Records into [`RECORDS`], and panics into the record, from now on.
    fn record_into_records() {
        static START: Once = Once::new();
        START.call_once(|| {
            log::set_logger(&Recorder).expect("no other test sets a logger");
            log::set_max_level(log::LevelFilter::Info);
            record_panics();
        });
    }

    /// What was recorded with `words` in it.
    fn recorded_with(words: &str) -> Vec<(Level, String)> {
        RECORDS
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, message)| message.contains(words))
            .cloned()
            .collect()
    }

    #[test]
    fn records_a_panic_as_an_error() {
        record_into_records();

        let result = panic::catch_unwind(|| panic!("a panic only this test makes"));

        assert!(result.is_err());
        let recorded = recorded_with("a panic only this test makes");
        assert_eq!(recorded.len(), 1, "{recorded:?}");
        assert_eq!(recorded[0].0, Level::Error);
    }

    #[test]
    fn records_a_page_error_on_one_line() {
        record_into_records();

        record_page_error("a page error only this test makes\n    at line 1".to_owned());

        let recorded = recorded_with("a page error only this test makes");
        assert_eq!(recorded.len(), 1, "{recorded:?}");
        assert_eq!(recorded[0].0, Level::Error);
        assert!(!recorded[0].1.contains('\n'), "{recorded:?}");
    }

    #[test]
    fn keeps_a_page_error_of_the_longest_length_whole() {
        let longest = "x".repeat(MAX_PAGE_MESSAGE);

        assert_eq!(one_line(&longest), longest);
    }

    #[test]
    fn cuts_a_long_page_error() {
        let long = "x".repeat(MAX_PAGE_MESSAGE + 500);

        assert_eq!(one_line(&long).chars().count(), MAX_PAGE_MESSAGE + 1);
        assert!(one_line(&long).ends_with('…'));
    }
}
