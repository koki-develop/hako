//! What only macOS can do for the launcher, besides its panel (`panel.rs`):
//! tell whether Hako is in front, when it comes there and when it no longer is, tell
//! when another app or window has the keyboard after it, take it out of hiding, and announce
//! something through assistive technology.

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::ptr::NonNull;
    use std::rc::Rc;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
    use objc2_app_kit::{
        NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
        NSAccessibilityPostNotificationWithUserInfo, NSAccessibilityPriorityKey,
        NSAccessibilityPriorityLevel, NSApplication, NSApplicationDidResignActiveNotification,
        NSRunningApplication, NSWindowDidBecomeKeyNotification, NSWindowDidResignKeyNotification,
        NSWorkspace, NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::{
        NSDictionary, NSNotification, NSNotificationCenter, NSNotificationName, NSNumber, NSString,
    };

    use crate::launcher::PANEL;

    /// What adding an observer returns.
    type Observer = Retained<ProtocolObject<dyn NSObjectProtocol>>;

    /// Hears one notification of macOS, for as long as this is kept.
    struct Hearing {
        center: Retained<NSNotificationCenter>,
        observer: Observer,
    }

    impl Hearing {
        /// Calls `then` each time `center` tells of it, on the main thread, where
        /// AppKit posts all that Hako asks for here.
        fn start(
            center: Retained<NSNotificationCenter>,
            name: &NSNotificationName,
            of: Option<&AnyObject>,
            then: impl Fn() + 'static,
        ) -> Hearing {
            let block = RcBlock::new(move |_: NonNull<NSNotification>| then());
            // SAFETY: the block runs on the main thread, as no queue is given,
            // and the object is of the type the notification is about.
            let observer = unsafe {
                center.addObserverForName_object_queue_usingBlock(Some(name), of, None, &block)
            };
            Hearing { center, observer }
        }
    }

    impl Drop for Hearing {
        fn drop(&mut self) {
            // SAFETY: it is what adding the observer returned.
            unsafe { self.center.removeObserver((*self.observer).as_ref()) };
        }
    }

    /// Waiting for what the user came from to have the keyboard.
    struct Leaving {
        number: u64,
        _hears: Vec<Hearing>,
        then: Box<dyn FnOnce()>,
    }

    thread_local! {
        /// Used on the main thread alone.
        static LEAVING: RefCell<Option<Leaving>> = const { RefCell::new(None) };
        static LEFT: Cell<u64> = const { Cell::new(0) };
    }

    /// Whether Hako is the app in front.
    pub fn is_in_front() -> bool {
        MainThreadMarker::new().is_some_and(|mtm| NSApplication::sharedApplication(mtm).isActive())
    }

    /// Calls `then` once Hako is not the app in front, which may be now.
    pub fn once_not_in_front(then: impl FnOnce() + 'static) {
        // SAFETY: the name is a constant of AppKit.
        let left = unsafe { NSApplicationDidResignActiveNotification };
        let own = NSNotificationCenter::defaultCenter();
        once(vec![(own, left)], || !is_in_front(), then);
    }

    /// Calls `then` once macOS has brought Hako to the front, which may be now. Both
    /// have to say so: Hako counts itself as active under the launcher too, and what
    /// macOS says comes at another time.
    #[cfg(feature = "bots")]
    pub fn once_brought_forward(then: impl FnOnce() + 'static) {
        // SAFETY: the names are constants of AppKit.
        let (active, came) = unsafe {
            (
                objc2_app_kit::NSApplicationDidBecomeActiveNotification,
                NSWorkspaceDidActivateApplicationNotification,
            )
        };
        let own = NSNotificationCenter::defaultCenter();
        let of_apps = NSWorkspace::sharedWorkspace().notificationCenter();
        let is_so = || is_in_front() && is_frontmost();
        once(vec![(own, active), (of_apps, came)], is_so, then);
    }

    /// Calls `then` once `is_so`, which may be now, or change with one of the
    /// notifications.
    fn once(
        changes: Vec<(Retained<NSNotificationCenter>, &NSNotificationName)>,
        is_so: fn() -> bool,
        then: impl FnOnce() + 'static,
    ) {
        if is_so() {
            then();
            return;
        }
        let then = Rc::new(Cell::new(Some(then)));
        let hearing: Rc<RefCell<Vec<Hearing>>> = Rc::default();
        let started = changes.into_iter().map(|(center, name)| {
            let (heard, then) = (Rc::clone(&hearing), Rc::clone(&then));
            Hearing::start(center, name, None, move || {
                if !is_so() {
                    return;
                }
                // First, as the block goes with it.
                let then = then.take();
                drop(heard.take());
                if let Some(then) = then {
                    then();
                }
            })
        });
        let started = started.collect();
        hearing.replace(started);
    }

    /// Calls `then` once what the user came from has the keyboard after the launcher hid,
    /// which is another app or a window of Hako. It is now unless Hako is in front with no
    /// such window, as when the user opened it from the Finder: another app has to come
    /// there first then. Gives the number of the wait.
    pub fn once_left(then: impl FnOnce() + 'static) -> Result<u64, String> {
        let panel = PANEL.window()?;
        // SAFETY: the names are constants of AppKit.
        let (lost, given, came) = unsafe {
            (
                NSWindowDidResignKeyNotification,
                NSWindowDidBecomeKeyNotification,
                NSWorkspaceDidActivateApplicationNotification,
            )
        };
        let own = NSNotificationCenter::defaultCenter();
        let of_apps = NSWorkspace::sharedWorkspace().notificationCenter();
        let number = LEFT.get() + 1;
        LEFT.set(number);
        LEAVING.replace(Some(Leaving {
            number,
            _hears: vec![
                Hearing::start(own.clone(), lost, Some(&panel), go_on_once_left),
                Hearing::start(own, given, None, go_on_once_left),
                Hearing::start(of_apps, came, None, go_on_once_left),
            ],
            then: Box::new(then),
        }));
        go_on_once_left();
        log::info!(
            "probe: gone on at once: {}, in front: {}, a window has the keyboard: {}",
            LEAVING.with_borrow(Option::is_none),
            is_frontmost(),
            has_a_window_the_keyboard()
        );
        Ok(number)
    }

    fn go_on_once_left() {
        if PANEL.has_keyboard().unwrap_or(true) || (is_frontmost() && !has_a_window_the_keyboard())
        {
            return;
        }
        if let Some(leaving) = LEAVING.take() {
            (leaving.then)();
        }
    }

    fn has_a_window_the_keyboard() -> bool {
        MainThreadMarker::new()
            .is_some_and(|mtm| NSApplication::sharedApplication(mtm).keyWindow().is_some())
    }

    /// Whether Hako is the app macOS has in front. Hako itself counts as active for
    /// as long as the launcher has the keyboard, and for a moment after.
    pub fn is_frontmost() -> bool {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .is_none_or(|app| app == NSRunningApplication::currentApplication())
    }

    /// Says whether the wait with the number was still going on.
    pub fn stop_leaving(number: u64) -> bool {
        LEAVING
            .with_borrow_mut(|leaving| leaving.take_if(|leaving| leaving.number == number))
            .is_some()
    }

    /// The user is back in Hako.
    pub fn stay() {
        LEAVING.take();
    }

    /// Has macOS announce the text through assistive technology, which does nothing
    /// while none is on. Its priority is that of what is worth hearing but no alarm.
    pub fn announce(text: &str) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        let text = NSString::from_str(text);
        let priority = NSNumber::new_isize(NSAccessibilityPriorityLevel::Medium.0);
        // SAFETY: the names are constants of AppKit, the values are of the types they
        // take, and the app is what an announcement of no one element is posted on.
        unsafe {
            let info = NSDictionary::<NSString, AnyObject>::from_slices(
                &[NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey],
                &[text.as_ref(), priority.as_ref()],
            );
            NSAccessibilityPostNotificationWithUserInfo(
                &app,
                NSAccessibilityAnnouncementRequestedNotification,
                Some(&info),
            );
        }
        Ok(())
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
    pub fn is_frontmost() -> bool {
        false
    }

    pub fn is_in_front() -> bool {
        false
    }

    pub fn once_not_in_front(then: impl FnOnce() + 'static) {
        then();
    }

    #[cfg(feature = "bots")]
    pub fn once_brought_forward(then: impl FnOnce() + 'static) {
        then();
    }

    pub fn once_left(_then: impl FnOnce() + 'static) -> Result<u64, String> {
        Ok(0)
    }

    pub fn stop_leaving(_number: u64) -> bool {
        false
    }

    pub fn stay() {}

    pub fn announce(_text: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn unhide() {}
}

#[cfg(feature = "bots")]
pub use imp::once_brought_forward;
pub use imp::{
    announce, is_frontmost, is_in_front, once_left, once_not_in_front, stay, stop_leaving, unhide,
};
