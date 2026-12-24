//! What only macOS knows of the files that the user attaches: which are on the clipboard
//! or dragged, and where they are.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::PathBuf;

    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{NSPasteboard, NSPasteboardNameDrag, NSPasteboardTypeFileURL};
    use objc2_foundation::{NSString, NSURL};

    /// The URLs of the files that are on the clipboard. macOS asks the user before an app
    /// reads what another one copied, but not right after a paste. Called on the main
    /// thread.
    pub fn copied() -> Vec<String> {
        urls(&NSPasteboard::generalPasteboard())
    }

    /// The URLs of the files that were dropped last. Called on the main thread.
    pub fn dropped() -> Vec<String> {
        // SAFETY: it is a constant of AppKit.
        urls(&NSPasteboard::pasteboardWithName(unsafe {
            NSPasteboardNameDrag
        }))
    }

    fn urls(board: &NSPasteboard) -> Vec<String> {
        autoreleasepool(|_| {
            let items = board.pasteboardItems().into_iter().flatten();
            // SAFETY: it is a constant of AppKit.
            let urls =
                items.filter_map(|item| item.stringForType(unsafe { NSPasteboardTypeFileURL }));
            urls.map(|url| url.to_string()).collect()
        })
    }

    /// Where the file of a URL is, which asks its disk.
    pub fn path(url: &str) -> Option<PathBuf> {
        autoreleasepool(|_| {
            let path = NSURL::URLWithString(&NSString::from_str(url))?
                .filePathURL()?
                .path()?;
            Some(PathBuf::from(path.to_string()))
        })
    }
}

// Linux has no such clipboard, and no Finder.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::PathBuf;

    pub fn copied() -> Vec<String> {
        Vec::new()
    }

    pub fn dropped() -> Vec<String> {
        Vec::new()
    }

    pub fn path(_url: &str) -> Option<PathBuf> {
        None
    }
}

pub use imp::{copied, dropped, path};
