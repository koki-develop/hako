//! What only macOS can do for the menu bar icon: say whether it may move, and
//! close its menu.

use tauri::tray::TrayIcon;

/// Whether this Mac is set to reduce motion (System Settings, Accessibility).
#[cfg(target_os = "macos")]
pub fn reduces_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
pub fn reduces_motion() -> bool {
    false
}

/// Closes the menu of the icon if it is open.
#[cfg(target_os = "macos")]
pub fn close_menu(icon: &TrayIcon) -> tauri::Result<()> {
    icon.with_inner_tray_icon(|icon| {
        let main = objc2::MainThreadMarker::new()?;
        // The item in the menu bar has the menu only while it is open.
        icon.ns_status_item()?
            .menu(main)?
            .cancelTrackingWithoutAnimation();
        Some(())
    })
    .map(|_| ())
}

#[cfg(not(target_os = "macos"))]
pub fn close_menu(_: &TrayIcon) -> tauri::Result<()> {
    Ok(())
}
