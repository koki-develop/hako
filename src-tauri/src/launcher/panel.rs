//! The launcher's window on macOS: a panel that takes the keyboard without
//! bringing Hako to the front, as Spotlight's does. The app the user works in
//! stays in front while the launcher shows, so that hiding the launcher gives
//! the keyboard back to it, and leaves the other windows of Hako as they were.
//!
//! Tauri makes no such window, and a window that was made cannot become one:
//! macOS reads whether a click brings the app to the front when the window is
//! made. So the panel is made here, and what Tauri put in its own window, the
//! page and the material behind it, moves into it. Tauri's window stays, never
//! shown, for what Tauri says of the launcher: its page and whether the Mac is
//! light or dark. Everything else about the launcher's window is asked of the
//! panel, here alone.

/// The windows on the layers of the Dock, the menu bar and the icons in it
/// (`kCGDockWindowLevel` to `kCGStatusWindowLevel`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const BAR_LAYERS: std::ops::RangeInclusive<i64> = 20..=25;

/// Whether a click on a window of another process is a click away from the
/// launcher. One on an app, the desktop, the Dock or the menu bar is. One on
/// what macOS shows over the work at hand is not: the candidates of an input
/// method, the emoji picker, the tools of a screenshot, a notification.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn is_away(of_an_app: bool, layer: i64) -> bool {
    of_an_app || layer < 0 || BAR_LAYERS.contains(&layer)
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::{OnceCell, RefCell};
    use std::ptr::NonNull;
    use std::rc::Rc;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSEvent, NSEventMask,
        NSFloatingWindowLevel, NSPanel, NSResponder, NSRunningApplication, NSScreen,
        NSUserInterfaceItemIdentification, NSView, NSWindow, NSWindowAnimationBehavior,
        NSWindowCollectionBehavior, NSWindowDidResignKeyNotification, NSWindowLevel,
        NSWindowStyleMask,
    };
    use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType};
    use objc2_core_graphics::{
        CGEvent, CGEventField, CGWindowID, CGWindowListCopyWindowInfo, CGWindowListOption,
        kCGWindowLayer, kCGWindowOwnerPID,
    };
    use objc2_foundation::{
        NSNotification, NSNotificationCenter, NSObjectNSDelayedPerforming, NSPoint, ns_string,
    };
    use tauri::WebviewWindow;

    /// Over the windows other apps keep in front of the rest, which are on
    /// `NSFloatingWindowLevel`, and under the Dock. No other window of Hako is
    /// on it.
    const LEVEL: NSWindowLevel = NSFloatingWindowLevel + 2;

    define_class!(
        // SAFETY: NSPanel asks nothing of a subclass, and this one has no
        // state and does not implement Drop.
        #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "HakoLauncherPanel"]
        struct LauncherPanel;

        impl LauncherPanel {
            /// A window without a title bar takes no keyboard otherwise.
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key_window(&self) -> bool {
                true
            }

            /// The main window is the one the user works in, which the
            /// launcher is not.
            #[unsafe(method(canBecomeMainWindow))]
            fn can_become_main_window(&self) -> bool {
                false
            }
        }
    );

    struct Launcher {
        panel: Retained<LauncherPanel>,
        left: Rc<dyn Fn()>,
        /// What hears the clicks on other apps, while the launcher shows.
        clicks: RefCell<Option<Retained<AnyObject>>>,
    }

    thread_local! {
        /// Set on the main thread alone, once, and kept until Hako quits.
        static LAUNCHER: OnceCell<Launcher> = const { OnceCell::new() };
    }

    /// Makes the panel and moves what the window shows into it. `left` is
    /// called on the main thread each time the user leaves the launcher: when
    /// it loses the keyboard, and when they click away from it. A click on the
    /// app in front does not take the keyboard, as that app is in front
    /// already, so it is heard of on its own.
    pub fn make(window: &WebviewWindow, left: impl Fn() + 'static) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let pointer = window.ns_window().map_err(|error| error.to_string())?;
        // SAFETY: Tauri hands out the NSWindow of the launcher, which stays
        // until Hako quits; retaining it keeps it for as long as it is used here.
        let tauris = unsafe { Retained::retain(pointer.cast::<NSWindow>()) }
            .ok_or("the launcher has no NSWindow")?;
        let content = tauris
            .contentView()
            .ok_or("the launcher window has no content view")?;

        let panel = LauncherPanel::alloc(mtm).set_ivars(());
        // SAFETY: this is the initializer NSPanel inherits from NSWindow, with
        // arguments of the types it takes.
        let panel: Retained<LauncherPanel> = unsafe {
            msg_send![
                super(panel),
                initWithContentRect: tauris.frame(),
                styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        // SAFETY: the panel is kept until Hako quits, so closing it must not
        // release it.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setLevel(LEVEL);
        // On whichever space the user is on, over an app in full screen too.
        panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces);
        // A panel goes with its app by default, when the user leaves the app
        // or hides it. This one shows whether Hako is in front, or hidden.
        panel.setHidesOnDeactivate(false);
        panel.setCanHide(false);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        // The page and the material behind it are all there is to see.
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setAcceptsMouseMovedEvents(true);
        panel.setTitle(&tauris.title());
        panel.setIdentifier(Some(ns_string!("launcher")));

        let responder = tauris.firstResponder();
        // Tauri counts on its window having a content view.
        tauris.setContentView(Some(&NSView::new(mtm)));
        panel.setContentView(Some(&content));
        panel.makeFirstResponder(responder.as_deref());

        let left: Rc<dyn Fn()> = Rc::new(left);
        let lost = Rc::clone(&left);
        let lost = RcBlock::new(move |_: NonNull<NSNotification>| lost());
        // SAFETY: AppKit posts this notification on the main thread, which
        // the block runs on, as no queue is given; the object is the window
        // it is about; and the name is a constant of AppKit.
        unsafe {
            // The centre keeps the block for as long as Hako runs, which is as
            // long as the panel is there.
            let _ = NSNotificationCenter::defaultCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(NSWindowDidResignKeyNotification),
                    Some(&panel),
                    None,
                    &lost,
                );
        }
        let launcher = Launcher {
            panel,
            left,
            clicks: RefCell::new(None),
        };
        LAUNCHER
            .with(|made| made.set(launcher))
            .map_err(|_| "the launcher has its panel already".to_string())
    }

    fn with<R>(f: impl FnOnce(&Launcher) -> R) -> Result<R, String> {
        LAUNCHER.with(|launcher| {
            launcher
                .get()
                .map(f)
                .ok_or_else(|| "the launcher has no panel on this thread".to_string())
        })
    }

    /// What the panel shows: the page and the material behind it.
    pub fn content() -> Result<Retained<NSView>, String> {
        with(|launcher| launcher.panel.contentView())?
            .ok_or_else(|| "the launcher's panel has no content view".to_string())
    }

    /// Shows the launcher and gives it the keyboard.
    pub fn show() -> Result<(), String> {
        with(|launcher| {
            launcher.panel.makeKeyAndOrderFront(None);
            let mut clicks = launcher.clicks.borrow_mut();
            if clicks.is_none() {
                *clicks = hear_clicks_away(Rc::clone(&launcher.left));
            }
        })
    }

    /// Hides the launcher. The keyboard goes to the window of the app in
    /// front that had it.
    pub fn hide() -> Result<(), String> {
        with(|launcher| {
            // Let go first: hiding the panel takes its keyboard, which calls
            // `left`, which may come back here.
            let clicks = launcher.clicks.borrow_mut().take();
            if let Some(clicks) = clicks {
                // SAFETY: it is what adding the monitor returned.
                unsafe { NSEvent::removeMonitor(&clicks) };
            }
            launcher.panel.orderOut(None);
        })
    }

    pub fn is_visible() -> Result<bool, String> {
        with(|launcher| launcher.panel.isVisible())
    }

    /// Puts the panel in front of the others but out of sight: clear, letting
    /// clicks through, and without the keyboard, so that its page draws
    /// without anyone seeing it.
    pub fn show_unseen() -> Result<(), String> {
        with(|launcher| {
            launcher.panel.setAlphaValue(0.0);
            launcher.panel.setIgnoresMouseEvents(true);
            launcher.panel.orderFrontRegardless();
        })
    }

    /// Takes the panel off the screen and gives it back what `show_unseen`
    /// took, so that it shows as any other time.
    pub fn hide_unseen() -> Result<(), String> {
        with(|launcher| {
            launcher.panel.orderOut(None);
            launcher.panel.setIgnoresMouseEvents(false);
            launcher.panel.setAlphaValue(1.0);
        })
    }

    /// How wide the panel is, in points.
    pub fn width() -> Result<f64, String> {
        with(|launcher| launcher.panel.frame().size.width)
    }

    /// Puts the top left corner of the panel at a point, counted from the top
    /// left corner of the primary display. macOS counts from its bottom left.
    pub fn place(x: f64, y: f64) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let primary = NSScreen::screens(mtm)
            .firstObject()
            .ok_or("no display is connected")?
            .frame();
        let point = NSPoint::new(x, primary.size.height - y);
        with(|launcher| launcher.panel.setFrameTopLeftPoint(point))
    }

    /// Makes the panel as tall as `height`, in points, keeping its top edge
    /// where it is.
    pub fn set_height(height: f64) -> Result<(), String> {
        with(|launcher| {
            let mut frame = launcher.panel.frame();
            frame.origin.y += frame.size.height - height;
            frame.size.height = height;
            launcher.panel.setFrame_display(frame, true);
        })
    }

    /// Has macOS draw the panel's shadow again in the panel's shape, now and
    /// once more on the next turn of the run loop, as the shape it reads now
    /// may still be the one before the change.
    pub fn redraw_shadow() -> Result<(), String> {
        with(|launcher| {
            launcher.panel.invalidateShadow();
            let object: &NSObject = &launcher.panel;
            // SAFETY: `invalidateShadow` is a method of NSWindow that takes no
            // argument, and nothing is passed. The run loop keeps the panel
            // until it calls it.
            unsafe {
                object.performSelector_withObject_afterDelay(sel!(invalidateShadow), None, 0.0);
            }
        })
    }

    /// Calls `left` on each click away from the launcher. macOS tells of the
    /// clicks on other apps, and needs no permission for it.
    fn hear_clicks_away(left: Rc<dyn Fn()>) -> Option<Retained<AnyObject>> {
        let clicked = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: AppKit passes the event, valid for the call.
            let event = unsafe { event.as_ref() };
            let away = clicked_window(event)
                .is_none_or(|(of_an_app, layer)| super::is_away(of_an_app, layer));
            if away {
                left();
            }
        });
        let heard = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown,
            &clicked,
        );
        if heard.is_none() {
            log::error!("macOS does not tell the launcher of the clicks on other apps");
        }
        heard
    }

    /// Whether the window a click went to belongs to an app, one with a Dock
    /// icon, and the layer it is on, or `None` when macOS does not say.
    fn clicked_window(event: &NSEvent) -> Option<(bool, i64)> {
        let event = event.CGEvent()?;
        let id = CGEvent::integer_value_field(
            Some(&event),
            CGEventField::MouseEventWindowUnderMousePointerThatCanHandleThisEvent,
        );
        let id = CGWindowID::try_from(id).ok().filter(|id| *id != 0)?;
        let windows = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, id)?;
        // SAFETY: this function returns an array of dictionaries, whose keys
        // are strings.
        let windows = unsafe { windows.cast_unchecked::<CFDictionary<CFString, CFType>>() };
        let window = windows.get(0)?;
        let number = |key: &CFString| window.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        // SAFETY: the keys are constants of Core Graphics.
        let (owner, layer) = unsafe { (number(kCGWindowOwnerPID)?, number(kCGWindowLayer)?) };
        let of_an_app = i32::try_from(owner)
            .ok()
            .and_then(NSRunningApplication::runningApplicationWithProcessIdentifier)
            .is_some_and(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular);
        Some((of_an_app, layer))
    }
}

/// Linux builds are for checking and testing the code, and have no panel.
#[cfg(not(target_os = "macos"))]
mod imp {
    use tauri::WebviewWindow;

    pub fn make(_window: &WebviewWindow, _left: impl Fn() + 'static) -> Result<(), String> {
        Ok(())
    }

    pub fn show() -> Result<(), String> {
        Ok(())
    }

    pub fn hide() -> Result<(), String> {
        Ok(())
    }

    pub fn is_visible() -> Result<bool, String> {
        Ok(false)
    }

    pub fn show_unseen() -> Result<(), String> {
        Ok(())
    }

    pub fn hide_unseen() -> Result<(), String> {
        Ok(())
    }

    pub fn width() -> Result<f64, String> {
        Ok(0.0)
    }

    pub fn place(_x: f64, _y: f64) -> Result<(), String> {
        Ok(())
    }

    pub fn set_height(_height: f64) -> Result<(), String> {
        Ok(())
    }

    pub fn redraw_shadow() -> Result<(), String> {
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub use imp::content;
pub use imp::{
    hide, hide_unseen, is_visible, make, place, redraw_shadow, set_height, show, show_unseen, width,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_an_app_is_away_on_whatever_layer_its_window_is() {
        assert!(is_away(true, 0));
        // A window kept in front of the others, and a menu.
        assert!(is_away(true, 3));
        assert!(is_away(true, 101));
    }

    #[test]
    fn a_click_on_the_desktop_the_dock_or_the_menu_bar_is_away() {
        assert!(is_away(false, -2_147_483_603));
        assert!(is_away(false, 20));
        assert!(is_away(false, 24));
        assert!(is_away(false, 25));
    }

    #[test]
    fn a_click_on_what_macos_shows_over_the_work_is_not_away() {
        assert!(!is_away(false, 0));
        assert!(!is_away(false, 3));
        assert!(!is_away(false, 101));
        assert!(!is_away(false, 2_147_483_628));
    }
}
