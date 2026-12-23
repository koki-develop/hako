//! The alert sound of the Mac, for a key that could not do what it is for.

#[cfg(target_os = "macos")]
pub use objc2_app_kit::NSBeep as beep;

/// Linux builds are for checking and testing the code, and make no sound.
#[cfg(not(target_os = "macos"))]
pub fn beep() {}
