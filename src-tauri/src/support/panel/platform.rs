//! The panel itself, which only macOS has.

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::ptr::NonNull;
    use std::rc::Rc;
    use std::time::Duration;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSAnimatablePropertyContainer, NSAnimationContext, NSApplication,
        NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSEvent, NSEventMask,
        NSEventModifierFlags, NSEventType, NSFloatingWindowLevel, NSPanel, NSResponder,
        NSRunningApplication, NSScreen, NSUserInterfaceItemIdentification, NSView, NSWindow,
        NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowDidResignKeyNotification,
        NSWindowStyleMask,
    };
    use objc2_core_foundation::CGPoint;
    use objc2_core_graphics::{
        CGEvent, CGEventField, CGRectContainsPoint, CGWindowID, CGWindowListOption, kCGNullWindowID,
    };
    use objc2_foundation::{
        NSNotificationCenter, NSObjectNSDelayedPerforming, NSPoint, NSRect, NSSize, NSString,
        ns_string,
    };
    use tauri::WebviewWindow;

    use crate::support::panel::{
        Left, Owner, Panel, can_have_keyboard, keeps_from_the_menu, left_by_click,
    };
    use crate::support::placement::Frame;
    use crate::support::system::{Hearing, listed};

    /// `kCGMainMenuWindowLevel` and `kCGStatusWindowLevel`.
    const MENU_BAR_LAYER: i64 = 24;
    const MENU_BAR_ICON_LAYER: i64 = 25;

    define_class!(
        // SAFETY: NSPanel asks nothing of a subclass, and this one does not
        // implement Drop.
        #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "HakoPanel"]
        #[ivars = Ivars]
        struct KeyPanel;

        impl KeyPanel {
            /// A window without a title bar takes no keyboard by itself.
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key_window(&self) -> bool {
                can_have_keyboard(self.ivars().takes_keyboard.get(), self.alphaValue())
            }

            /// The main window is the one the user works in, which a panel
            /// is not.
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

    struct Ivars {
        takes_keyboard: Cell<bool>,
    }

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

    struct Made {
        panel: Retained<KeyPanel>,
        left: Rc<dyn Fn(Left)>,
        /// Tells when the panel loses the keyboard.
        _hearing: Hearing,
        /// The page, when the panel shows a part of it alone.
        #[cfg(feature = "claude-code")]
        cropped: RefCell<Option<Retained<NSView>>>,
        /// What holds the material behind the page.
        body: RefCell<Option<Retained<NSView>>>,
        /// What hears the clicks on other apps, while the panel shows.
        clicks: RefCell<Option<Retained<AnyObject>>>,
    }

    impl Made {
        /// Makes the body that large, in points, with `below` points under it, and
        /// the panel around both. Its top left corner stays where it is.
        fn resize(&self, width: f64, height: f64, below: f64) {
            // Before the panel, which is then drawn with it. It is counted from the
            // bottom, and stays there as the panel changes.
            if let Some(body) = &*self.body.borrow() {
                body.setFrame(NSRect::new(
                    NSPoint::new(0.0, below),
                    NSSize::new(width, height),
                ));
            }
            let mut frame = self.panel.frame();
            frame.origin.y += frame.size.height - (height + below);
            frame.size = NSSize::new(width, height + below);
            self.panel.setFrame_display(frame, true);
        }
    }

    thread_local! {
        /// The panels by their label. Used on the main thread alone.
        static MADE: RefCell<HashMap<&'static str, Rc<Made>>> = RefCell::default();
    }

    impl Panel {
        /// Makes the panel with nothing in it. `left` is called on the main thread
        /// each time the user leaves the panel, and with how: when it loses the
        /// keyboard, and when they click away from it. A click on the app in front
        /// does not take the keyboard, as that app is in front already, so it is
        /// heard of on its own.
        pub fn make_empty(self, left: impl Fn(Left) + 'static) -> Result<(), String> {
            let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
            if MADE.with_borrow(|all| all.contains_key(self.label)) {
                return Err(format!("the {} has its panel already", self.label));
            }
            let panel = KeyPanel::alloc(mtm).set_ivars(Ivars {
                takes_keyboard: Cell::new(self.takes_keyboard),
            });
            // SAFETY: this is the initializer NSPanel inherits from NSWindow, with
            // arguments of the types it takes.
            let panel: Retained<KeyPanel> = unsafe {
                msg_send![
                    super(panel),
                    initWithContentRect: NSRect::ZERO,
                    styleMask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                    backing: NSBackingStoreType::Buffered,
                    defer: false,
                ]
            };
            // SAFETY: the panel is kept here, so closing it must not release it.
            unsafe { panel.setReleasedWhenClosed(false) };
            panel.setLevel(NSFloatingWindowLevel + self.above_floating);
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
            panel.setIdentifier(Some(&NSString::from_str(self.label)));

            let left: Rc<dyn Fn(Left)> = Rc::new(left);
            let lost = Rc::clone(&left);
            // SAFETY: the name is a constant of AppKit.
            let lost_keyboard = unsafe { NSWindowDidResignKeyNotification };
            let hearing = Hearing::start(
                NSNotificationCenter::defaultCenter(),
                lost_keyboard,
                Some(&panel),
                move |_| lost(Left::ForAnApp),
            );
            let made = Made {
                panel,
                left,
                _hearing: hearing,
                #[cfg(feature = "claude-code")]
                cropped: RefCell::new(None),
                body: RefCell::new(None),
                clicks: RefCell::new(None),
            };
            MADE.with_borrow_mut(|all| all.insert(self.label, Rc::new(made)));
            Ok(())
        }

        /// Makes the panel, where the window is and as large, and moves what the
        /// window shows into it. `left` is called as [`Panel::make_empty`] says.
        pub fn move_in(
            self,
            window: &WebviewWindow,
            left: impl Fn(Left) + 'static,
        ) -> Result<(), String> {
            let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
            let pointer = window.ns_window().map_err(|error| error.to_string())?;
            // SAFETY: Tauri hands out the NSWindow it made, which is there
            // as long as the window; retaining it keeps it for as long as it is used here.
            let tauris = unsafe { Retained::retain(pointer.cast::<NSWindow>()) }
                .ok_or_else(|| format!("the {} has no NSWindow", self.label))?;
            let content = tauris
                .contentView()
                .ok_or_else(|| format!("the window of the {} has no content view", self.label))?;
            self.make_empty(left)?;
            self.with(|made| {
                let panel = &made.panel;
                panel.setFrame_display(tauris.frame(), false);
                panel.setTitle(&tauris.title());
                let responder = tauris.firstResponder();
                // Tauri counts on its window having a content view.
                tauris.setContentView(Some(&NSView::new(mtm)));
                panel.setContentView(Some(&content));
                panel.makeFirstResponder(responder.as_deref());
            })
        }

        /// The same, for a panel that shows a part of its page alone, which [`Panel::crop`]
        /// says. The page is as large as the window from then on.
        #[cfg(feature = "claude-code")]
        pub fn move_in_cropped(
            self,
            window: &WebviewWindow,
            left: impl Fn(Left) + 'static,
        ) -> Result<(), String> {
            self.move_in(window, left)?;
            self.with(|made| {
                let panel = &made.panel;
                let page = panel.contentView()?;
                let responder = panel.firstResponder();
                panel.setContentView(Some(&NSView::new(panel.mtm())));
                page.setAutoresizingMask(objc2_app_kit::NSAutoresizingMaskOptions::ViewNotSizable);
                panel.contentView()?.addSubview(&page);
                panel.makeFirstResponder(responder.as_deref());
                *made.cropped.borrow_mut() = Some(page);
                Some(())
            })?
            .ok_or_else(|| format!("the panel of the {} has no content view", self.label))
        }

        /// Puts the panel at `frame`, in points from the top left corner of the primary
        /// display, where it shows its page from `from` points below the top of the page on.
        #[cfg(feature = "claude-code")]
        pub fn crop(self, frame: Frame, from: f64) -> Result<(), String> {
            let primary = primary_height()?;
            self.with(|made| {
                let size = NSSize::new(frame.width, frame.height);
                let origin = NSPoint::new(frame.x, primary - frame.y - frame.height);
                if let Some(page) = &*made.cropped.borrow() {
                    // It is counted from the bottom.
                    let under = page.frame().size.height - from - frame.height;
                    page.setFrameOrigin(NSPoint::new(0.0, -under));
                }
                made.panel.setFrame_display(NSRect::new(origin, size), true);
            })
        }

        /// Moves the panel to where the frame is, which is as large as it.
        #[cfg(feature = "claude-code")]
        pub fn move_to(self, frame: Frame) -> Result<(), String> {
            let origin = NSPoint::new(frame.x, primary_height()? - frame.y - frame.height);
            self.with(|made| made.panel.setFrameOrigin(origin))
        }

        /// Gives the page back to its window, and ends the panel, which hides.
        #[cfg(feature = "claude-code")]
        pub fn move_out(self, window: &WebviewWindow) -> Result<(), String> {
            let pointer = window.ns_window().map_err(|error| error.to_string())?;
            // SAFETY: Tauri hands out the NSWindow it made, which is there as long as the
            // window.
            let tauris = unsafe { Retained::retain(pointer.cast::<NSWindow>()) }
                .ok_or_else(|| format!("the {} has no NSWindow", self.label))?;
            self.hide()?;
            let made = MADE.with_borrow_mut(|all| all.remove(self.label));
            let made = made.ok_or_else(|| format!("the {} has no panel", self.label))?;
            let page = made.cropped.take().or_else(|| made.panel.contentView());
            made.panel
                .setContentView(Some(&NSView::new(made.panel.mtm())));
            tauris.setContentView(page.as_deref());
            Ok(())
        }

        /// What `f` calls may come back here, as hiding the panel does.
        fn with<R>(self, f: impl FnOnce(&Made) -> R) -> Result<R, String> {
            let made = MADE.with_borrow(|all| all.get(self.label).map(Rc::clone));
            made.map(|made| f(&made))
                .ok_or_else(|| format!("the {} has no panel on this thread", self.label))
        }

        /// What the panel shows: the page and the material behind it.
        pub fn content(self) -> Result<Retained<NSView>, String> {
            self.with(|made| made.panel.contentView())?
                .ok_or_else(|| format!("the panel of the {} has no content view", self.label))
        }

        /// Has the material end with the body of the panel from here on.
        pub fn set_body(self, body: Retained<NSView>) -> Result<(), String> {
            self.with(|made| {
                *made.body.borrow_mut() = Some(body);
                made.panel.invalidateShadow();
            })
        }

        /// The panel itself, which macOS tells of losing the keyboard.
        pub fn window(self) -> Result<Retained<NSWindow>, String> {
            self.with(|made| Retained::into_super(Retained::into_super(made.panel.clone())))
        }

        pub fn has_keyboard(self) -> Result<bool, String> {
            self.with(|made| made.panel.isKeyWindow())
        }

        /// Whether the panel can have the keyboard from here on.
        #[cfg(feature = "claude-code")]
        pub fn set_takes_keyboard(self, takes: bool) -> Result<(), String> {
            self.with(|made| made.panel.ivars().takes_keyboard.set(takes))
        }

        /// Gives the keyboard to the panel, which shows already.
        pub fn take_keyboard(self) -> Result<(), String> {
            self.with(|made| made.panel.makeKeyWindow())
        }

        /// Has the page take what an input method is composing in it as typed.
        pub fn end_composition(self) -> Result<(), String> {
            self.with(|made| end_composition(&made.panel))
        }

        /// Pastes what is on the clipboard where the keyboard of the page is, as ⌘V
        /// does there.
        pub fn paste(self) -> Result<(), String> {
            let pasted = self.with(|made| {
                let responder = made.panel.firstResponder()?;
                if !responder.respondsToSelector(sel!(paste:)) {
                    return None;
                }
                // SAFETY: the responder has the method, which takes who sent it,
                // or nil.
                let () = unsafe { msg_send![&*responder, paste: None::<&AnyObject>] };
                Some(())
            })?;
            pasted.ok_or_else(|| format!("the page of the {} takes no paste", self.label))
        }

        /// Shows the panel and gives it the keyboard, also when it is there out of
        /// sight. What an input method composes in the window of Hako that had it is
        /// taken as typed first, as macOS sees to between apps alone.
        pub fn show(self) -> Result<(), String> {
            self.with(|made| {
                let had_keyboard = NSApplication::sharedApplication(made.panel.mtm()).keyWindow();
                if let Some(window) = had_keyboard.filter(|_| !made.panel.isKeyWindow()) {
                    end_composition(&window);
                }
                made.panel.setIgnoresMouseEvents(false);
                // In sight first: out of sight it can have no keyboard.
                made.panel.setAlphaValue(1.0);
                made.panel.makeKeyAndOrderFront(None);
                let mut clicks = made.clicks.borrow_mut();
                if clicks.is_none() {
                    *clicks = hear_clicks_away(self.label, Rc::clone(&made.left));
                }
            })
        }

        /// Hides the panel, also when it is there out of sight. The keyboard goes to the
        /// window of the app in front that had it. What an input method composes in the
        /// page is taken as typed first while it has the keyboard: left alone, the input
        /// method could type it into a window of Hako that gets the keyboard.
        pub fn hide(self) -> Result<(), String> {
            self.with(|made| {
                // Let go first: hiding the panel takes its keyboard, which calls
                // `left`, which may come back here.
                let clicks = made.clicks.borrow_mut().take();
                if let Some(clicks) = clicks {
                    // SAFETY: it is what adding the monitor returned.
                    unsafe { NSEvent::removeMonitor(&clicks) };
                }
                if made.panel.isKeyWindow() {
                    end_composition(&made.panel);
                }
                made.panel.orderOut(None);
            })
        }

        pub fn is_visible(self) -> Result<bool, String> {
            self.with(|made| made.panel.isVisible())
        }

        /// Puts the panel in front of the others but out of sight: clear, letting
        /// clicks through, and without the keyboard, so that its page draws
        /// without anyone seeing it.
        pub fn show_unseen(self) -> Result<(), String> {
            self.with(|made| {
                made.panel.setAlphaValue(0.0);
                made.panel.setIgnoresMouseEvents(true);
                made.panel.orderFrontRegardless();
            })
        }

        /// Has the panel appear within that time, which hears clicks from then on, and leaves
        /// the keyboard where it is.
        #[cfg(feature = "claude-code")]
        pub fn show_beside(self, within: Duration) -> Result<(), String> {
            self.with(|made| {
                made.panel.setIgnoresMouseEvents(false);
                made.panel.orderFrontRegardless();
            })?;
            self.fade(1.0, within)
        }

        /// Has the panel fade away within that time, which hears no clicks from then on. It is
        /// still to be hidden after that.
        #[cfg(feature = "claude-code")]
        pub fn fade_away(self, within: Duration) -> Result<(), String> {
            self.with(|made| made.panel.setIgnoresMouseEvents(true))?;
            self.fade(0.0, within)
        }

        /// Has the panel get as clear as `alpha` says within that time, from how clear
        /// it is now, in the place of what was changing that.
        pub fn fade(self, alpha: f64, within: Duration) -> Result<(), String> {
            self.with(|made| {
                let window: &NSWindow = &made.panel;
                NSAnimationContext::beginGrouping();
                NSAnimationContext::currentContext().setDuration(within.as_secs_f64());
                window.animator().setAlphaValue(alpha);
                NSAnimationContext::endGrouping();
            })
        }

        /// How wide the panel is, in points.
        pub fn width(self) -> Result<f64, String> {
            self.with(|made| made.panel.frame().size.width)
        }

        /// Where the panel is, in points from the top left corner of the primary display.
        pub fn frame(self) -> Result<Frame, String> {
            let primary = primary_height()?;
            self.with(|made| {
                let frame = made.panel.frame();
                Frame {
                    x: frame.origin.x,
                    y: primary - frame.origin.y - frame.size.height,
                    width: frame.size.width,
                    height: frame.size.height,
                }
            })
        }

        /// Puts the top left corner of the panel at a point, counted from the top
        /// left corner of the primary display. macOS counts from its bottom left.
        pub fn place(self, x: f64, y: f64) -> Result<(), String> {
            let point = NSPoint::new(x, primary_height()? - y);
            self.with(|made| made.panel.setFrameTopLeftPoint(point))
        }

        /// Makes the panel that large, in points, keeping its top left corner where it
        /// is.
        pub fn set_size(self, width: f64, height: f64) -> Result<(), String> {
            self.with(|made| made.resize(width, height, 0.0))
        }

        /// Makes the body of the panel as tall as `height`, in points, keeping its
        /// top edge where it is, with `below` points under it where the panel is
        /// clear.
        pub fn set_height(self, height: f64, below: f64) -> Result<(), String> {
            self.with(|made| made.resize(made.panel.frame().size.width, height, below))
        }

        /// Has macOS draw the panel's shadow again in the panel's shape, now and
        /// once more on the next turn of the run loop, as the shape it reads now
        /// may still be the one before the change.
        pub fn redraw_shadow(self) -> Result<(), String> {
            self.with(|made| {
                made.panel.invalidateShadow();
                let object: &NSObject = &made.panel;
                // SAFETY: `invalidateShadow` is a method of NSWindow that takes no
                // argument, and nothing is passed. The run loop keeps the panel
                // until it calls it.
                unsafe {
                    object.performSelector_withObject_afterDelay(sel!(invalidateShadow), None, 0.0);
                }
            })
        }
    }

    /// Has what the keyboard works on in the window take what an input method is composing
    /// there as typed. Both calls are needed: after the first alone, the input method types
    /// the text once more when the window next has the keyboard, and the second alone leaves
    /// it as it is. The second does nothing unless the window has the keyboard.
    fn end_composition(window: &NSWindow) {
        let Some(responder) = window.firstResponder() else {
            return;
        };
        if !responder.respondsToSelector(sel!(unmarkText))
            || !responder.respondsToSelector(sel!(inputContext))
        {
            return;
        }
        // SAFETY: both are methods of NSTextInputClient and NSResponder that take no
        // argument, which the responder has; the context is an object or nil, and has the
        // method it is sent.
        unsafe {
            let () = msg_send![&*responder, unmarkText];
            let context: Option<Retained<AnyObject>> = msg_send![&*responder, inputContext];
            if let Some(context) = context {
                let () = msg_send![&*context, discardMarkedText];
            }
        }
    }

    /// How tall the primary display is, which macOS counts from the bottom of.
    fn primary_height() -> Result<f64, String> {
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let primary = NSScreen::screens(mtm)
            .firstObject()
            .ok_or("no display is connected")?;
        Ok(primary.frame().size.height)
    }

    /// Calls `left` on each click away from the panel. macOS tells of the
    /// clicks on other apps, and needs no permission for it.
    fn hear_clicks_away(label: &str, left: Rc<dyn Fn(Left)>) -> Option<Retained<AnyObject>> {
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
            log::error!("macOS does not tell the {label} of the clicks on other apps");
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
}

/// Linux builds are for checking and testing the code, and have no panel.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::time::Duration;

    use tauri::WebviewWindow;

    use crate::support::panel::{Left, Panel};
    use crate::support::placement::Frame;

    impl Panel {
        pub fn move_in(
            self,
            _window: &WebviewWindow,
            _left: impl Fn(Left) + 'static,
        ) -> Result<(), String> {
            Ok(())
        }

        #[cfg(feature = "claude-code")]
        pub fn move_in_cropped(
            self,
            _window: &WebviewWindow,
            _left: impl Fn(Left) + 'static,
        ) -> Result<(), String> {
            Ok(())
        }

        #[cfg(feature = "claude-code")]
        pub fn crop(self, _frame: Frame, _from: f64) -> Result<(), String> {
            Ok(())
        }

        #[cfg(feature = "claude-code")]
        pub fn move_to(self, _frame: Frame) -> Result<(), String> {
            Ok(())
        }

        #[cfg(feature = "claude-code")]
        pub fn move_out(self, _window: &WebviewWindow) -> Result<(), String> {
            Ok(())
        }

        #[cfg(feature = "claude-code")]
        pub fn show_beside(self, _within: Duration) -> Result<(), String> {
            Ok(())
        }

        #[cfg(feature = "claude-code")]
        pub fn fade_away(self, _within: Duration) -> Result<(), String> {
            Ok(())
        }

        #[cfg(feature = "claude-code")]
        pub fn set_takes_keyboard(self, _takes: bool) -> Result<(), String> {
            Ok(())
        }

        pub fn has_keyboard(self) -> Result<bool, String> {
            Ok(false)
        }

        pub fn take_keyboard(self) -> Result<(), String> {
            Ok(())
        }

        pub fn end_composition(self) -> Result<(), String> {
            Ok(())
        }

        pub fn paste(self) -> Result<(), String> {
            Ok(())
        }

        pub fn show(self) -> Result<(), String> {
            Ok(())
        }

        pub fn hide(self) -> Result<(), String> {
            Ok(())
        }

        pub fn is_visible(self) -> Result<bool, String> {
            Ok(false)
        }

        pub fn show_unseen(self) -> Result<(), String> {
            Ok(())
        }

        pub fn fade(self, _alpha: f64, _within: Duration) -> Result<(), String> {
            Ok(())
        }

        pub fn width(self) -> Result<f64, String> {
            Ok(0.0)
        }

        pub fn frame(self) -> Result<Frame, String> {
            Ok(Frame {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            })
        }

        pub fn place(self, _x: f64, _y: f64) -> Result<(), String> {
            Ok(())
        }

        pub fn set_size(self, _width: f64, _height: f64) -> Result<(), String> {
            Ok(())
        }

        pub fn set_height(self, _height: f64, _below: f64) -> Result<(), String> {
            Ok(())
        }

        pub fn redraw_shadow(self) -> Result<(), String> {
            Ok(())
        }
    }
}
