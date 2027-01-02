//! What the user does outside the card while it is there: what they press, whether they type,
//! and which app they go to. All of it is told on the main thread.

use crate::support::placement::Point;

/// What the user does.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum What {
    /// An app came to the front: the one with the text, or another.
    AppCame(bool),
    /// A window of Hako has the keyboard now, or none has it any more.
    InHako(bool),
    /// A button of the mouse went down outside the card.
    Down(Point),
    Up,
    /// The wheel was turned in another app, by that many points.
    Turned(Point, f64),
    /// A key was pressed in another app.
    Typed,
    /// The app with the text ended.
    AppGone,
}

pub use imp::Hands;

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::Cell;
    use std::ptr::NonNull;
    use std::rc::Rc;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{
        NSEvent, NSEventMask, NSEventType, NSScreen, NSWindowDidBecomeKeyNotification,
        NSWindowDidResignKeyNotification, NSWorkspaceDidActivateApplicationNotification,
        NSWorkspaceDidTerminateApplicationNotification,
    };
    use objc2_core_graphics::{CGEvent, CGEventField};
    use objc2_foundation::NSNotificationCenter;

    use super::What;
    use crate::features::translation::card::PANEL;
    use crate::support::placement::Point;
    use crate::support::system::Hearing;

    /// Tells until it is dropped, on the main thread.
    pub struct Hands {
        _hears: [Hearing; 4],
        monitors: Vec<Retained<AnyObject>>,
    }

    // SAFETY: it is made, used and dropped on the main thread alone.
    unsafe impl Send for Hands {}

    impl Hands {
        /// For a card on a text in the app with the number of its process.
        pub fn watch(process: i32, tell: impl Fn(What) + 'static) -> Hands {
            let tell = Rc::new(tell);
            let of_apps = Rc::clone(&tell);
            let of_its_end = Rc::clone(&tell);
            // SAFETY: the names are constants of AppKit.
            let (came, ended, given, lost) = unsafe {
                (
                    NSWorkspaceDidActivateApplicationNotification,
                    NSWorkspaceDidTerminateApplicationNotification,
                    NSWindowDidBecomeKeyNotification,
                    NSWindowDidResignKeyNotification,
                )
            };
            let apps = Hearing::of_apps(came, move |app| {
                let is_it = app.is_some_and(|app| app.processIdentifier() == process);
                of_apps(What::AppCame(is_it));
            });

            let ends = Hearing::of_apps(ended, move |app| {
                if app.is_some_and(|app| app.processIdentifier() == process) {
                    of_its_end(What::AppGone);
                }
            });

            // From one window to another, the first loses it before the other has it.
            let [given, lost] = [(given, true), (lost, false)].map(|(name, is_in_hako)| {
                let tell = Rc::clone(&tell);
                let center = NSNotificationCenter::defaultCenter();
                Hearing::start(center, name, None, move |_| tell(What::InHako(is_in_hako)))
            });

            // One that went down in the card comes up for it, wherever that is.
            let is_down = Rc::new(Cell::new(false));
            let hear = move |event: &NSEvent| {
                let what = match event.r#type() {
                    NSEventType::KeyDown if is_from_hako(event) => return,
                    NSEventType::KeyDown => What::Typed,
                    NSEventType::ScrollWheel => What::Turned(pointer(), points(event)),
                    NSEventType::LeftMouseDown
                    | NSEventType::RightMouseDown
                    | NSEventType::OtherMouseDown => {
                        is_down.set(true);
                        What::Down(pointer())
                    }
                    _ if is_down.take() => What::Up,
                    _ => return,
                };
                tell(what);
            };
            let hear = Rc::new(hear);
            let pressed = NSEventMask::LeftMouseDown
                | NSEventMask::RightMouseDown
                | NSEventMask::OtherMouseDown
                | NSEventMask::LeftMouseUp
                | NSEventMask::RightMouseUp
                | NSEventMask::OtherMouseUp;
            let elsewhere = Rc::clone(&hear);
            let elsewhere = RcBlock::new(move |event: NonNull<NSEvent>| {
                // SAFETY: AppKit passes the event, valid for the call.
                elsewhere(unsafe { event.as_ref() });
            });
            let here = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
                // SAFETY: as above.
                if !is_for_the_card(unsafe { event.as_ref() }) {
                    hear(unsafe { event.as_ref() });
                }
                event.as_ptr()
            });
            let others = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
                pressed | NSEventMask::KeyDown | NSEventMask::ScrollWheel,
                &elsewhere,
            );
            // SAFETY: the block gives back the event that it was given.
            let own =
                unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(pressed, &here) };
            if others.is_none() || own.is_none() {
                log::error!("macOS does not tell what is pressed outside the card");
            }
            Hands {
                _hears: [apps, ends, given, lost],
                monitors: others.into_iter().chain(own).collect(),
            }
        }
    }

    impl Drop for Hands {
        fn drop(&mut self) {
            for monitor in &self.monitors {
                // SAFETY: it is what adding the monitor returned.
                unsafe { NSEvent::removeMonitor(monitor) };
            }
        }
    }

    fn is_for_the_card(event: &NSEvent) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let window = event.window(mtm);
        window.is_some_and(|window| PANEL.window().is_ok_and(|panel| panel == window))
    }

    /// Whether Hako pressed the key itself, as to copy or to paste.
    fn is_from_hako(event: &NSEvent) -> bool {
        event.CGEvent().is_some_and(|event| {
            let from =
                CGEvent::integer_value_field(Some(&event), CGEventField::EventSourceUnixProcessID);
            from == i64::from(std::process::id())
        })
    }

    /// How far a turn of the wheel has what is under the pointer go down.
    fn points(event: &NSEvent) -> f64 {
        event.CGEvent().map_or(0.0, |event| {
            CGEvent::double_value_field(Some(&event), CGEventField::ScrollWheelEventPointDeltaAxis1)
        })
    }

    /// Where the pointer is, in points from the top left corner of the primary display.
    /// AppKit counts from its bottom left.
    pub fn pointer() -> Point {
        let at = NSEvent::mouseLocation();
        let primary = MainThreadMarker::new()
            .and_then(|mtm| NSScreen::screens(mtm).firstObject())
            .map_or(0.0, |screen| screen.frame().size.height);
        Point {
            x: at.x,
            y: primary - at.y,
        }
    }
}

// Linux builds are for checking and testing the code.
#[cfg(not(target_os = "macos"))]
mod imp {
    use super::What;

    pub struct Hands;

    impl Hands {
        pub fn watch(_process: i32, _tell: impl Fn(What) + 'static) -> Hands {
            Hands
        }
    }
}
