//! What the tests of every module share.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, Once, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use log::{Level, Log, Metadata, Record};

/// Longer than anything a test waits for takes, unless it hangs.
pub const PATIENCE: Duration = Duration::from_secs(20);

/// Waits until it is `done`, and fails with `what` it waited for.
pub fn wait(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < PATIENCE, "{what}");
        thread::sleep(Duration::from_millis(5));
    }
}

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

/// Has [`recorded_with`] know what is recorded from now on.
pub fn keep_the_record() {
    static START: Once = Once::new();
    START.call_once(|| {
        log::set_logger(&Recorder).expect("nothing else sets a logger in the tests");
        log::set_max_level(log::LevelFilter::Info);
    });
}

/// What was recorded with `words` in it.
pub fn recorded_with(words: &str) -> Vec<(Level, String)> {
    RECORDS
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, message)| message.contains(words))
        .cloned()
        .collect()
}

/// Starts these tests again as another process that runs one `test` alone:
/// `cargo test` has no other to start. The test prints to standard output on its
/// own, so the pipe is handed on as another file, `/dev/fd/3`.
pub fn another_process(test: &str) -> Command {
    let mut command = Command::new("sh");
    command
        .args(["-c", r#"exec "$0" --exact "$1" 3>&1 1>/dev/null"#])
        .arg(std::env::current_exe().unwrap())
        .arg(test);
    command
}

/// A new, empty folder of its own for one test, removed when it is dropped.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Folder {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "hako-test-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a test folder is made");
        Folder(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, path: impl AsRef<Path>) -> PathBuf {
        self.0.join(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Every order in which these can come.
pub fn orders<T: Copy>(of: &[T]) -> Vec<Vec<T>> {
    if of.is_empty() {
        return vec![Vec::new()];
    }
    (0..of.len())
        .flat_map(|first| {
            let mut rest = of.to_vec();
            let first = rest.remove(first);
            orders(&rest)
                .into_iter()
                .map(move |rest| [&[first], &*rest].concat())
        })
        .collect()
}

/// Every order in which the two can come together, each in its own order.
pub fn merged<T: Copy>(one: &[T], other: &[T]) -> Vec<Vec<T>> {
    let (Some(first), Some(second)) = (one.first(), other.first()) else {
        return vec![[one, other].concat()];
    };
    let start = |first: &T, rest: Vec<Vec<T>>| {
        rest.into_iter()
            .map(|rest| [&[*first], &*rest].concat())
            .collect::<Vec<_>>()
    };
    let mut all = start(first, merged(&one[1..], other));
    all.extend(start(second, merged(one, &other[1..])));
    all
}

/// An app macOS can run, which names no icon and runs `script`. Its
/// identifier is its own, so that macOS does not take it for another
/// test's app.
#[cfg(target_os = "macos")]
pub fn make_app(app: &Path, script: &str) {
    use std::os::unix::fs::PermissionsExt;

    let folder = app.parent().unwrap().file_name().unwrap().to_string_lossy();
    let name = app.file_stem().unwrap().to_string_lossy();
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::write(
        app.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>run</string>
<key>CFBundleIdentifier</key><string>com.example.{folder}.{name}</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>"#
        ),
    )
    .unwrap();
    let executable = app.join("Contents/MacOS/run");
    std::fs::write(&executable, script).unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Has the thread that calls this be the one that initializes SQLite, slowly
/// enough for another to open a database in the midst of it: SQLite counts as
/// ready before SQLCipher is. The other may start once `begun` hears of it. Only
/// for a process where nothing has used SQLite, and nothing else does until this
/// returns.
pub fn initialize_sqlite_slowly(begun: Sender<()>) {
    use rusqlite::ffi::{
        SQLITE_CONFIG_GETMUTEX, SQLITE_CONFIG_MUTEX, SQLITE_MUTEX_STATIC_MAIN, SQLITE_OK,
        sqlite3_config, sqlite3_mutex, sqlite3_mutex_alloc, sqlite3_mutex_methods,
    };

    type Enter = unsafe extern "C" fn(*mut sqlite3_mutex);

    static ENTER: OnceLock<Enter> = OnceLock::new();

    thread_local! {
        /// SQLite's main lock, on the thread that is slow.
        static MAIN: Cell<Option<*mut sqlite3_mutex>> = const { Cell::new(None) };
        /// How many times it took that.
        static TAKEN: Cell<u32> = const { Cell::new(0) };
        static BEGUN: Cell<Option<Sender<()>>> = const { Cell::new(None) };
    }

    unsafe extern "C" fn enter(mutex: *mut sqlite3_mutex) {
        let enter = ENTER.get().unwrap();
        if MAIN.get() == Some(mutex) {
            TAKEN.set(TAKEN.get() + 1);
            // The first time is before it takes the lock of the initialization,
            // and the second while it has that: nobody else can do it now.
            if TAKEN.get() == 2
                && let Some(begun) = BEGUN.take()
            {
                begun.send(()).unwrap();
            }
            // Between two locks is where another thread can go ahead.
            thread::sleep(Duration::from_millis(5));
        }
        // SAFETY: SQLite calls this with a mutex it made, as it would call that.
        unsafe { enter(mutex) };
    }

    // SAFETY: the main lock is there before SQLite is initialized. Until then,
    // and while no other thread uses SQLite, its methods may be replaced, and
    // these are its own but for one that calls its own. A struct of C functions
    // may be zeros.
    unsafe {
        MAIN.set(Some(sqlite3_mutex_alloc(SQLITE_MUTEX_STATIC_MAIN)));
        let mut methods: sqlite3_mutex_methods = std::mem::zeroed();
        assert_eq!(
            sqlite3_config(SQLITE_CONFIG_GETMUTEX, &raw mut methods),
            SQLITE_OK
        );
        ENTER.set(methods.xMutexEnter.unwrap()).unwrap();
        methods.xMutexEnter = Some(enter);
        assert_eq!(
            sqlite3_config(SQLITE_CONFIG_MUTEX, &raw const methods),
            SQLITE_OK
        );
    }
    BEGUN.set(Some(begun));
}
