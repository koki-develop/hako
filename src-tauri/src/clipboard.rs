//! Following what the user copies in any app, for the clipboard history.
//!
//! Hako itself looks only at how often the clipboard changed (`watch.rs`), and a
//! process of its own reads each copy (`read.rs`, started by `recorder.rs`).
//! Nothing starts it yet: the history begins once there is a window to see it
//! in and remove from.

mod message;
mod platform;
mod read;
mod recorder;
mod watch;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

pub use read::read_if_asked;

use recorder::{Copied, Recorder};
use watch::{Access, Watch};

/// How often Hako looks whether something was copied.
const INTERVAL: Duration = Duration::from_millis(500);

/// Following what is copied, from when it was made.
#[expect(dead_code, reason = "the clipboard history is to start it")]
pub struct Clipboard(Arc<Mutex<Following>>);

struct Following {
    watch: Watch,
    recorder: Recorder,
    access: Access,
}

#[expect(dead_code, reason = "the clipboard history is to start it")]
impl Clipboard {
    /// Hands `keep` each copy made from now on, on a thread of its own. Called
    /// on the main thread.
    pub fn follow(keep: impl FnMut(Copied) + Send + 'static) -> std::io::Result<Clipboard> {
        let executable = std::env::current_exe()?;
        let recorder = Recorder::new(
            move |count| recorder::this_executable(&executable, count),
            keep,
        );
        let following = Arc::new(Mutex::new(Following {
            watch: Watch::new(platform::count(), platform::in_front()),
            recorder,
            access: platform::access(),
        }));
        let (looked, came) = (Arc::clone(&following), Arc::clone(&following));
        platform::follow(
            INTERVAL,
            move || lock(&looked).look(),
            move |app| {
                let mut following = lock(&came);
                following.look();
                following.watch.came_to_front(app);
            },
        );
        Ok(Clipboard(following))
    }

    /// Hako put something on the clipboard itself, which left it at `count`.
    /// Called on the main thread, before it does anything else.
    pub fn put(&self, count: i64) {
        lock(&self.0).watch.put(count);
    }
}

impl Following {
    fn look(&mut self) {
        let known = &mut self.access;
        let found = self.watch.look(platform::count(), || {
            let access = platform::access();
            if access != *known {
                record_access(access);
                *known = access;
            }
            access
        });
        if let Some(found) = found {
            self.recorder.read(found);
        }
    }
}

fn lock(following: &Mutex<Following>) -> MutexGuard<'_, Following> {
    following.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Records whether macOS lets Hako read what is copied. Called on the main
/// thread.
pub fn record_whether_allowed() {
    record_access(platform::access());
}

fn record_access(access: Access) {
    log::info!("reading what other apps copied: {access:?}");
}
