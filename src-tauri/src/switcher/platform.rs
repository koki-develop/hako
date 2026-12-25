//! What only macOS can do for the switcher: say which windows there are and which
//! is used, take pictures of them, and bring one to the front. A part of it uses
//! functions of macOS that are not public, as nothing public does it
//! (`platform/private.rs`): without one of them there is no switcher.

#[cfg(target_os = "macos")]
mod apps;
#[cfg(target_os = "macos")]
mod ax;
#[cfg(target_os = "macos")]
mod bring;
#[cfg(not(target_os = "macos"))]
mod elsewhere;
#[cfg(target_os = "macos")]
mod given;
#[cfg(target_os = "macos")]
mod private;
#[cfg(target_os = "macos")]
mod seen;
#[cfg(target_os = "macos")]
mod take;
#[cfg(target_os = "macos")]
mod tap;
#[cfg(target_os = "macos")]
mod thread;
#[cfg(target_os = "macos")]
mod watch;

#[cfg(all(test, target_os = "macos"))]
mod tests;

#[cfg(target_os = "macos")]
pub use apps::{in_front, number_of, path_of};
#[cfg(target_os = "macos")]
pub use bring::bring;
#[cfg(not(target_os = "macos"))]
pub use elsewhere::*;
#[cfg(target_os = "macos")]
pub use given::{hear, repeat, stop_hearing};
#[cfg(target_os = "macos")]
pub use private::is_there;
#[cfg(target_os = "macos")]
pub use seen::{front_to_back, seen};
#[cfg(target_os = "macos")]
pub use take::{Takeable, are_being_taken, takeable, try_taking};
#[cfg(target_os = "macos")]
pub use tap::{Tap, ages, is_down, sample};
#[cfg(target_os = "macos")]
pub use watch::{Watching, watch};

/// Why there is no picture of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Failed {
    /// Hako may not see the screen.
    NotAllowed,
    /// Such as a window that closed. The number is that of ScreenCaptureKit.
    Other(isize),
}
