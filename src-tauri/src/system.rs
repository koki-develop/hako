//! What several parts of Hako ask of macOS itself: which version it is, to
//! open an address, which windows there are, and a turn on the main thread.

mod platform;

use std::sync::mpsc;

use tauri::AppHandle;

#[cfg(target_os = "macos")]
pub use platform::listed;
pub use platform::{open_address, version};

/// Does `work` on the main thread and waits for it, or gives nothing when Hako is
/// quitting. Called on another thread, which holds nothing the main one waits for.
pub fn on_main_thread<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tell, told) = mpsc::channel();
    let asked = app.run_on_main_thread(move || {
        // The one who asked waits for it.
        let _ = tell.send(work());
    });
    if let Err(error) = asked {
        log::error!("failed to go on on the main thread: {error}");
        return None;
    }
    told.recv().ok()
}

/// A version of macOS, without the number of what only fixes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
}

impl Version {
    pub const fn new(major: u64, minor: u64) -> Self {
        Self { major, minor }
    }
}
