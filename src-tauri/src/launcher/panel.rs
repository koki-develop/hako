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

/// How the user left the launcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Left {
    /// For something else that has the keyboard, or is about to take it.
    ForAnApp,
    /// For nothing that takes the keyboard, such as the Dock or the menu bar.
    ForNoApp,
}

/// Whose window a click went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Owner {
    /// An app with a Dock icon, or the one in front.
    App,
    Dock,
    Other,
}

/// How a click on a window of another process leaves the launcher, or `None`
/// when it does not: on what macOS shows over the work at hand, such as the
/// candidates of an input method, the tools of a screenshot or a notification.
/// Some of those are on the layers of the Dock and the menu bar, so it takes
/// more than the layer to tell them apart. `plain` is a click with the main
/// button and without ⌘: any other leaves the app it is on where it is.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn left_by_click(owner: Owner, layer: i64, in_the_menu_bar: bool, plain: bool) -> Option<Left> {
    match owner {
        Owner::App if plain => Some(Left::ForAnApp),
        Owner::App | Owner::Dock => Some(Left::ForNoApp),
        // The wallpaper is on layers below those of apps.
        Owner::Other if layer < 0 || in_the_menu_bar => Some(Left::ForNoApp),
        Owner::Other => None,
    }
}

/// Whether the launcher keeps a key pressed with ⌘ alone from the menu of
/// Hako: ⌘Q and ⌘H, which quit and hide Hako in its other windows, are pressed
/// by mistake in the launcher, or for the app under it. `key` is what the key
/// types while ⌘ is held.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn keeps_from_the_menu(key: &str) -> bool {
    ["q", "h"].iter().any(|kept| key.eq_ignore_ascii_case(kept))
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
        NSEventModifierFlags, NSEventType, NSFloatingWindowLevel, NSPanel, NSResponder,
        NSRunningApplication, NSScreen, NSUserInterfaceItemIdentification, NSView, NSWindow,
        NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowDidResignKeyNotification,
        NSWindowLevel, NSWindowStyleMask,
    };
    use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType, CGPoint, CGRect};
    use objc2_core_graphics::{
        CGEvent, CGEventField, CGRectContainsPoint, CGRectMakeWithDictionaryRepresentation,
        CGWindowID, CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID,
        kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerPID,
    };
    use objc2_foundation::{
        NSNotification, NSNotificationCenter, NSObjectNSDelayedPerforming, NSPoint, ns_string,
    };
    use tauri::WebviewWindow;

    use super::{Left, Owner, keeps_from_the_menu, left_by_click};

    /// Over the windows other apps keep in front of the rest, which are on
    /// `NSFloatingWindowLevel`, and under the Dock. No other window of Hako is
    /// on it.
    const LEVEL: NSWindowLevel = NSFloatingWindowLevel + 2;

    /// `kCGMainMenuWindowLevel` and `kCGStatusWindowLevel`.
    const MENU_BAR_LAYER: i64 = 24;
    const MENU_BAR_ICON_LAYER: i64 = 25;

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

            /// macOS asks the window with the keyboard for each shortcut
            /// before it looks for it in the menu.
            #[unsafe(method(performKeyEquivalent:))]
            fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
                // SAFETY: this is the method of NSWindow, with the argument it
                // was called with here.
                is_kept(event)
                    || unsafe { msg_send![super(self), performKeyEquivalent: event] }
            }
        }
    );

    fn is_kept(event: &NSEvent) -> bool {
        let modifiers = event.modifierFlags()
            & (NSEventModifierFlags::Command
                | NSEventModifierFlags::Control
                | NSEventModifierFlags::Option
                | NSEventModifierFlags::Shift);
        modifiers == NSEventModifierFlags::Command
            && event
                .charactersByApplyingModifiers(NSEventModifierFlags::Command)
                .is_some_and(|key| keeps_from_the_menu(&key.to_string()))
    }

    struct Launcher {
        panel: Retained<LauncherPanel>,
        left: Rc<dyn Fn(Left)>,
        /// What hears the clicks on other apps, while the launcher shows.
        clicks: RefCell<Option<Retained<AnyObject>>>,
    }

    thread_local! {
        /// Set on the main thread alone, once, and kept until Hako quits.
        static LAUNCHER: OnceCell<Launcher> = const { OnceCell::new() };
    }

    /// Makes the panel and moves what the window shows into it. `left` is
    /// called on the main thread each time the user leaves the launcher, and
    /// with how: when it loses the keyboard, and when they click away from it.
    /// A click on the app in front does not take the keyboard, as that app is
    /// in front already, so it is heard of on its own.
    pub fn make(window: &WebviewWindow, left: impl Fn(Left) + 'static) -> Result<(), String> {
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

        let left: Rc<dyn Fn(Left)> = Rc::new(left);
        let lost = Rc::clone(&left);
        let lost = RcBlock::new(move |_: NonNull<NSNotification>| lost(Left::ForAnApp));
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
            launcher.panel.setIgnoresMouseEvents(false);
            launcher.panel.setAlphaValue(1.0);
        })
    }

    pub fn is_visible() -> Result<bool, String> {
        with(|launcher| launcher.panel.isVisible() && launcher.panel.alphaValue() > 0.0)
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

    /// TRIAL
    pub fn seen() -> Result<(), String> {
        with(|launcher| {
            launcher.panel.setIgnoresMouseEvents(false);
            launcher.panel.setAlphaValue(1.0);
        })
    }

    /// TRIAL
    pub fn after_drawing(webview: &tauri::webview::PlatformWebview, then: impl FnOnce() + 'static) {
        let then = RefCell::new(Some(then));
        let block = RcBlock::new(move || {
            if let Some(then) = then.borrow_mut().take() {
                then();
            }
        });
        // SAFETY: Tauri hands out its WKWebView, on the main thread.
        unsafe {
            let webview: &AnyObject = &*webview.inner().cast();
            let _: () = msg_send![webview, _doAfterNextPresentationUpdate: &*block];
        }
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
    fn hear_clicks_away(left: Rc<dyn Fn(Left)>) -> Option<Retained<AnyObject>> {
        let clicked = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: AppKit passes the event, valid for the call.
            let event = unsafe { event.as_ref() };
            let how = match clicked(event) {
                Some(click) => {
                    let plain = event.r#type() == NSEventType::LeftMouseDown
                        && !event
                            .modifierFlags()
                            .contains(NSEventModifierFlags::Command);
                    left_by_click(click.owner, click.layer, click.in_the_menu_bar, plain)
                }
                None => Some(Left::ForNoApp),
            };
            if let Some(how) = how {
                left(how);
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

    struct Click {
        owner: Owner,
        layer: i64,
        in_the_menu_bar: bool,
    }

    /// The window a click went to, or `None` when macOS does not say.
    fn clicked(event: &NSEvent) -> Option<Click> {
        let event = event.CGEvent()?;
        let id = CGEvent::integer_value_field(
            Some(&event),
            CGEventField::MouseEventWindowUnderMousePointerThatCanHandleThisEvent,
        );
        let id = CGWindowID::try_from(id).ok().filter(|id| *id != 0)?;
        let window = listed(CGWindowListOption::OptionIncludingWindow, id).pop()?;
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(window.pid);
        let owner = match app {
            Some(app)
                if app.activationPolicy() == NSApplicationActivationPolicy::Regular
                    || app.isActive() =>
            {
                Owner::App
            }
            Some(app)
                if app
                    .bundleIdentifier()
                    .is_some_and(|id| id.isEqualToString(ns_string!("com.apple.dock"))) =>
            {
                Owner::Dock
            }
            _ => Owner::Other,
        };
        Some(Click {
            owner,
            layer: window.layer,
            in_the_menu_bar: matches!(window.layer, MENU_BAR_LAYER | MENU_BAR_ICON_LAYER)
                && is_in_the_menu_bar(CGEvent::location(Some(&event))),
        })
    }

    /// Whether the point is in the menu bar of a display. The window server
    /// draws it, which is no app; other processes have windows on its layer
    /// that are not in it, as the tools of a screenshot do.
    fn is_in_the_menu_bar(point: CGPoint) -> bool {
        listed(CGWindowListOption::OptionOnScreenOnly, kCGNullWindowID)
            .iter()
            .any(|window| {
                window.layer == MENU_BAR_LAYER
                    && CGRectContainsPoint(window.frame, point)
                    && NSRunningApplication::runningApplicationWithProcessIdentifier(window.pid)
                        .is_none()
            })
    }

    /// A window as the window server lists it, of whichever process.
    struct Listed {
        pid: i32,
        layer: i64,
        frame: CGRect,
    }

    fn listed(option: CGWindowListOption, relative_to: CGWindowID) -> Vec<Listed> {
        let Some(windows) = CGWindowListCopyWindowInfo(option, relative_to) else {
            return Vec::new();
        };
        // SAFETY: this function returns an array of dictionaries, whose keys
        // are strings.
        let windows = unsafe { windows.cast_unchecked::<CFDictionary<CFString, CFType>>() };
        windows
            .iter()
            .filter_map(|window| {
                let number = |key: &CFString| window.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
                // SAFETY: the keys are constants of Core Graphics.
                let (pid, layer, bounds) = unsafe {
                    (
                        number(kCGWindowOwnerPID)?,
                        number(kCGWindowLayer)?,
                        window.get(kCGWindowBounds)?,
                    )
                };
                let mut frame = CGRect::default();
                // SAFETY: the dictionary is read as a rectangle, and the
                // rectangle it is written to lives until after the call.
                let read = unsafe {
                    CGRectMakeWithDictionaryRepresentation(
                        bounds.downcast_ref::<CFDictionary>(),
                        &mut frame,
                    )
                };
                read.then_some(Listed {
                    pid: i32::try_from(pid).ok()?,
                    layer,
                    frame,
                })
            })
            .collect()
    }
}

/// Linux builds are for checking and testing the code, and have no panel.
#[cfg(not(target_os = "macos"))]
mod imp {
    use tauri::WebviewWindow;

    use super::Left;

    pub fn make(_window: &WebviewWindow, _left: impl Fn(Left) + 'static) -> Result<(), String> {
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

    pub fn seen() -> Result<(), String> {
        Ok(())
    }

    pub fn after_drawing(
        _webview: &tauri::webview::PlatformWebview,
        _then: impl FnOnce() + 'static,
    ) {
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
    after_drawing, hide, hide_unseen, is_visible, make, place, redraw_shadow, seen, set_height,
    show, show_unseen, width,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_an_app_leaves_for_it_on_whatever_layer_its_window_is() {
        for layer in [0, 3, 25, 101] {
            assert_eq!(
                left_by_click(Owner::App, layer, false, true),
                Some(Left::ForAnApp)
            );
        }
    }

    #[test]
    fn a_click_that_leaves_an_app_where_it_is_leaves_for_no_app() {
        assert_eq!(
            left_by_click(Owner::App, 0, false, false),
            Some(Left::ForNoApp)
        );
    }

    #[test]
    fn a_click_on_the_wallpaper_the_dock_or_the_menu_bar_leaves_for_no_app() {
        for (owner, layer, in_the_menu_bar) in [
            (Owner::Other, -2_147_483_624, false),
            (Owner::Dock, 20, false),
            (Owner::Other, 24, true),
            (Owner::Other, 25, true),
        ] {
            assert_eq!(
                left_by_click(owner, layer, in_the_menu_bar, true),
                Some(Left::ForNoApp)
            );
        }
    }

    #[test]
    fn keeps_quitting_and_hiding_from_the_menu_and_no_other_shortcut() {
        for key in ["q", "Q", "h", "H"] {
            assert!(keeps_from_the_menu(key), "{key}");
        }
        for key in [",", "v", "w", "m", "a", ""] {
            assert!(!keeps_from_the_menu(key), "{key}");
        }
    }

    /// The tools of a screenshot have a window on the layer of the menu bar.
    #[test]
    fn a_click_on_what_macos_shows_over_the_work_leaves_the_launcher_showing() {
        for layer in [0, 3, 20, 24, 25, 101, 1499] {
            assert_eq!(left_by_click(Owner::Other, layer, false, true), None);
        }
    }
}
