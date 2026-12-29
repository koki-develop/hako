//! What the tests of the apps share.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::catalog::App;
use crate::base::icons::{Changed, Icons};
use crate::base::items::Item;

/// Icons macOS gives no picture for.
pub fn no_icons() -> Arc<Icons> {
    Arc::new(Icons::new(|_, _| None))
}

/// An app named as its file is, whose folder and Info.plist last changed
/// `seconds` after 1970, and its item, in the look Hako starts in.
pub fn app(path: &str, seconds: u64) -> (App, Item) {
    app_in(path, seconds, 0)
}

/// The same, in the look numbered `look`.
pub fn app_in(path: &str, seconds: u64, look: u64) -> (App, Item) {
    let name = Path::new(path).file_stem().unwrap().to_string_lossy();
    App::new(path.into(), &name, &[], changed_at(seconds), look)
}

pub fn changed_at(seconds: u64) -> Changed {
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    Changed {
        folder: time,
        info_plist: time,
    }
}
