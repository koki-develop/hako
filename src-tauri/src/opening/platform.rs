//! What only macOS can do to open something: launching an app, and opening an
//! address.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;
    use std::sync::Mutex;

    use block2::RcBlock;
    use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
    use objc2_foundation::{NSError, NSString, NSURL};

    /// What AppKit calls with the app that opened something, or why none did.
    type Handler = RcBlock<dyn Fn(*mut NSRunningApplication, *mut NSError)>;

    /// Launches the app at `path` as an app, and hands `done` what macOS
    /// says of it once the launch is over. An app is never opened as a
    /// location (`openURL`, which `clippy.toml` forbids): macOS takes that for
    /// Hako changing the app, which App Management stops and tells the user
    /// about.
    ///
    /// It is the app there, and not another one that runs with its identifier, as
    /// Xcode and its beta have, which macOS would bring to the front in its place.
    pub fn open_app(path: &Path, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let configuration = NSWorkspaceOpenConfiguration::configuration();
        configuration.setAllowsRunningApplicationSubstitution(false);
        NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
            &url,
            &configuration,
            Some(&handler(path.display().to_string(), done)),
        );
    }

    /// Opens an address in the app that opens such addresses, and hands `done`
    /// what macOS says of it once it is over.
    #[expect(
        clippy::disallowed_methods,
        reason = "an address of System Settings is no app that Hako would seem to change"
    )]
    pub fn open_address(address: &str, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        let Some(url) = NSURL::URLWithString(&NSString::from_str(address)) else {
            return done(Err(format!("{address} is not an address")));
        };
        NSWorkspace::sharedWorkspace().openURL_configuration_completionHandler(
            &url,
            &NSWorkspaceOpenConfiguration::configuration(),
            Some(&handler(address.to_owned(), done)),
        );
    }

    /// Hands `done` how opening `shown` ended. AppKit calls the handler once, on a
    /// queue of its own, which is why `done` has to be Send. It is taken out on
    /// that call.
    fn handler(shown: String, done: impl FnOnce(Result<(), String>) + Send + 'static) -> Handler {
        let done = Mutex::new(Some(done));
        RcBlock::new(
            move |opened: *mut NSRunningApplication, error: *mut NSError| {
                // SAFETY: AppKit passes null or an error that lives through
                // the call.
                let result = match unsafe { error.as_ref() } {
                    Some(error) => Err(format!(
                        "macOS could not open {shown}: {} ({} {})",
                        one_line(&error.localizedDescription().to_string()),
                        error.domain(),
                        error.code()
                    )),
                    None if opened.is_null() => Err(format!("macOS could not open {shown}")),
                    None => Ok(()),
                };
                if let Some(done) = done.lock().ok().and_then(|mut done| done.take()) {
                    done(result);
                }
            },
        )
    }

    /// The words of `text` on one line, as a line of the record holds them.
    fn one_line(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// Linux builds are for checking and testing the code, and open nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    pub fn open_app(path: &Path, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        open_address(&path.to_string_lossy(), done);
    }

    pub fn open_address(address: &str, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        done(Err(format!("opening {address} works on macOS only")));
    }
}

pub use imp::{open_address, open_app};

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::icon::with_pool;
    use crate::testing::{Folder, make_app};

    /// How long a test waits for macOS.
    const WAIT: Duration = Duration::from_secs(30);

    /// What macOS says of opening `path`.
    fn opened(path: &Path) -> Result<(), String> {
        let (done, said) = mpsc::channel();
        with_pool(|| {
            open_app(path, move |result| {
                let _ = done.send(result);
            });
        });
        said.recv_timeout(WAIT)
            .expect("macOS says whether it opened")
    }

    #[test]
    fn opens_an_app() {
        let folder = Folder::new();
        let ran = folder.join("ran");
        let app = folder.join("Marks.app");
        make_app(&app, &format!("#!/bin/sh\ntouch '{}'\n", ran.display()));

        assert_eq!(opened(&app), Err("broken on purpose".into()));
        let asked = Instant::now();
        while !ran.exists() {
            assert!(asked.elapsed() < WAIT, "the app did not run");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn says_why_an_app_that_is_gone_could_not_be_opened() {
        let folder = Folder::new();
        let gone = folder.join("Gone.app");

        let error = opened(&gone).expect_err("no app to open");

        assert!(
            error.starts_with(&format!("macOS could not open {}", gone.display())),
            "{error}"
        );
        assert!(!error.contains('\n'), "{error}");
    }

    #[test]
    fn says_why_an_address_no_app_opens_could_not_be_opened() {
        let (done, said) = mpsc::channel();
        with_pool(|| {
            open_address("hako-no-such-scheme:sound", move |result| {
                let _ = done.send(result);
            });
        });

        let error = said
            .recv_timeout(WAIT)
            .expect("macOS says whether it opened")
            .expect_err("no app opens it");
        assert!(
            error.starts_with("macOS could not open hako-no-such-scheme:sound"),
            "{error}"
        );
    }
}
