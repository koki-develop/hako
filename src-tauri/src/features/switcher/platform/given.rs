//! The keys Hako is given while the list has the keyboard. All of it on the main thread.

use std::cell::RefCell;
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags};

use crate::base::hotkey::key::Hotkey;
use crate::features::switcher::flow::Repeat;
use crate::features::switcher::keys::Key;

thread_local! {
    static HEARING: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

/// Calls `given` for each key of the switcher until [`stop_hearing`], before the page has
/// it. The page has none of them, nor of the others.
pub fn hear(hotkey: Hotkey, given: impl Fn(Key) + 'static) {
    stop_hearing();
    let given = Rc::new(given);
    let heard = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: AppKit passes the event, valid for the call.
        let event = unsafe { event.as_ref() };
        // The switcher repeats a key that is held down itself.
        if !event.isARepeat()
            && let Some(key) = Key::of(pressed(event), hotkey)
        {
            // It can stop the hearing, and the block goes with that.
            let given = Rc::clone(&given);
            given(key);
        }
        ptr::null_mut()
    });
    // SAFETY: the block returns null, which AppKit takes for a key nobody is to have.
    let hearing = unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &heard)
    };
    if hearing.is_none() {
        log::error!("macOS does not give Hako the keys of the switcher");
    }
    HEARING.set(hearing);
}

pub fn stop_hearing() {
    if let Some(hearing) = HEARING.take() {
        // SAFETY: it is what adding the monitor returned.
        unsafe { NSEvent::removeMonitor(&hearing) };
    }
}

fn pressed(event: &NSEvent) -> Hotkey {
    let held = event.modifierFlags();
    Hotkey {
        key: event.keyCode(),
        control: held.contains(NSEventModifierFlags::Control),
        option: held.contains(NSEventModifierFlags::Option),
        shift: held.contains(NSEventModifierFlags::Shift),
        command: held.contains(NSEventModifierFlags::Command),
    }
}

/// How the user has macOS repeat a key.
pub fn repeat() -> Repeat {
    // It can be set to never, and to no time at all.
    const NEVER: Duration = Duration::from_secs(3600);
    const AT_LEAST: Duration = Duration::from_millis(15);
    let of =
        |seconds: f64| Duration::try_from_secs_f64(seconds).map_or(NEVER, |wait| wait.min(NEVER));
    Repeat {
        after: of(NSEvent::keyRepeatDelay()),
        every: of(NSEvent::keyRepeatInterval()).max(AT_LEAST),
    }
}
