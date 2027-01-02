//! What the user does outside the card while it is there: what they press, whether they type,
//! and which app they go to. All of it is told on the main thread.

mod platform;

use crate::support::placement::Point;

pub use platform::Hands;

/// What the user does.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum What {
    /// An app came to the front: the one with the text, or another.
    AppCame(bool),
    /// A window of Hako has the keyboard now, or none has it any more.
    InHako(bool),
    /// A button of the mouse went down outside the card.
    Down(Point),
    Up,
    /// The wheel was turned in another app, by that many points.
    Turned(Point, f64),
    /// A key was pressed in another app.
    Typed,
    /// The app with the text ended.
    AppGone,
}
