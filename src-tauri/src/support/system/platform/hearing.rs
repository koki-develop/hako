//! Hearing what macOS tells of through a notification, for as long as it is wanted.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName};

/// Hears one notification of macOS, for as long as this is kept.
pub struct Hearing {
    center: Retained<NSNotificationCenter>,
    observer: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl Hearing {
    /// Calls `then` each time `center` tells of it. `of` is the object it is about, or any.
    /// Only for what AppKit tells of, which it does on the main thread: `then` runs on the
    /// thread that tells, and can have what belongs to the main one.
    pub fn start(
        center: Retained<NSNotificationCenter>,
        name: &NSNotificationName,
        of: Option<&AnyObject>,
        then: impl Fn(&NSNotification) + 'static,
    ) -> Hearing {
        let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
            // SAFETY: the notification lives until the block returns.
            then(unsafe { notification.as_ref() });
        });
        // SAFETY: the block runs on the main thread, where it was made, as AppKit tells
        // there and no queue is given. An object of another type is never told of.
        let observer = unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), of, None, &block)
        };
        Hearing { center, observer }
    }

    /// Calls `then` each time the workspace tells of it, with the app that it is about, such
    /// as the one that came to the front.
    pub fn of_apps(
        name: &NSNotificationName,
        then: impl Fn(Option<Retained<NSRunningApplication>>) + 'static,
    ) -> Hearing {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        Hearing::start(center, name, None, move |notification| {
            // SAFETY: the key is a constant of AppKit.
            let key = unsafe { NSWorkspaceApplicationKey };
            let app = notification
                .userInfo()
                .and_then(|info| info.objectForKey(key));
            then(app.and_then(|app| app.downcast::<NSRunningApplication>().ok()));
        })
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        // SAFETY: it is what adding the observer returned.
        unsafe { self.center.removeObserver((*self.observer).as_ref()) };
    }
}
