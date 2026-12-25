//! What only macOS can do for the menus: tell that an item was chosen before Hako
//! hears of it.

/// Records each choice of an item of Hako's own as macOS makes it. Hako hears of it some
/// turns of the main thread later (`menu::on_event`), so when nothing came of a click on
/// an item, the two lines tell whether macOS or Hako lost it.
#[cfg(target_os = "macos")]
pub fn record_choices() {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::sel;
    use objc2_app_kit::{NSMenuItem, NSMenuWillSendActionNotification};
    use objc2_foundation::{NSNotification, NSNotificationCenter, ns_string};

    let tell = RcBlock::new(|notification: NonNull<NSNotification>| {
        // SAFETY: macOS gives the notification for as long as the block runs.
        let info = unsafe { notification.as_ref() }.userInfo();
        let item = info
            .and_then(|info| info.objectForKey(ns_string!("MenuItem")))
            .and_then(|item| item.downcast::<NSMenuItem>().ok());
        // The action of the items whose choice Tauri tells Hako of. Those that macOS does
        // itself, such as ⌘V, and the menus of the pages have others.
        if item.and_then(|item| item.action()) == Some(sel!(customAction:)) {
            log::info!("macOS runs the item chosen in a menu");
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
