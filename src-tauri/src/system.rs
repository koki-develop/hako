//! What several parts of Hako ask of macOS itself: which version it is, to
//! open an address or show a file, which windows there are, what an app says of its own,
//! a turn on the main thread, and to end a process that takes too long.

mod platform;

use std::sync::mpsc;
use std::time::Duration;

use tauri::AppHandle;

#[cfg(feature = "bots")]
pub use platform::open_file;
#[cfg(target_os = "macos")]
pub use platform::{Described, accessibility, described, frame, listed, number};
pub use platform::{open_address, show_in_finder, version};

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

/// Has the system end this process that long from now, whatever it waits for by
/// then: a thread of its own could not end one that hangs in macOS cleanly.
pub fn end_this_process_after(limit: Duration) {
    let seconds = libc::c_uint::try_from(limit.as_secs()).unwrap_or(libc::c_uint::MAX);
    // SAFETY: the set is emptied before it is used, and nothing here handles
    // the signal, which ends the process.
    unsafe {
        // The process has what the thread that started it blocks, and the ones
        // macOS runs queued work on block this too.
        let mut signal = std::mem::zeroed();
        libc::sigemptyset(&mut signal);
        libc::sigaddset(&mut signal, libc::SIGALRM);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &signal, std::ptr::null_mut());
        libc::alarm(seconds);
    }
}

/// How long this thread has been at work: not the time in which others had the processor.
pub fn used_by_this_thread() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: it only writes to `time`, which is there until it is done.
    let result = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };
    assert_eq!(result, 0, "every thread has a time of its own");
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    // A Mac with an M1 once said a fortieth of it.
    #[test]
    fn knows_how_long_a_thread_was_at_work() {
        let before = used_by_this_thread();
        std::thread::sleep(Duration::from_millis(50));
        assert!(used_by_this_thread() - before < Duration::from_millis(20));

        let started = Instant::now();
        let before = used_by_this_thread();
        while used_by_this_thread() - before < Duration::from_millis(50) {}
        let took = started.elapsed();
        assert!(took > Duration::from_millis(45), "{took:?}");
        assert!(took < Duration::from_secs(1), "{took:?}");
    }
}
