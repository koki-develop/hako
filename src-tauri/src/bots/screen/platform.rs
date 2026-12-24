//! The window of macOS that the user chooses files in, on top of the one of the Bots.

#[cfg(target_os = "macos")]
mod imp {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSWindow};
    use tauri::WebviewWindow;

    /// Has the user choose files and folders, and hands on their URLs, or none. Called on
    /// the main thread.
    pub fn choose_files(
        window: &WebviewWindow,
        then: impl Fn(Vec<String>) + 'static,
    ) -> Result<(), String> {
        let main = MainThreadMarker::new().ok_or("it is not the main thread")?;
        let pointer = window.ns_window().map_err(|error| error.to_string())?;
        // SAFETY: Tauri hands out the NSWindow, which is there for as long as this call, on
        // the main thread.
        let window: &NSWindow = unsafe { &*pointer.cast() };
        let panel = NSOpenPanel::openPanel(main);
        panel.setCanChooseDirectories(true);
        panel.setAllowsMultipleSelection(true);
        let from = panel.clone();
        let done = RcBlock::new(move |answer| {
            let chosen = (answer == NSModalResponseOK).then(|| from.URLs());
            let urls = chosen.iter().flatten();
            then(
                urls.filter_map(|url| Some(url.absoluteString()?.to_string()))
                    .collect(),
            );
        });
        panel.beginSheetModalForWindow_completionHandler(window, &done);
        Ok(())
    }
}

// Linux has no such window.
#[cfg(not(target_os = "macos"))]
mod imp {
    use tauri::WebviewWindow;

    pub fn choose_files(
        _window: &WebviewWindow,
        then: impl Fn(Vec<String>) + 'static,
    ) -> Result<(), String> {
        then(Vec::new());
        Ok(())
    }
}

pub use imp::choose_files;
