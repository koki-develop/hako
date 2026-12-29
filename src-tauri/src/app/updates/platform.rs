//! What only macOS can do for updates: what tells whether Hako is in use and can
//! be replaced.

use std::path::Path;
use std::time::Duration;

/// How long the user has not touched the keyboard, the mouse or the trackpad,
/// whichever app is in front. It needs no permission: it says when, not what.
#[cfg(target_os = "macos")]
pub fn untouched() -> Duration {
    use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};

    // `kCGAnyInputEventType`, which is a macro.
    const ANY_INPUT: CGEventType = CGEventType(!0);

    let seconds = CGEventSource::seconds_since_last_event_type(
        CGEventSourceStateID::CombinedSessionState,
        ANY_INPUT,
    );
    Duration::try_from_secs_f64(seconds).unwrap_or_default()
}

/// Whether the display is on and shows the desktop of the user: not the lock
/// screen, nor the desktop of another user.
#[cfg(target_os = "macos")]
pub fn is_desktop_on_screen() -> bool {
    use objc2_core_foundation::{CFBoolean, CFString, CFType};
    use objc2_core_graphics::{CGDisplayIsAsleep, CGMainDisplayID, CGSessionCopyCurrentDictionary};

    if CGDisplayIsAsleep(CGMainDisplayID()) {
        return false;
    }
    let Some(session) = CGSessionCopyCurrentDictionary() else {
        return false;
    };
    // SAFETY: the keys of this dictionary are strings (CGSession.h).
    let session = unsafe { session.cast_unchecked::<CFString, CFType>() };
    let is = |key: &'static str| {
        session
            .get(&CFString::from_static_str(key))
            .and_then(|value| value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
            .unwrap_or(false)
    };
    // The first is `kCGSessionOnConsoleKey`, a macro. The second is there only
    // while the screen is locked.
    is("kCGSSessionOnConsoleKey") && !is("CGSSessionScreenIsLocked")
}

/// Whether this user can write to the file or folder.
#[cfg(target_os = "macos")]
pub fn can_write(path: &Path) -> bool {
    use objc2_foundation::{NSFileManager, NSString};

    // A thread of Hako's own has no pool for the objects macOS hands back.
    objc2::rc::autoreleasepool(|_| {
        path.to_str().is_some_and(|path| {
            NSFileManager::defaultManager().isWritableFileAtPath(&NSString::from_str(path))
        })
    })
}

// A Hako on Linux runs from no app, so it finds nothing to update to.

#[cfg(not(target_os = "macos"))]
pub fn untouched() -> Duration {
    Duration::ZERO
}

#[cfg(not(target_os = "macos"))]
pub fn is_desktop_on_screen() -> bool {
    true
}

#[cfg(not(target_os = "macos"))]
pub fn can_write(_path: &Path) -> bool {
    false
}
