//! Whether this Mac is set to reduce motion (System Settings, Accessibility). The pages ask it
//! themselves.

#[cfg(target_os = "macos")]
pub fn is_reduced() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
pub fn is_reduced() -> bool {
    false
}
