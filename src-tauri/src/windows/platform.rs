//! What only macOS can do for the windows: tell when a page has drawn, and hide the buttons
//! it draws.

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::Cell;

    use block2::RcBlock;
    use objc2::runtime::{NSObject, NSObjectProtocol};
    use objc2::{msg_send, sel};
    use objc2_app_kit::{NSWindow, NSWindowButton};
    use tauri::WebviewWindow;

    /// Calls `then` on the main thread once the page has drawn what it holds
    /// now, also while its window is hidden. What the page itself hears of its
    /// frames stops while nobody sees it, and the API of WebKit has nothing for
    /// this, so it asks with a method that is not part of it. That is looked up
    /// first, as calling it where macOS does not have it would stop Hako: `then`
    /// is called at once there, and the window can show a frame too early.
    pub fn once_drawn(
        window: &WebviewWindow,
        then: impl FnOnce() + Send + 'static,
    ) -> tauri::Result<()> {
        window.with_webview(move |webview| {
            // SAFETY: Tauri hands out its WKWebView, on the main thread.
            let webview: &NSObject = unsafe { &*webview.inner().cast() };
            if !webview.respondsToSelector(sel!(_doAfterNextPresentationUpdate:)) {
                log::error!("WebKit cannot tell when the page has drawn");
                then();
                return;
            }
            // WebKit calls the block once.
            let then = Cell::new(Some(then));
            let block = RcBlock::new(move || {
                if let Some(then) = then.take() {
                    then();
                }
            });
            // SAFETY: the method takes a block without arguments, which it keeps,
            // and returns nothing.
            let () = unsafe { msg_send![webview, _doAfterNextPresentationUpdate: &*block] };
        })
    }

    /// On the main thread.
    pub fn hide_buttons(window: &WebviewWindow) -> tauri::Result<()> {
        // SAFETY: Tauri hands out its NSWindow, which is there as long as the window.
        let window: &NSWindow = unsafe { &*window.ns_window()?.cast() };
        for button in [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ] {
            if let Some(button) = window.standardWindowButton(button) {
                button.setHidden(true);
            }
        }
        Ok(())
    }
}

/// Linux builds are for checking and testing the code, and do not wait.
#[cfg(not(target_os = "macos"))]
mod imp {
    use tauri::WebviewWindow;

    pub fn once_drawn(
        _window: &WebviewWindow,
        then: impl FnOnce() + Send + 'static,
    ) -> tauri::Result<()> {
        then();
        Ok(())
    }

    pub fn hide_buttons(_window: &WebviewWindow) -> tauri::Result<()> {
        Ok(())
    }
}

pub use imp::{hide_buttons, once_drawn};
