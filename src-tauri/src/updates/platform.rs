//! What only macOS can do for updates: a dialog. It is one macOS shows on its
//! own (`CFUserNotification`) and not a window of Hako, so it does not bring
//! Hako to the front, and the launcher can be shown and typed in meanwhile.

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
