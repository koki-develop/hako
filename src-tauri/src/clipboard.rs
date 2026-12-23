//! Following what the user copies in any app, for the clipboard history.
//!
//! Hako itself looks only at how often the clipboard changed (`watch.rs`), and a
//! process of its own reads each copy (`read.rs`, started by `recorder.rs`).
//! What was read is written in the history (`history.rs`) by `keeper.rs`, and
//! images are made smaller for the list after that (`convert.rs`). Of a file
//! it is kept where it is, and what `files.rs` finds it with once it was moved.
//! Nothing starts it yet: the history begins once there is a window to see it
//! in and remove from, which `screen.rs` is for.

mod convert;
mod files;
mod history;
mod image;
mod keeper;
mod kind;
mod message;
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
use recorder::{Recorder, Unread};
use watch::{Found, Watch};

use crate::permissions::Permission;

/// What the history cannot be used without.
const NEEDED: [Permission; 2] = [Permission::ControlApps, Permission::ReadClipboard];

/// How often Hako looks whether something was copied.
const INTERVAL: Duration = Duration::from_millis(500);

/// The name of the folder of the history in Hako's data folder.
const FOLDER: &str = "clipboard";

/// Following what is copied, from when it was made.
pub struct Clipboard(Arc<Mutex<Following>>);

struct Following {
    /// Set once nothing can be kept any more.
    stopped: Arc<AtomicBool>,
    watch: Watch,
    recorder: Recorder,
    access: Access,
}

#[expect(dead_code, reason = "the clipboard history is to start it")]
impl Clipboard {
    /// Keeps each copy made from now on in the history that `open` opens, on a
    /// thread of its own, and tells `converted` the number of each clip that has
    /// a new smaller image. Called on the main thread.
    pub fn follow(
        open: impl FnOnce() -> Result<Arc<History>, String> + Send + 'static,
        converted: impl Fn(i64) + Send + 'static,
    ) -> std::io::Result<Clipboard> {
        let executable = std::env::current_exe()?;
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = {
            let stopped = Arc::clone(&stopped);
            move || stopped.store(true, Ordering::Relaxed)
        };
        let recorder = Recorder::new(
            {
                let executable = executable.clone();
                move |count| recorder::this_executable(&executable, count)
            },
            keeper::keep_in(
                open,
                move || convert::this_executable(&executable),
                converted,
                stop,
            ),
        );
        let following = Arc::new(Mutex::new(Following {
            stopped,
            watch: Watch::new(platform::count(), platform::in_front()),
            recorder,
            access: platform::access(),
        }));
        let (looked, came) = (Arc::clone(&following), Arc::clone(&following));
        platform::follow(
            INTERVAL,
            move || lock(&looked).look(),
            move |app| lock(&came).came_to_front(app),
        );
        Ok(Clipboard(following))
    }

    /// Finds a copy that was just made, before Hako puts something in its place,
    /// and gives what tells when it is read. Called on the main thread.
    pub fn look(&self) -> Arc<Unread> {
        let mut following = lock(&self.0);
        following.look();
        following.recorder.unread()
    }

    /// Hako put something on the clipboard itself, which left it at `count`.
    /// Called on the main thread, before it does anything else.
    pub fn put(&self, count: i64) {
        lock(&self.0).watch.put(count);
    }

    /// The same with text that is not from the history. It gets there like a copy
    /// made in the app `source`, which is Hako.
    pub fn put_text(&self, count: i64, text: &str, source: &str) {
        lock(&self.0).put_text(count, text, source);
    }
}

impl Following {
    /// Looks whether something was copied, and says whether to go on.
    fn look(&mut self) -> bool {
        if self.stopped.load(Ordering::Relaxed) {
            return false;
        }
        let found = self
            .watch
            .look(platform::count(), || access_now(&mut self.access));
        self.read(found);
        true
    }

    fn came_to_front(&mut self, app: Option<String>) {
        let found = self
            .watch
            .came_to_front(app, platform::count(), || access_now(&mut self.access));
        self.read(found);
    }

    fn put_text(&mut self, count: i64, text: &str, source: &str) {
        self.watch.put(count);
        if access_now(&mut self.access).lets_read() {
            self.recorder.keep(text, source);
        }
    }

    fn read(&self, found: Option<Found>) {
        if let Some(found) = found {
            self.recorder.read(found);
        }
    }
}

/// What macOS says now, which is recorded when it is not what it said before.
fn access_now(before: &mut Access) -> Access {
    let access = platform::access();
    if access != *before {
        record_access(access);
        *before = access;
    }
    access
}

fn lock(following: &Mutex<Following>) -> MutexGuard<'_, Following> {
    following.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the history in Hako's data folder. It reads the whole file, which
/// takes a second or two when much was copied, so not on the main thread.
pub fn open(data_folder: &Path, now: i64) -> Result<History, String> {
    History::open(&data_folder.join(FOLDER), &TeamKeychain::HISTORY, now)
}

/// Records whether macOS lets Hako read what is copied. Called on the main
/// thread.
pub fn record_whether_allowed() {
    record_access(access());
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

fn record_access(access: Access) {
    log::info!("reading what other apps copied: {access:?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn looks_until_nothing_can_be_kept() {
        let stopped = Arc::new(AtomicBool::new(false));
        let mut following = Following {
            stopped: Arc::clone(&stopped),
            watch: Watch::new(platform::count(), None),
            recorder: Recorder::new(recorder::testing::plays, |_| {}),
            access: Access::NoSetting,
        };
        assert!(following.look());
        stopped.store(true, Ordering::Relaxed);
        assert!(!following.look());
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
