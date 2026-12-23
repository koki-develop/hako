//! What only macOS can do for the launcher, besides its panel (`panel.rs`):
//! tell whether Hako is in front and when it no longer is, and take it out of
//! hiding.

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::ptr::NonNull;
    use std::rc::Rc;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::{NSObjectProtocol, ProtocolObject};
    use objc2_app_kit::{NSApplication, NSApplicationDidResignActiveNotification};
    use objc2_foundation::{NSNotification, NSNotificationCenter};

    /// What adding an observer returns.
    type Observer = Retained<ProtocolObject<dyn NSObjectProtocol>>;

    /// Whether Hako is the app in front.
    pub fn is_in_front() -> bool {
        MainThreadMarker::new().is_some_and(|mtm| NSApplication::sharedApplication(mtm).isActive())
    }

    /// Calls `then` once Hako is not the app in front, which may be now.
    pub fn once_not_in_front(then: impl FnOnce() + 'static) {
        if !is_in_front() {
            then();
            return;
        }
        let then = Cell::new(Some(then));
        let observer: Rc<RefCell<Option<Observer>>> = Rc::default();
        let added = Rc::clone(&observer);
        let left = RcBlock::new(move |_: NonNull<NSNotification>| {
            // Both first, as the block may go with the observer.
            let (observer, then) = (observer.take(), then.take());
            if let Some(observer) = observer {
                // SAFETY: it is what adding the observer returned.
                unsafe {
                    NSNotificationCenter::defaultCenter().removeObserver((*observer).as_ref());
                }
            }
            if let Some(then) = then {
                then();
            }
        });
        // SAFETY: AppKit posts this notification on the main thread, which the
        // block runs on, as no queue is given; and the name is a constant of
        // AppKit.
        let token = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSApplicationDidResignActiveNotification),
                None,
                None,
                &left,
            )
        };
        added.replace(Some(token));
    }

    /// Has macOS take Hako as an app that is not hidden, without bringing it to
    /// the front. The panel shows either way, but macOS tells assistive
    /// technology of no window of an app that is hidden.
    pub fn unhide() {
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            if app.isHidden() {
                app.unhideWithoutActivation();
            }
        }
    }
}

/// Linux builds are for checking and testing the code, and are never in front.
#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn is_in_front() -> bool {
        false
    }

    pub fn once_not_in_front(then: impl FnOnce() + 'static) {
        then();
    }

    pub fn unhide() {}
}

pub use imp::{is_in_front, once_not_in_front, unhide};
