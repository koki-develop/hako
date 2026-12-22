//! What only macOS can say for the menu bar icon.

/// Whether this Mac is set to reduce motion (System Settings, Accessibility).
#[cfg(target_os = "macos")]
pub fn reduces_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
pub fn reduces_motion() -> bool {
    false
}
