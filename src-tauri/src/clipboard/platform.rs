//! What only macOS can do for the clipboard: the clipboard itself, looking at
//! it every now and then, telling which app is in front, and ending the
//! process that reads.

use std::time::Duration;

#[cfg(target_os = "macos")]
mod imp {
    use std::ptr::NonNull;
    use std::time::Duration;

    use block2::RcBlock;
    use objc2::rc::autoreleasepool;
    use objc2::runtime::NSObjectProtocol;
    use objc2::sel;
    use objc2_app_kit::{
        NSPasteboard, NSPasteboardAccessBehavior, NSRunningApplication, NSWorkspace,
        NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::{
        NSActivityOptions, NSNotification, NSOperationQueue, NSProcessInfo, NSRunLoop,
        NSRunLoopCommonModes, NSString, NSTimer,
    };

    use crate::clipboard::read::Board;
    use crate::clipboard::watch::Access;

    /// The clipboard every app copies to. Reading what is in it belongs in the
    /// process that is there for it (`read.rs`); the count is no part of that,
    /// and is there at once.
    pub struct General;

    impl Board for General {
        fn count(&self) -> i64 {
            count()
        }

        fn forms(&self) -> Vec<Vec<String>> {
            autoreleasepool(|_| {
                NSPasteboard::generalPasteboard()
                    .pasteboardItems()
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| item.types().iter().map(|form| form.to_string()).collect())
                            .collect()
                    })
                    .unwrap_or_default()
            })
        }

        fn data(&self, item: usize, form: &str) -> Option<Vec<u8>> {
            autoreleasepool(|_| {
                NSPasteboard::generalPasteboard()
                    .pasteboardItems()?
                    .iter()
                    .nth(item)?
                    .dataForType(&NSString::from_str(form))
                    .map(|data| data.to_vec())
            })
        }
    }

    /// The count of the clipboard. Called on the main thread, as nothing says
    /// that the clipboard may be used on another.
    pub fn count() -> i64 {
        NSPasteboard::generalPasteboard().changeCount() as i64
    }

    /// What macOS says of Hako reading the clipboard, which asks nobody. Called
    /// on the main thread.
    pub fn access() -> Access {
        let clipboard = NSPasteboard::generalPasteboard();
        // It came with macOS 15.4.
        if !clipboard.respondsToSelector(sel!(accessBehavior)) {
            return Access::NoSetting;
        }
        match clipboard.accessBehavior() {
            NSPasteboardAccessBehavior::AlwaysAllow => Access::AlwaysAllowed,
            NSPasteboardAccessBehavior::AlwaysDeny => Access::Denied,
            _ => Access::Asks,
        }
    }

    /// The identifier of the app in front. Called on the main thread.
    pub fn in_front() -> Option<String> {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app| identifier(&app))
    }

    fn identifier(app: &NSRunningApplication) -> Option<String> {
        app.bundleIdentifier()
            .map(|identifier| identifier.to_string())
    }

    /// Calls `look` about every `interval`, and `came_to_front` with the
    /// identifier of each app that comes to the front, both on the main thread
    /// and for as long as Hako runs. Called on the main thread.
    pub fn follow(
        interval: Duration,
        look: impl Fn() + Send + Sync + 'static,
        came_to_front: impl Fn(Option<String>) + Send + Sync + 'static,
    ) {
        // Without it, macOS puts off the timer of an app that shows nothing for
        // long (App Nap). The Mac still sleeps when nobody uses it. It lasts
        // until it is ended, which it never is.
        std::mem::forget(
            NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
                &NSString::from_str("Following what is copied"),
            ),
        );

        let block = RcBlock::new(move |_: NonNull<NSTimer>| look());
        let interval = interval.as_secs_f64();
        // SAFETY: the block is Send and Sync, as it captures only `look`, and
        // the run loop of the main thread runs it there. The mode is a constant
        // of Foundation; with it, the timer goes on while a menu is open. The
        // run loop keeps the timer.
        unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(interval, true, &block);
            // Lets macOS wake up for several timers at once.
            timer.setTolerance(interval / 10.0);
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }

        let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
            // SAFETY: the notification lives until the block returns, and the
            // key is a constant of AppKit.
            let app = unsafe {
                notification
                    .as_ref()
                    .userInfo()
                    .and_then(|info| info.objectForKey(NSWorkspaceApplicationKey))
            };
            came_to_front(
                app.and_then(|app| app.downcast::<NSRunningApplication>().ok())
                    .and_then(|app| identifier(&app)),
            );
        });
        // SAFETY: no object is given, so none has the wrong type; the main
        // queue runs the block on the main thread; and the block is Send and
        // Sync, as it captures only `came_to_front`. The centre keeps it, so
        // the token that would stop it is not kept.
        unsafe {
            let _ = NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceDidActivateApplicationNotification),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                );
        }
    }
}

// Linux has no clipboard Hako could follow.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::time::Duration;

    use crate::clipboard::read::Board;
    use crate::clipboard::watch::Access;

    pub struct General;

    impl Board for General {
        fn count(&self) -> i64 {
            0
        }

        fn forms(&self) -> Vec<Vec<String>> {
            Vec::new()
        }

        fn data(&self, _item: usize, _form: &str) -> Option<Vec<u8>> {
            None
        }
    }

    pub fn count() -> i64 {
        0
    }

    pub fn access() -> Access {
        Access::NoSetting
    }

    pub fn in_front() -> Option<String> {
        None
    }

    pub fn follow(
        _interval: Duration,
        _look: impl Fn() + Send + Sync + 'static,
        _came_to_front: impl Fn(Option<String>) + Send + Sync + 'static,
    ) {
    }
}

pub use imp::*;

/// Has the system end this process that long from now, whatever it waits for by
/// then: a thread of its own could not end one that hangs in macOS cleanly.
pub fn end_this_process_after(limit: Duration) {
    let seconds = libc::c_uint::try_from(limit.as_secs()).unwrap_or(libc::c_uint::MAX);
    // SAFETY: the set is emptied before it is used, and nothing here handles
    // the signal, which ends the process.
    unsafe {
        // The process has what the thread that started it blocks, and the ones
        // macOS runs queued work on block this too.
        let mut signal = std::mem::zeroed();
        libc::sigemptyset(&mut signal);
        libc::sigaddset(&mut signal, libc::SIGALRM);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &signal, std::ptr::null_mut());
        libc::alarm(seconds);
    }
}
