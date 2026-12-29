//! Following what the user copies in any app, for the clipboard history.
//!
//! Hako itself looks only at how often the clipboard changed (`watch.rs`), and a
//! process of its own reads each copy (`read.rs`, started by `recorder.rs`).
//! What was read is written in the history (`history.rs`) by `keeper.rs`, and
//! images are made smaller for the list after that (`convert.rs`). Of a file
//! it is kept where it is, and what `files.rs` finds it with once it was moved.
//! `screen.rs` starts it, and shows what is kept.

mod convert;
mod files;
mod history;
pub mod image;
mod keeper;
mod kind;
pub mod message;
mod on_the_way;
pub mod over;
pub mod period;
mod pictures;
mod platform;
mod put;
mod read;
mod recorder;
pub mod screen;
mod search;
mod shown;
pub mod take;
mod taking;
mod tidying;
mod view;
mod watch;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

pub use convert::convert_if_asked;
pub use files::find_if_asked;
pub use pictures::SCHEME as PICTURE_SCHEME;
pub use read::read_if_asked;
pub use watch::Access;

use history::{History, TeamKeychain};
use keeper::News;
use on_the_way::OnTheWay;
use recorder::{Recorder, Unread};
use watch::{Found, Watch};

use crate::base::permissions::Permission;

/// What the history cannot be used without.
pub const NEEDED: [Permission; 2] = [Permission::ControlApps, Permission::ReadClipboard];

/// How often Hako looks whether something was copied.
const INTERVAL: Duration = Duration::from_millis(500);

/// The name of the folder of the history in Hako's data folder.
const FOLDER: &str = "clipboard";

/// Following what is copied, from when it was made.
pub struct Clipboard {
    following: Arc<Mutex<Following>>,
    on_the_way: OnTheWay,
}

struct Following {
    /// Set once nothing can be kept any more.
    stopped: Arc<AtomicBool>,
    watch: Watch,
    recorder: Recorder,
    /// Whether macOS lets Hako read what is copied, and whether it did at the last
    /// copy.
    is_allowed: Box<dyn Fn() -> bool + Send>,
    was_allowed: bool,
}

impl Clipboard {
    /// Keeps each copy made from now on in the history that `open` opens, while
    /// `is_allowed`, and tells what becomes of it. The history is opened and told of
    /// on threads of their own, and the rest is on the main thread, as this is.
    pub fn follow(
        open: impl FnOnce() -> Result<Arc<History>, String> + Send + 'static,
        is_allowed: impl Fn() -> bool + Send + 'static,
        tell: impl Fn(News) + Send + Sync + 'static,
    ) -> std::io::Result<Clipboard> {
        let executable = std::env::current_exe()?;
        let stopped = Arc::new(AtomicBool::new(false));
        let tell = {
            let stopped = Arc::clone(&stopped);
            move |news| {
                if matches!(news, News::Broke) {
                    stopped.store(true, Ordering::Relaxed);
                }
                tell(news);
            }
        };
        let on_the_way = OnTheWay::default();
        let recorder = Recorder::new(
            {
                let executable = executable.clone();
                move |count| recorder::this_executable(&executable, count)
            },
            on_the_way.clone(),
            keeper::keep_in(
                open,
                move || convert::this_executable(&executable),
                on_the_way.clone(),
                tell,
            ),
        );
        let following = Arc::new(Mutex::new(Following {
            stopped,
            watch: Watch::new(platform::count(), platform::in_front()),
            recorder,
            was_allowed: is_allowed(),
            is_allowed: Box::new(is_allowed),
        }));
        let (looked, came) = (Arc::clone(&following), Arc::clone(&following));
        platform::follow(
            INTERVAL,
            move || lock(&looked).look(),
            move |app| lock(&came).came_to_front(app),
        );
        Ok(Clipboard {
            following,
            on_the_way,
        })
    }

    /// Whether something that was copied is yet to be written.
    pub fn is_keeping(&self) -> bool {
        self.on_the_way.is_any()
    }

    /// Finds a copy that was just made, and not only at the next time to look, and
    /// gives what tells when it is read. Called on the main thread.
    pub fn look(&self) -> Arc<Unread> {
        let mut following = lock(&self.following);
        following.look();
        following.recorder.unread()
    }

    /// Hako put something on the clipboard itself, which left it at `count`.
    /// Called on the main thread, before it does anything else.
    pub fn put(&self, count: i64) {
        lock(&self.following).watch.put(count);
    }

    /// Keeps text that Hako put on the clipboard and that is not from the history, like
    /// a copy made in the app `source`, which is Hako. Called on the main thread.
    pub fn keep(&self, text: &str, source: &str) {
        lock(&self.following).keep(text, source);
    }
}

impl Following {
    /// Looks whether something was copied, and says whether to go on.
    fn look(&mut self) -> bool {
        if self.stopped.load(Ordering::Relaxed) {
            return false;
        }
        let count = platform::count();
        let found = self.watch.look(count, || {
            is_kept(count, &self.is_allowed, &mut self.was_allowed)
        });
        self.read(found);
        true
    }

    fn came_to_front(&mut self, app: Option<String>) {
        let count = platform::count();
        let found = self.watch.came_to_front(app, count, || {
            is_kept(count, &self.is_allowed, &mut self.was_allowed)
        });
        self.read(found);
    }

    fn keep(&mut self, text: &str, source: &str) {
        let count = self.watch.seen();
        if is_kept(count, &self.is_allowed, &mut self.was_allowed) {
            self.recorder.keep(count, text, source);
        }
    }

    fn read(&self, found: Option<Found>) {
        if let Some(found) = found {
            self.recorder.read(found);
        }
    }
}

/// Whether the copy that was found, with the count, is to be kept. The record says
/// what becomes of each: that it was found, that it was read (`recorder.rs`), and that
/// it was kept (`keeper.rs`) or why it was not, so that the last line tells where one
/// got lost.
fn is_kept(count: i64, is_allowed: impl Fn() -> bool, before: &mut bool) -> bool {
    let is_allowed = is_allowed_now(is_allowed, before);
    log::info!("found copy {count}");
    if !is_allowed {
        recorder::record_not_kept(count, "macOS does not let Hako read what is copied");
    }
    is_allowed
}

/// Whether what is copied is read now, which is recorded when it was not before,
/// or no longer is.
fn is_allowed_now(is_allowed: impl Fn() -> bool, before: &mut bool) -> bool {
    let now = is_allowed();
    if now != *before {
        log::info!("macOS lets Hako read what is copied from now on: {now}");
        *before = now;
    }
    now
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the history in Hako's data folder. It reads the whole file, which
/// takes a second or two when much was copied, so not on the main thread.
fn open(data_folder: &Path, since: i64) -> Result<History, String> {
    History::open(&data_folder.join(FOLDER), &TeamKeychain::HISTORY, since)
}

/// Records whether macOS lets Hako read what is copied. Called on the main
/// thread.
pub fn record_whether_allowed() {
    log::info!("reading what other apps copied: {:?}", access());
}

/// What macOS lets Hako do with what other apps copied. Called on the main
/// thread.
pub fn access() -> Access {
    platform::access()
}

/// Reads the clipboard once in Hako itself, for macOS to ask the user whether it
/// may: it asks for no other process, and lists Hako in System Settings only
/// from then on. What is read is let go. Returns once the user answered, or
/// never when the app it was copied in hangs, so not on the main thread.
pub fn ask_by_reading() {
    platform::read_any();
}

#[cfg(test)]
mod tests {
    use log::Level;

    use super::*;
    use crate::testing::{Folder, PATIENCE, keep_the_record, recorded_with};

    #[test]
    fn looks_until_nothing_can_be_kept() {
        let stopped = Arc::new(AtomicBool::new(false));
        let mut following = Following {
            stopped: Arc::clone(&stopped),
            watch: Watch::new(platform::count(), None),
            recorder: Recorder::new(recorder::testing::plays, OnTheWay::default(), |_| {}),
            is_allowed: Box::new(|| true),
            was_allowed: true,
        };
        assert!(following.look());
        stopped.store(true, Ordering::Relaxed);
        assert!(!following.look());
    }

    #[test]
    fn records_each_copy_it_finds_and_that_macos_does_not_let_it_read_one() {
        keep_the_record();
        // Counts that no other test has.
        for (count, is_allowed) in [(9201, true), (9202, false), (9203, false)] {
            assert_eq!(is_kept(count, || is_allowed, &mut false), is_allowed);
            let mut lines = vec![(Level::Info, format!("found copy {count}"))];
            if !is_allowed {
                let why = "macOS does not let Hako read what is copied";
                lines.push((Level::Info, format!("did not keep copy {count}: {why}")));
            }
            assert_eq!(recorded_with(&format!("copy {count}")), lines);
        }
    }

    #[test]
    fn keeps_text_of_hako_only_while_it_may_read_what_is_copied() {
        keep_the_record();
        let (send, kept) = std::sync::mpsc::channel();
        let allowed = Arc::new(AtomicBool::new(false));
        let is_allowed = Arc::clone(&allowed);
        let mut following = Following {
            stopped: Arc::default(),
            watch: Watch::new(platform::count(), None),
            recorder: Recorder::new(
                recorder::testing::plays,
                OnTheWay::default(),
                move |copied| send.send(copied.source).unwrap(),
            ),
            is_allowed: Box::new(move || is_allowed.load(Ordering::Relaxed)),
            was_allowed: false,
        };
        // A count that no other test has.
        following.watch.put(9301);
        following.keep("25.4 cm", "not allowed");
        let why = "macOS does not let Hako read what is copied";
        assert_eq!(
            recorded_with("copy 9301"),
            [
                (Level::Info, "found copy 9301".to_owned()),
                (Level::Info, format!("did not keep copy 9301: {why}")),
            ]
        );
        allowed.store(true, Ordering::Relaxed);
        following.keep("25.4 cm", "allowed");
        let source = kept.recv_timeout(PATIENCE).unwrap();
        assert_eq!(source.as_deref(), Some("allowed"));
    }

    // The tests are not signed with Hako's profile, and nor is a build made by
    // hand. It is also all that can be seen of the real keychain here.
    #[test]
    fn makes_nothing_in_a_build_that_may_not_keep_a_key() {
        let folder = Folder::new();

        let error = open(folder.path(), 0).err().expect("it is not opened");

        assert!(error.contains("keychain"), "{error}");
        // `errSecMissingEntitlement`: not the older keychain, which would have
        // taken the key.
        #[cfg(target_os = "macos")]
        assert!(error.contains("-34018"), "{error}");
        assert!(!folder.join(FOLDER).exists());
    }
}
