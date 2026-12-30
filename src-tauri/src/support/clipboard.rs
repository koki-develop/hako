//! What is copied, whoever reads it or puts it on the clipboard: its forms, its images,
//! how a process of Hako hands it to another, and whether Hako may read it. No Tauri types.
//!
//! A feature puts something there through `base/copying.rs`, so that who follows the
//! clipboard hears of it.

pub mod image;
pub mod message;
mod platform;

pub use platform::put;

use message::Content;

/// The name macOS has for text without styles.
pub const TEXT: &str = "public.utf8-plain-text";

/// What goes on the clipboard.
#[derive(Debug, PartialEq)]
pub enum Put {
    /// The forms of each item, the items in their order and the forms of one with
    /// the best first.
    Contents(Vec<Content>),
    /// Files, by their URLs.
    Files(Vec<String>),
}

impl Put {
    /// Whether it is a text, which an input takes when it is pasted there. An image
    /// leaves the input as it is, and of a file its place would be typed.
    pub fn is_text(&self) -> bool {
        match self {
            Put::Contents(contents) => contents.iter().any(|content| content.form == TEXT),
            Put::Files(_) => false,
        }
    }
}

/// What macOS lets Hako do with what other apps copied.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Access {
    AlwaysAllowed,
    /// The first time Hako reads, macOS asks the user, and only from then on
    /// System Settings lists it.
    NotAskedYet,
    /// Reading asks the user each time.
    Asks,
    Denied,
    /// macOS before 15.4 lets every app read, and has nothing to ask it.
    NoSetting,
}

impl Access {
    /// The process that reads would not make macOS ask, even where Hako itself
    /// would, so what macOS says of Hako decides.
    pub fn lets_read(self) -> bool {
        matches!(self, Access::AlwaysAllowed | Access::NoSetting)
    }
}

/// What macOS lets Hako do with what other apps copied. Called on the main
/// thread.
pub fn access() -> Access {
    platform::access()
}

/// Reads the clipboard once in Hako itself, for macOS to ask the user whether it
/// may: it asks for no other process, and lists Hako in System Settings only
/// from then on. What is read is let go. Returns once the user answered, or
/// never when the app it was copied in hangs, so not on the main thread.
pub fn ask_by_reading() {
    platform::read_any();
}

#[cfg(test)]
mod tests {
    use super::image::TIFF;
    use super::message::testing::content;
    use super::*;

    #[test]
    fn only_a_text_is_one_an_input_takes() {
        let styled = vec![content(0, "public.rtf", "{}"), content(0, TEXT, "plain")];
        assert!(Put::Contents(styled).is_text());
        assert!(!Put::Contents(vec![content(0, TIFF, "II*")]).is_text());
        assert!(!Put::Files(vec!["file:///tmp/a.png".to_owned()]).is_text());
    }

    #[test]
    fn hako_reads_only_what_macos_always_allows_it() {
        for (access, read) in [
            (Access::AlwaysAllowed, true),
            (Access::NoSetting, true),
            (Access::NotAskedYet, false),
            (Access::Asks, false),
            (Access::Denied, false),
        ] {
            assert_eq!(access.lets_read(), read, "{access:?}");
        }
    }
}
