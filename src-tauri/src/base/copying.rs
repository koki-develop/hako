//! What Hako puts on the clipboard itself, for any feature. What follows the clipboard is
//! registered in `lib.rs` and hears of it, as it could not tell it from what the user
//! copied in an app.

use tauri::{AppHandle, Manager};

use crate::support::clipboard::{self, Put};

/// Follows the clipboard. Called on the main thread.
pub trait Follower: Send + Sync {
    /// Hako put something on the clipboard, which left it at `count`. Called before
    /// Hako does anything else, and also when not all of it got there.
    fn put(&self, app: &AppHandle, count: i64);

    /// All of it got there, and it is `text` that is not from the clipboard history.
    fn copied(&self, app: &AppHandle, text: &str);
}

pub struct State(Box<dyn Follower>);

impl State {
    pub fn new(follower: impl Follower + 'static) -> State {
        State(Box::new(follower))
    }
}

/// Copies text of a window of Hako, and says whether it did. Called on the main thread.
#[cfg(feature = "bots")]
pub fn copy(app: &AppHandle, text: &str) -> bool {
    let content = clipboard::message::Content::text(text);
    put(app, &Put::Contents(vec![content]), Some(text))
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
