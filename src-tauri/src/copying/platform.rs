//! What only macOS can do to copy: put text on the clipboard.

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    use objc2_foundation::NSString;

    /// Puts `text` on the clipboard in the place of what is there. Called on the
    /// main thread, as nothing says that the clipboard may be used on another.
    pub fn copy(text: &str) -> Result<(), String> {
        copy_to(&NSPasteboard::generalPasteboard(), text)
    }

    fn copy_to(clipboard: &NSPasteboard, text: &str) -> Result<(), String> {
        clipboard.clearContents();
        // SAFETY: it is a constant of the framework.
        let form = unsafe { NSPasteboardTypeString };
        if clipboard.setString_forType(&NSString::from_str(text), form) {
            Ok(())
        } else {
            Err("the clipboard did not take the text".to_owned())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn puts_text_in_the_place_of_what_was_copied() {
            // One of its own, and not the clipboard of the Mac.
            let clipboard = NSPasteboard::pasteboardWithUniqueName();
            for text in ["25.4 cm", "30.25 坪"] {
                copy_to(&clipboard, text).unwrap();
                // SAFETY: it is a constant of the framework.
                let copied = clipboard.stringForType(unsafe { NSPasteboardTypeString });
                assert_eq!(copied.unwrap().to_string(), text);
            }
        }
    }
}

/// Linux builds are for checking and testing the code, and copy nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    #[expect(clippy::unnecessary_wraps, reason = "macOS may not take it")]
    pub fn copy(_text: &str) -> Result<(), String> {
        Ok(())
    }
}

pub use imp::copy;
