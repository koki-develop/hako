//! What several parts of Hako ask of macOS itself: which version it is, to
//! open an address or show a file, which windows there are, what an app says of its own,
//! to hear what it tells of, a turn on the main thread, and to end a process that takes too
//! long.

mod platform;

use std::sync::mpsc;
use std::time::Duration;

use tauri::AppHandle;

#[cfg(target_os = "macos")]
pub use platform::hearing::Hearing;
#[cfg(feature = "claude-code")]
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

/// The address with only characters that one can have. macOS makes one of any other text by
/// itself, and then escapes what was escaped before it as well: a `|` in an address to sign
/// in with had its `%3A` go to the browser as `%253A`.
#[cfg(any(test, target_os = "macos"))]
fn escaped(address: &str) -> String {
    use std::fmt::Write;

    // Those of an IPv6 address stay.
    let start = address.find("://").map_or(0, |at| at + 3);
    let host = address[start..]
        .find(['/', '?', '#'])
        .map_or(address.len(), |at| start + at);
    let mut escaped = String::with_capacity(address.len());
    let mut has_fragment = false;
    for (at, byte) in address.bytes().enumerate() {
        let is_fine = match byte {
            b'%' => (address.as_bytes().get(at + 1..at + 3))
                .is_some_and(|code| code.iter().all(u8::is_ascii_hexdigit)),
            b'#' => !std::mem::replace(&mut has_fragment, true),
            b'[' | b']' => at < host,
            _ => byte.is_ascii_graphic() && !br#""<>\^`{|}"#.contains(&byte),
        };
        if is_fine {
            escaped.push(char::from(byte));
        } else {
            let _ = write!(escaped, "%{byte:02X}");
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn escapes_what_an_address_cannot_have_and_nothing_twice() {
        for (address, expected) in [
            (
                "https://a.com/b?scope=c|d&to=https%3A%2F%2Fc.com#e",
                "https://a.com/b?scope=c%7Cd&to=https%3A%2F%2Fc.com#e",
            ),
            (
                "http://[::1]:80/a[0]?b[]=1",
                "http://[::1]:80/a%5B0%5D?b%5B%5D=1",
            ),
            ("https://a.com/%zz%4#a#b", "https://a.com/%25zz%254#a%23b"),
            ("https://a.com/あ b", "https://a.com/%E3%81%82%20b"),
            (
                "x-apple.systempreferences:com.apple.a?Privacy_B",
                "x-apple.systempreferences:com.apple.a?Privacy_B",
            ),
        ] {
            assert_eq!(escaped(address), expected);
        }
    }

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
