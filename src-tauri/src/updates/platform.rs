//! What only macOS can do for updates: a dialog, and what tells whether Hako is
//! in use and can be replaced. The dialog is one macOS shows on its own
//! (`CFUserNotification`) and not a window of Hako, so it does not bring Hako to
//! the front, and the launcher can be shown and typed in meanwhile.

use std::path::Path;
use std::time::Duration;

/// A dialog with one or two buttons.
#[derive(Debug)]
pub struct Dialog {
    pub title: String,
    pub message: String,
    /// The default button.
    pub accept: &'static str,
    pub decline: Option<&'static str>,
}

#[derive(Debug, PartialEq)]
pub enum Choice {
    Accept,
    Decline,
}

/// Shows the dialog and waits for a button. A dialog that could not be shown
/// counts as declined.
#[cfg(target_os = "macos")]
pub fn show(dialog: &Dialog) -> Choice {
    use objc2_core_foundation::{CFOptionFlags, CFString, CFURL, CFUserNotification};

    // `kCFUserNotificationPlainAlertLevel`: no caution or stop sign.
    const PLAIN: CFOptionFlags = 3;
    // The lowest two bits say which button: `kCFUserNotificationDefaultResponse`.
    const BUTTON: CFOptionFlags = 0b11;
    const ACCEPTED: CFOptionFlags = 0;

    let icon = super::bundle()
        .ok()
        .and_then(|bundle| CFURL::from_file_path(bundle.join("Contents/Resources/icon.icns")));
    let title = CFString::from_str(&dialog.title);
    let message = CFString::from_str(&dialog.message);
    let accept = CFString::from_str(dialog.accept);
    let decline = dialog.decline.map(CFString::from_str);
    let mut response = 0;
    // SAFETY: every argument but the header may be null
    // (CFUserNotification.h), the strings and the URL live until the call
    // returns, and `response` is written before it does. It may be called on
    // any thread.
    let status = unsafe {
        CFUserNotification::display_alert(
            0.0,
            PLAIN,
            icon.as_deref(),
            None,
            None,
            Some(&title),
            Some(&message),
            Some(&accept),
            decline.as_deref(),
            None,
            &mut response,
        )
    };
    if status != 0 {
        log::error!("failed to show a dialog: {status}");
        return Choice::Decline;
    }
    if response & BUTTON == ACCEPTED {
        Choice::Accept
    } else {
        Choice::Decline
    }
}

#[cfg(not(target_os = "macos"))]
pub fn show(dialog: &Dialog) -> Choice {
    log::info!(
        "a dialog on macOS: {} {} [{}]",
        dialog.title,
        dialog.message,
        dialog.accept
    );
    Choice::Decline
}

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
