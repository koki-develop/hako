//! A thread that waits for what macOS tells it, until another has it look up.

use block2::RcBlock;
use objc2_core_foundation::{CFRetained, CFRunLoop, kCFRunLoopDefaultMode};

/// The run loop of a thread, for another.
pub struct Waiting(CFRetained<CFRunLoop>);

// SAFETY: what another thread does with it is what Core Foundation allows from any: to
// add a block to it, and to wake it.
unsafe impl Send for Waiting {}
// SAFETY: as above.
unsafe impl Sync for Waiting {}

impl Waiting {
    /// This thread, as it will wait.
    pub fn this() -> Option<Waiting> {
        CFRunLoop::current().map(Waiting)
    }

    /// Has it look up, now or as soon as it waits.
    pub fn look_up(&self) {
        // Stopping a run loop that is not running yet does nothing. What is to run in it
        // waits for it.
        let stop = RcBlock::new(|| {
            if let Some(this) = CFRunLoop::current() {
                this.stop();
            }
        });
        // SAFETY: the mode is a constant of Core Foundation, and the block holds nothing.
        unsafe {
            self.0
                .perform_block(kCFRunLoopDefaultMode.map(|mode| mode.as_ref()), Some(&stop));
        };
        self.0.wake_up();
    }
}
