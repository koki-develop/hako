//! A dialog that tells the user something, or asks. It is one macOS shows on its
//! own (`CFUserNotification`) and not a window of Hako, so it does not bring Hako
//! to the front, and the launcher can be shown and typed in meanwhile.

mod platform;

pub use platform::show;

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
