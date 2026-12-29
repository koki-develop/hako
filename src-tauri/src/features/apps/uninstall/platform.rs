//! What only macOS can do to uninstall an app: have the Finder move files to the Trash,
//! find a file that comes with Hako, stop what launchd started, and tell a disk that cannot be written to, or a process
//! that is gone.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CString;
    use std::mem::MaybeUninit;
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::Duration;

    use objc2_core_services::{
        errAEEventNotPermitted, kAECoreSuite, kAEDelete, kAnyTransactionID, kAutoGenerateReturnID,
        keyDirectObject, keyErrorNumber,
    };
    use objc2_foundation::{
        NSAppleEventDescriptor, NSAppleEventSendOptions, NSBundle, NSString, NSURL,
    };

    use super::super::removing::Refusal;
    use crate::support::icon::with_pool;

    const FINDER: &str = "com.apple.finder";

    /// How long the Finder gets, in seconds: a day, as it answers once the user has typed
    /// the password of the Mac, or not. There is no constant for no end that Apple still
    /// has apps use.
    const PATIENCE: f64 = 24.0 * 60.0 * 60.0;

    /// What the Finder answers when the user cancels (`userCanceledErr`).
    const CANCELLED: i32 = -128;

    /// What macOS answers when the user does not let Hako control the Finder.
    const DENIED: i32 = errAEEventNotPermitted;

    /// What macOS answers when the Finder does not run (`procNotFound`). It starts the
    /// Finder again by itself after it was quit.
    const NOT_RUNNING: i32 = -600;

    /// How often, and how long apart, the Finder is looked for when it does not run.
    const TRIES: usize = 20;
    const BETWEEN_TRIES: Duration = Duration::from_millis(500);

    /// Asks the Finder to move `places` to the Trash, all or none, and waits for it. The
    /// Finder can move apps that belong to root, as those of the App Store do, by asking
    /// the user for the password: Hako itself cannot. Not called on the main thread.
    pub fn trash(places: &[PathBuf]) -> Result<(), Refusal> {
        let mut answer = ask_finder(places);
        for _ in 1..TRIES {
            if answer != Err(NOT_RUNNING) {
                break;
            }
            std::thread::sleep(BETWEEN_TRIES);
            answer = ask_finder(places);
        }
        answer.map_err(refusal)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "it is sent with DontAnnotate, so that only the places go along"
    )]
    fn ask_finder(places: &[PathBuf]) -> Result<(), i32> {
        with_pool(|| {
            let files = NSAppleEventDescriptor::listDescriptor();
            for place in places {
                let url = NSURL::fileURLWithPath(&NSString::from_str(&place.to_string_lossy()));
                // At 0, it goes to the end.
                files.insertDescriptor_atIndex(
                    &NSAppleEventDescriptor::descriptorWithFileURL(&url),
                    0,
                );
            }
            let finder = NSString::from_str(FINDER);
            let event = NSAppleEventDescriptor::appleEventWithEventClass_eventID_targetDescriptor_returnID_transactionID(
                kAECoreSuite,
                kAEDelete,
                Some(&NSAppleEventDescriptor::descriptorWithBundleIdentifier(&finder)),
                kAutoGenerateReturnID as i16,
                kAnyTransactionID,
            );
            event.setParamDescriptor_forKeyword(&files, keyDirectObject);
            // The Finder comes to the front to ask, as with AppleScript. Without
            // DontAnnotate, macOS gives it access to write to the places too, which it
            // does not need: App Management stops that for an app, and tells the user
            // that Hako tried to change it.
            let options = NSAppleEventSendOptions::WaitForReply
                | NSAppleEventSendOptions::CanInteract
                | NSAppleEventSendOptions::CanSwitchLayer
                | NSAppleEventSendOptions::DontAnnotate;
            let reply = event
                .sendEventWithOptions_timeout_error(options, PATIENCE)
                .map_err(|error| error.code() as i32)?;
            // What the Finder could not do is in its answer.
            match reply.paramDescriptorForKeyword(keyErrorNumber) {
                Some(error) if error.int32Value() != 0 => Err(error.int32Value()),
                _ => Ok(()),
            }
        })
    }

    fn refusal(code: i32) -> Refusal {
        match code {
            CANCELLED => Refusal::Cancelled,
            DENIED => Refusal::Failed("the user does not let Hako control the Finder".to_owned()),
            _ => Refusal::Failed(format!("the Finder answered {code}")),
        }
    }

    /// Where the file `name` that comes with Hako is. Tauri does not tell for a Hako that
    /// was started through a link.
    pub fn resource(name: &str) -> Option<PathBuf> {
        with_pool(|| {
            let folder = NSBundle::mainBundle().resourcePath()?;
            Some(Path::new(&folder.to_string()).join(name))
        })
    }

    /// Has launchd forget what the files at `agents` have it start, and stop it.
    pub fn unload(agents: &[PathBuf]) {
        // SAFETY: it takes nothing and always succeeds.
        let user = unsafe { libc::getuid() };
        for agent in agents {
            let done = Command::new("/bin/launchctl")
                .arg("bootout")
                .arg(format!("gui/{user}"))
                .arg(agent)
                .output();
            let shown = agent.display();
            match done {
                Ok(output) if output.status.success() => log::info!("stopped {shown}"),
                // One that was not loaded is no failure.
                Ok(output) => log::info!(
                    "launchctl did not stop {shown}: {} {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
                Err(error) => log::error!("failed to ask launchctl to stop {shown}: {error}"),
            }
        }
    }

    pub fn is_read_only(place: &Path) -> bool {
        let Ok(path) = CString::new(place.as_os_str().as_bytes()) else {
            return false;
        };
        let mut disk = MaybeUninit::<libc::statfs>::uninit();
        // SAFETY: the path ends in a zero, and statfs fills in all of `disk` when it
        // returns 0, which is asked before it is read.
        unsafe {
            libc::statfs(path.as_ptr(), disk.as_mut_ptr()) == 0
                && disk.assume_init().f_flags & libc::MNT_RDONLY as u32 != 0
        }
    }
}

/// Linux builds are for checking and testing the code, so they remove nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::{Path, PathBuf};

    use super::super::removing::Refusal;

    pub fn trash(_places: &[PathBuf]) -> Result<(), Refusal> {
        Err(Refusal::Failed("there is no Finder".to_owned()))
    }

    pub fn resource(_name: &str) -> Option<PathBuf> {
        None
    }

    pub fn unload(_agents: &[PathBuf]) {}

    pub fn is_read_only(_place: &Path) -> bool {
        false
    }
}

pub use imp::{is_read_only, resource, trash, unload};

/// Whether `process` still runs. It is asked by its number: what AppKit says of an app
/// is brought up to date only between two turns of the loop of the main thread.
pub fn runs(process: i32) -> bool {
    // SAFETY: signal 0 sends nothing and only tells whether there is such a process.
    let sent = unsafe { libc::kill(process, 0) };
    sent == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_whether_a_process_runs() {
        let mut process = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let id = process.id() as i32;
        assert!(runs(id));
        // One of another user.
        assert!(runs(1));

        process.kill().unwrap();
        process.wait().unwrap();
        assert!(!runs(id));
    }
}
