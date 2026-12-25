//! What only macOS can do for the menu bar icon: say whether it may move, tell of
//! what is chosen in its menu, and close it.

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

/// Records each time macOS takes a click for the choice of an item, before Hako hears
/// of it (`menu::on_event`), which is some turns of the main thread later. When a
/// click did nothing, the two tell where it was lost.
#[cfg(target_os = "macos")]
pub fn record_choices() {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2_app_kit::{NSMenu, NSMenuWillSendActionNotification};
    use objc2_foundation::{NSNotification, NSNotificationCenter};

    let tell = RcBlock::new(|notification: NonNull<NSNotification>| {
        // SAFETY: macOS gives the notification for as long as the block runs.
        let menu = unsafe { notification.as_ref() }.object();
        let menu = menu.and_then(|menu| menu.downcast::<NSMenu>().ok());
        // The menus of the application are in another, and macOS runs each shortcut
        // through them, such as ⌘V.
        // SAFETY: the menu it is in is retained as it is returned.
        if menu.is_some_and(|menu| unsafe { menu.supermenu() }.is_none()) {
            log::info!("macOS took a click for the choice of an item of a menu");
        }
    });
    // SAFETY: the name is a constant of AppKit, and the block runs on the main thread,
    // where AppKit posts it, as no queue is given. The centre keeps the observer, which
    // is there as long as Hako runs.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSMenuWillSendActionNotification),
            None,
            None,
            &tell,
        );
    }
}

#[cfg(not(target_os = "macos"))]
pub fn record_choices() {}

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
