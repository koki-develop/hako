//! Counts the changes to the history that are on their way to its file, for what
//! waits until all of them are in it. No Tauri types.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Default)]
pub struct OnTheWay(Arc<AtomicUsize>);

/// A change that is counted until this is dropped, wherever that happens.
pub struct Counted(OnTheWay);

impl OnTheWay {
    pub fn count(&self) -> Counted {
        self.0.fetch_add(1, Ordering::Relaxed);
        Counted(self.clone())
    }

    pub fn is_any(&self) -> bool {
        self.0.load(Ordering::Relaxed) > 0
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Ordering::Relaxed);
    }
}
