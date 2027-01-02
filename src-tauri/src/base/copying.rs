//! What Hako puts on the clipboard itself, for any feature. What follows the clipboard is
//! registered in `lib.rs` and hears of it, as it could not tell it from what the user
//! copied in an app.

use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::support::clipboard::{self, Put};
use crate::support::system::on_main_thread;

/// How long a copy that was just made is waited for, before what Hako puts on the
/// clipboard takes its place.
const COPY_WAIT: Duration = Duration::from_secs(1);

/// Waits until what was copied is read, but not longer than it is given.
pub type Wait = Box<dyn FnOnce(Duration) + Send>;

/// Follows the clipboard. Called on the main thread.
pub trait Follower: Send + Sync {
    /// Hako put something on the clipboard, which left it at `count`. Called before
    /// Hako does anything else, and also when not all of it got there.
    fn put(&self, app: &AppHandle, count: i64);

    /// All of it got there, and it is `text` that is not from the clipboard history.
    fn copied(&self, app: &AppHandle, text: &str);

    /// Whether what is copied from now on is for Hako, and not by the user.
    #[cfg(feature = "claude-code")]
    fn rest(&self, app: &AppHandle, rests: bool);

    /// Finds a copy that was just made in an app, and gives what waits until it is read.
    fn look(&self, app: &AppHandle) -> Option<Wait>;
}

pub struct State(Box<dyn Follower>);

impl State {
    pub fn new(follower: impl Follower + 'static) -> State {
        State(Box::new(follower))
    }
}

/// Copies text of a window of Hako, and says whether it did. Called on the main thread.
#[cfg(feature = "claude-code")]
pub fn copy(app: &AppHandle, text: &str) -> bool {
    let content = clipboard::message::Content::text(text);
    put(app, &Put::Contents(vec![content]), Some(text))
}

/// Waits for a copy that was just made in an app, which is lost once Hako puts something
/// on the clipboard. Gives nothing when Hako is quitting. Not on the main thread.
pub fn wait_for_copies(app: &AppHandle) -> Option<()> {
    let handle = app.clone();
    let wait = on_main_thread(app, move || {
        let follower = &handle.state::<State>().inner().0;
        follower.look(&handle)
    })?;
    if let Some(wait) = wait {
        wait(COPY_WAIT);
    }
    Some(())
}

/// Has what is copied from now on be for Hako alone, until this is dropped. What Hako puts
/// back after that is to come through [`put`] before.
#[cfg(feature = "claude-code")]
pub struct ForHako(AppHandle);

#[cfg(feature = "claude-code")]
impl ForHako {
    /// Gives nothing when Hako is quitting. Not on the main thread.
    pub fn begin(app: &AppHandle) -> Option<ForHako> {
        let handle = app.clone();
        on_main_thread(app, move || {
            handle.state::<State>().inner().0.rest(&handle, true);
        })?;
        Some(ForHako(app.clone()))
    }
}

#[cfg(feature = "claude-code")]
impl Drop for ForHako {
    fn drop(&mut self) {
        let handle = self.0.clone();
        on_main_thread(&self.0, move || {
            handle.state::<State>().inner().0.rest(&handle, false);
        });
    }
}

/// Puts it on the clipboard, and says whether it is all there. `new` is its text when it
/// is not from the clipboard history. Called on the main thread.
pub fn put(app: &AppHandle, what: &Put, new: Option<&str>) -> bool {
    let follower = &app.state::<State>().inner().0;
    let is_put = clipboard::put(what, |count| follower.put(app, count));
    if let (true, Some(new)) = (is_put, new) {
        follower.copied(app, new);
    }
    is_put
}
