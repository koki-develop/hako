//! Bringing windows to the front one after the other, on a thread of its own, as the app
//! of a window is asked and can take long.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};

use super::flow::Switch;
use super::order::Id;
use super::platform;

/// Works until it is dropped.
pub struct Worker {
    switches: Sender<(u64, Switch)>,
    /// The number of the switch the user asked for last.
    last: Arc<AtomicU64>,
}

impl Worker {
    /// `done` is told of each switch once it is over, on the thread, and whether the
    /// window came.
    pub fn start(done: impl Fn(Id, bool) + Send + 'static) -> Worker {
        let (switches, asked) = channel::<(u64, Switch)>();
        let last = Arc::new(AtomicU64::new(0));
        let newest = Arc::clone(&last);
        std::thread::spawn(move || {
            for (number, Switch { window, from }) in asked {
                let goes_on = || newest.load(Ordering::Relaxed) == number;
                let brought = platform::bring(&window, from, goes_on);
                // One the user went on from is no failure.
                if let Err(error) = brought
                    && goes_on()
                {
                    log::error!("failed to bring a window to the front: {error}");
                }
                done(window.id, brought.is_ok());
            }
        });
        Worker { switches, last }
    }

    /// What is left of the one before is not done any more.
    pub fn bring(&self, switch: Switch) {
        let number = self.go_on();
        self.switches
            .send((number, switch))
            .expect("the thread works until this is dropped");
    }

    /// The user goes to a window without the worker: what is left of the switch before is
    /// not done any more. Gives the number of the new one.
    pub fn go_on(&self) -> u64 {
        self.last.fetch_add(1, Ordering::Relaxed) + 1
    }
}
