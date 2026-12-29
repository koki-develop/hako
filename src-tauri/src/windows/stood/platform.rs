//! What only macOS knows of the windows of the other apps, and how one goes among them.

pub use imp::{among, put_behind};

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::{NSWindow, NSWindowOrderingMode};
    use objc2_core_foundation::CFNumber;
    use objc2_core_graphics::{
        CGWindowListOption, kCGWindowAlpha, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
    };
    use tauri::WebviewWindow;

    use crate::system::{Described, described, number};
    use crate::windows::stood::Among;

    /// Where the window is, which is on the screen while another app is in front.
    pub fn among(window: &WebviewWindow) -> tauri::Result<Among> {
        let window = ns_window(window)?;
        // Nothing opens a window in a space that does not show.
        if !window.isOnActiveSpace() {
            return Ok(Among::Behind { under: None });
        }
        let own = u32::try_from(window.windowNumber()).unwrap_or_default();
        let above = described(CGWindowListOption::OptionOnScreenAboveWindow, own);
        // From the one in front to the one right above.
        let under = above.iter().rev().find_map(|window| of_another_app(window));
        Ok(match under {
            Some(_) => Among::Behind { under },
            None => Among::InFront,
        })
    }

    /// The number of the window, when it is an ordinary one of another app that can be seen.
    fn of_another_app(window: &Described) -> Option<u32> {
        // SAFETY: the keys are constants of Core Graphics.
        let (layer, app, id, alpha) = unsafe {
            (
                number(window, kCGWindowLayer)?,
                number(window, kCGWindowOwnerPID)?,
                number(window, kCGWindowNumber)?,
                window.get(kCGWindowAlpha)?,
            )
        };
        let is_seen = alpha.downcast_ref::<CFNumber>()?.as_f64()? > 0.0;
        let is_other = u32::try_from(app).ok()? != std::process::id();
        (layer == 0 && is_seen && is_other).then(|| u32::try_from(id).ok())?
    }

    /// Shows the window right under the one with the number, and behind all others when that
    /// is gone or there is none. The keyboard stays where it is, which it does not when
    /// Tauri shows a window. On the main thread.
    pub fn put_behind(window: &WebviewWindow, under: Option<u32>) -> tauri::Result<()> {
        let window = ns_window(window)?;
        window.orderBack(None);
        if let Some(under) = under.and_then(|under| under.try_into().ok()) {
            window.orderWindow_relativeTo(NSWindowOrderingMode::Below, under);
        }
        Ok(())
    }

    fn ns_window(window: &WebviewWindow) -> tauri::Result<&NSWindow> {
        // SAFETY: Tauri hands out its NSWindow, which is there as long as the window.
        Ok(unsafe { &*window.ns_window()?.cast() })
    }
}

/// Linux builds are for checking and testing the code.
#[cfg(not(target_os = "macos"))]
mod imp {
    use tauri::WebviewWindow;

    use crate::windows::stood::Among;

    pub fn among(_window: &WebviewWindow) -> tauri::Result<Among> {
        Ok(Among::InFront)
    }

    pub fn put_behind(window: &WebviewWindow, _under: Option<u32>) -> tauri::Result<()> {
        window.show()
    }
}
