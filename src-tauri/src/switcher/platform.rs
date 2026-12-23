//! What only macOS can do for the switcher: say which windows there are and which
//! is used, take pictures of them, and bring one to the front. A part of it uses
//! functions of macOS that are not public, as nothing public does it
//! (`platform/private.rs`): without one of them there is no switcher.

#[cfg(target_os = "macos")]
mod ax;
#[cfg(target_os = "macos")]
mod bring;
#[cfg(target_os = "macos")]
mod private;
#[cfg(target_os = "macos")]
mod seen;
#[cfg(target_os = "macos")]
mod take;
#[cfg(target_os = "macos")]
mod watch;

#[cfg(all(test, target_os = "macos"))]
mod tests;

#[cfg(target_os = "macos")]
pub use bring::bring;
#[cfg(target_os = "macos")]
pub use private::is_there;
#[cfg(target_os = "macos")]
pub use seen::{active_desktop, front_to_back, seen};
#[cfg(target_os = "macos")]
pub use take::{Failed, takeable};
#[cfg(target_os = "macos")]
pub use watch::{Watching, watch};

/// Linux builds are for checking and testing the code, and have no windows.
#[cfg(not(target_os = "macos"))]
pub fn is_there() -> bool {
    false
}
