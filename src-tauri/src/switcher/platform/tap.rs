//! The keys as they are pressed, in whichever app, from the press of the hotkey to the
//! switch and at no other time. It only listens: the app that has the keyboard gets
//! them as always. Those that are not the switcher's go no further than here.

use std::cell::OnceCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;

use objc2_core_foundation::{
    CFMachPort, CFRetained, CFRunLoop, CFRunLoopRunResult, kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
};

use super::thread::Waiting;
use crate::hotkey::key::Hotkey;
use crate::switcher::keys::{Heard, Key, are_held};

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    /// Whether an app has macOS keep the keys from all others, as for a password.
    safe fn IsSecureEventInputEnabled() -> u8;
}

/// Tells of the keys until it is dropped.
pub struct Tap {
    over: Arc<AtomicBool>,
    thread: Waiting,
}

impl Drop for Tap {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        self.thread.look_up();
    }
}

/// What the thread of the tap goes by.
struct Listening {
    hotkey: Hotkey,
    heard: Box<dyn Fn(Heard)>,
    port: OnceCell<CFRetained<CFMachPort>>,
}

impl Tap {
    /// Once this returns, no key goes unheard. `heard` runs on a thread of the tap. What
    /// it passes on is to go away with the tap, or it would count in the next list.
    /// `None` when macOS does not let Hako listen. It asks the user for the permission
    /// then, so only with it.
    pub fn open(hotkey: Hotkey, heard: impl Fn(Heard) + Send + 'static) -> Option<Tap> {
        let over = Arc::new(AtomicBool::new(false));
        let is_over = Arc::clone(&over);
        let (ready, opened) = channel();
        let spawned = std::thread::Builder::new()
            .name("keys of the switcher".into())
            .spawn(move || {
                let listening = Listening {
                    hotkey,
                    heard: Box::new(heard),
                    port: OnceCell::new(),
                };
                let began = std::time::Instant::now();
                let port = listening.start();
                log::info!(
                    "PROBE the tap was made in {} ms",
                    began.elapsed().as_millis()
                );
                let _ = ready.send(port.as_ref().and_then(|_| Waiting::this()));
                let Some(port) = port else { return };
                (listening.heard)(Heard::Opened);
                listening.tell_when_let_go();
                while !is_over.load(Ordering::Relaxed) {
                    const LONG: f64 = 3600.0;
                    // SAFETY: the mode is a constant of Core Foundation.
                    let mode = unsafe { kCFRunLoopDefaultMode };
                    // macOS took the tap away.
                    if CFRunLoop::run_in_mode(mode, LONG, false) == CFRunLoopRunResult::Finished {
                        break;
                    }
                }
                port.invalidate();
            });
        if let Err(error) = spawned {
            log::error!("the keys of the switcher are not heard: {error}");
            return None;
        }
        Some(Tap {
            over,
            thread: opened.recv().ok()??,
        })
    }
}

/// For the probe: how many seconds ago the last key went down and up.
pub fn ages() -> (f64, f64) {
    let ago = |kind| {
        CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, kind)
    };
    (ago(CGEventType::KeyDown), ago(CGEventType::KeyUp))
}

/// For the probe: how long macOS says the key is down, by each of its two tables.
pub fn sample(key: u16, since: std::time::Instant) {
    std::thread::spawn(move || {
        let ms = |at: std::time::Instant| at.duration_since(since).as_millis();
        let (mut session, mut hardware) = (None, None);
        let (mut slowest, mut slow_at) = (0, 0);
        while since.elapsed().as_millis() < 1500 && (session.is_none() || hardware.is_none()) {
            let before = std::time::Instant::now();
            if session.is_none() && !is_down(key) {
                session = Some(ms(std::time::Instant::now()));
            }
            if hardware.is_none()
                && !CGEventSource::key_state(CGEventSourceStateID::HIDSystemState, key)
            {
                hardware = Some(ms(std::time::Instant::now()));
            }
            let took = before.elapsed().as_millis();
            if took > slowest {
                (slowest, slow_at) = (took, ms(before));
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        log::info!(
            "PROBE key up after: session {session:?} ms, hardware {hardware:?} ms; the slowest look took {slowest} ms, at {slow_at} ms"
        );
    });
}

/// Whether the key is held down, which macOS does not tell of twice.
pub fn is_down(key: u16) -> bool {
    CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, key)
}

impl Listening {
    fn start(&self) -> Option<CFRetained<CFMachPort>> {
        let types = [CGEventType::KeyDown, CGEventType::FlagsChanged];
        let mask = types.iter().fold(0, |mask, kind| mask | (1 << kind.0));
        // SAFETY: the callback runs in the run loop of this thread alone, which ends
        // before `self` goes.
        let port = unsafe {
            CGEvent::tap_create(
                CGEventTapLocation::SessionEventTap,
                CGEventTapPlacement::TailAppendEventTap,
                CGEventTapOptions::ListenOnly,
                mask,
                Some(pressed),
                std::ptr::from_ref(self).cast_mut().cast(),
            )
        }?;
        let source = CFMachPort::new_run_loop_source(None, Some(&port), 0)?;
        // SAFETY: the mode is a constant of Core Foundation.
        CFRunLoop::current()?.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
        self.port.set(port.clone()).ok()?;
        Some(port)
    }

    fn tell_when_let_go(&self) {
        let now = CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState);
        self.modifiers(now);
    }

    fn modifiers(&self, now: CGEventFlags) {
        if !are_held(self.hotkey, held(0, now)) {
            (self.heard)(Heard::LetGo {
                keys_unheard: IsSecureEventInputEnabled() != 0,
            });
        }
    }
}

fn held(key: u16, flags: CGEventFlags) -> Hotkey {
    Hotkey {
        key,
        control: flags.contains(CGEventFlags::MaskControl),
        option: flags.contains(CGEventFlags::MaskAlternate),
        shift: flags.contains(CGEventFlags::MaskShift),
        command: flags.contains(CGEventFlags::MaskCommand),
    }
}

/// macOS calls this for each key, and when it stopped the tap.
unsafe extern "C-unwind" fn pressed(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    listening: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: it is what `Listening::start` handed over, as it says there.
    let listening = unsafe { &*listening.cast::<Listening>() };
    match kind {
        CGEventType::KeyDown => {
            // SAFETY: the event is there until this returns.
            let event = Some(unsafe { event.as_ref() });
            let field = |field| CGEvent::integer_value_field(event, field);
            // The switcher repeats a key that is held down itself.
            let repeated = field(CGEventField::KeyboardEventAutorepeat) != 0;
            let code = u16::try_from(field(CGEventField::KeyboardEventKeycode));
            if let (false, Ok(code)) = (repeated, code)
                && let Some(key) = Key::of(held(code, CGEvent::flags(event)), listening.hotkey)
            {
                (listening.heard)(Heard::Tapped(key));
            }
        }
        CGEventType::FlagsChanged => {
            // SAFETY: as above.
            listening.modifiers(CGEvent::flags(Some(unsafe { event.as_ref() })));
        }
        // It took too long once. What was let go of meanwhile was not told.
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            if let Some(port) = listening.port.get() {
                CGEvent::tap_enable(port, true);
            }
            listening.tell_when_let_go();
        }
        _ => {}
    }
    // What a tap that only listens returns counts for nothing.
    event.as_ptr()
}
