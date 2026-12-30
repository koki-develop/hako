//! What is copied, whoever reads it or puts it on the clipboard: its forms, its images,
//! and how a process of Hako hands it to another. No Tauri types.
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
}
