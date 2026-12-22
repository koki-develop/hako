//! What only macOS can do for the hotkeys: tell of keys pressed in any app
//! (the hot keys of Carbon, which has no successor), of keys pressed in the
//! windows of Hako, which keys its own shortcuts are, and what is printed on a
//! key. All of it on the main thread.

use super::key::Keys;

/// What macOS tells of.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Told {
    /// Keys registered under the number.
    HotkeyPressed(u32),
    HotkeyReleased(u32),
    /// A key in a window of Hako, while they are watched.
    KeyPressed {
        keys: Keys,
        repeated: bool,
    },
    KeyReleased(u16),
    /// Control, Option, Shift and Command are all let go, while the keys are
    /// watched.
    ModifiersReleased,
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::{OnceCell, RefCell};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::ptr::{self, NonNull};

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags, NSEventType};
    use objc2_core_foundation::{
        CFArray, CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType,
    };

    use super::Told;
    use crate::hotkey::key::{Hotkey, Keys};
    use crate::hotkey::listener::Mac;

    // What Hako uses of Carbon, as its headers have it (`CarbonEvents.h`,
    // `CarbonEventsCore.h`, `TextInputSources.h`, `UnicodeUtilities.h`).
    // objc2 has no bindings for it.
    type Status = i32;
    type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> Status;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventHotKeyId {
        signature: u32,
        id: u32,
    }

    #[repr(C)]
    struct EventTypeSpec {
        class: u32,
        kind: u32,
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: &'static CFString;

        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(
            target: *mut c_void,
            handler: Handler,
            type_count: usize,
            types: *const EventTypeSpec,
            user_data: *mut c_void,
            installed: *mut *mut c_void,
        ) -> Status;
        fn GetEventKind(event: *mut c_void) -> u32;
        fn GetEventParameter(
            event: *mut c_void,
            name: u32,
            wanted_type: u32,
            actual_type: *mut u32,
            size: usize,
            actual_size: *mut usize,
            data: *mut c_void,
        ) -> Status;
        fn RegisterEventHotKey(
            key: u32,
            modifiers: u32,
            id: EventHotKeyId,
            target: *mut c_void,
            options: u32,
            registered: *mut *mut c_void,
        ) -> Status;
        fn UnregisterEventHotKey(registered: *mut c_void) -> Status;
        fn CopySymbolicHotKeys(shortcuts: *mut *const CFArray) -> Status;
        fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> *const CFType;
        fn TISGetInputSourceProperty(source: &CFType, property: &CFString) -> *const c_void;
        fn LMGetKbdType() -> u8;
        fn UCKeyTranslate(
            layout: *const u8,
            key: u16,
            action: u16,
            modifiers: u32,
            keyboard: u32,
            options: u32,
            dead_key: *mut u32,
            size: usize,
            length: *mut usize,
            text: *mut u16,
        ) -> Status;
    }

    const NO_ERROR: Status = 0;
    /// `kEventClassKeyboard`, with its `kEventHotKeyPressed` and
    /// `kEventHotKeyReleased`.
    const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
    const PRESSED: u32 = 5;
    const RELEASED: u32 = 6;
    /// `kEventParamDirectObject` and `typeEventHotKeyID`.
    const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
    const HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
    /// What tells the hotkeys of Hako from others in its process.
    const SIGNATURE: u32 = u32::from_be_bytes(*b"hako");
    /// `kEventHotKeyExclusive`.
    const ALONE: u32 = 1;
    /// `cmdKey`, `shiftKey`, `optionKey`, `controlKey` and
    /// `kEventKeyModifierFnMask`.
    const COMMAND: u32 = 1 << 8;
    const SHIFT: u32 = 1 << 9;
    const OPTION: u32 = 1 << 11;
    const CONTROL: u32 = 1 << 12;
    const FUNCTION: u32 = 1 << 17;
    /// A shortcut of macOS that has no key.
    const NO_KEY: i64 = 0xffff;
    /// `kUCKeyActionDisplay` and `kUCKeyTranslateNoDeadKeysMask`.
    const DISPLAY: u16 = 3;
    const NO_DEAD_KEYS: u32 = 1;

    thread_local! {
        /// Who is told, set once on the main thread.
        static TELL: OnceCell<Box<dyn Fn(Told) -> bool>> = const { OnceCell::new() };
        /// What macOS gave for each number that is registered.
        static REGISTERED: RefCell<HashMap<u32, NonNull<c_void>>> = RefCell::default();
        /// What hears the keys in the windows of Hako, while they are watched.
        static WATCH: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }

    /// Tells, and returns whether no one else is to have the key.
    fn tell(told: Told) -> bool {
        TELL.with(|tell| tell.get().is_some_and(|tell| tell(told)))
    }

    /// Has `told` called on the main thread with what macOS tells of from now
    /// on. It returns whether no one else is to have the key.
    pub fn start(told: impl Fn(Told) -> bool + 'static) -> Result<(), String> {
        MainThreadMarker::new().ok_or("not on the main thread")?;
        TELL.with(|tell| tell.set(Box::new(told)))
            .map_err(|_| "the hotkeys are started once".to_owned())?;
        let types = [PRESSED, RELEASED].map(|kind| EventTypeSpec {
            class: KEYBOARD,
            kind,
        });
        // SAFETY: the types live until the call returns, which copies them, and
        // the handler is a function of the type macOS calls and stays for as
        // long as Hako runs. Nothing is asked back.
        let status = unsafe {
            InstallEventHandler(
                GetApplicationEventTarget(),
                on_hotkey,
                types.len(),
                types.as_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        succeeded(status)
    }

    extern "C" fn on_hotkey(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> Status {
        let mut id = EventHotKeyId::default();
        // SAFETY: macOS passes the event, valid for the call, and the parameter
        // is written to `id`, which is of the type and size asked for.
        let (kind, status) = unsafe {
            (
                GetEventKind(event),
                GetEventParameter(
                    event,
                    DIRECT_OBJECT,
                    HOT_KEY_ID,
                    ptr::null_mut(),
                    size_of::<EventHotKeyId>(),
                    ptr::null_mut(),
                    (&raw mut id).cast(),
                ),
            )
        };
        if status == NO_ERROR && id.signature == SIGNATURE {
            tell(if kind == PRESSED {
                Told::HotkeyPressed(id.id)
            } else {
                Told::HotkeyReleased(id.id)
            });
        }
        status
    }

    pub struct ThisMac;

    impl Mac for ThisMac {
        fn register(&self, id: u32, keys: Keys, alone: bool) -> Result<(), String> {
            let mut registered = ptr::null_mut();
            // SAFETY: what macOS gives is written to `registered`, which lives
            // until the call returns.
            let status = unsafe {
                RegisterEventHotKey(
                    keys.hotkey.key.into(),
                    modifiers(keys),
                    EventHotKeyId {
                        signature: SIGNATURE,
                        id,
                    },
                    GetApplicationEventTarget(),
                    if alone { ALONE } else { 0 },
                    &mut registered,
                )
            };
            succeeded(status)?;
            let registered = NonNull::new(registered).ok_or("macOS gave no hot key")?;
            REGISTERED.with_borrow_mut(|all| all.insert(id, registered));
            Ok(())
        }

        fn unregister(&self, id: u32) {
            let Some(registered) = REGISTERED.with_borrow_mut(|all| all.remove(&id)) else {
                return;
            };
            // SAFETY: it is what registering gave, and it is given back once.
            let status = unsafe { UnregisterEventHotKey(registered.as_ptr()) };
            if let Err(error) = succeeded(status) {
                log::error!("failed to unregister a hotkey: {error}");
            }
        }

        fn shortcuts(&self) -> Result<Vec<Keys>, String> {
            let mut shortcuts = ptr::null();
            // SAFETY: the array is written to `shortcuts`, which lives until the
            // call returns.
            let status = unsafe { CopySymbolicHotKeys(&mut shortcuts) };
            succeeded(status)?;
            let shortcuts = NonNull::new(shortcuts.cast_mut()).ok_or("macOS gave no shortcuts")?;
            // SAFETY: the caller of a function of Core Foundation with "Copy" in
            // its name owns what it gives, and this one gives an array of
            // dictionaries, whose keys are strings.
            let shortcuts = unsafe { CFRetained::from_raw(shortcuts) };
            // SAFETY: as above.
            let shortcuts = unsafe { shortcuts.cast_unchecked::<CFDictionary<CFString, CFType>>() };
            Ok(shortcuts.iter().filter_map(|one| shortcut(&one)).collect())
        }

        fn watch_keys(&self, on: bool) {
            WATCH.with_borrow_mut(|watch| {
                if let Some(watch) = watch.take() {
                    // SAFETY: it is what adding the monitor returned.
                    unsafe { NSEvent::removeMonitor(&watch) };
                }
                if on {
                    *watch = hear_keys();
                }
            });
        }
    }

    /// A shortcut of macOS as it lists it, or `None` when it is off.
    fn shortcut(listed: &CFDictionary<CFString, CFType>) -> Option<Keys> {
        // The headers define these names as strings and not as constants.
        let get = |name| listed.get(&CFString::from_static_str(name));
        let number = |name| get(name)?.downcast_ref::<CFNumber>()?.as_i64();
        let on = get("kHISymbolicHotKeyEnabled")?
            .downcast_ref::<CFBoolean>()?
            .as_bool();
        let key = number("kHISymbolicHotKeyCode")?;
        let held = u32::try_from(number("kHISymbolicHotKeyModifiers")?).ok()?;
        (on && key != NO_KEY).then_some(Keys {
            hotkey: Hotkey {
                key: u16::try_from(key).ok()?,
                control: held & CONTROL != 0,
                option: held & OPTION != 0,
                shift: held & SHIFT != 0,
                command: held & COMMAND != 0,
            },
            function: held & FUNCTION != 0,
        })
    }

    fn modifiers(keys: Keys) -> u32 {
        let Keys { hotkey, function } = keys;
        [
            (hotkey.control, CONTROL),
            (hotkey.option, OPTION),
            (hotkey.shift, SHIFT),
            (hotkey.command, COMMAND),
            (function, FUNCTION),
        ]
        .iter()
        .filter(|(held, _)| *held)
        .fold(0, |all, (_, bit)| all | bit)
    }

    /// Hears the keys before the menu and the page do.
    fn hear_keys() -> Option<Retained<AnyObject>> {
        let heard = RcBlock::new(|event: NonNull<NSEvent>| {
            // SAFETY: AppKit passes the event, valid for the call.
            let told = told(unsafe { event.as_ref() });
            let kept = told.is_some_and(tell);
            if kept {
                ptr::null_mut()
            } else {
                event.as_ptr()
            }
        });
        // SAFETY: the block returns the event it was given or null, which is
        // what AppKit asks for.
        let watch = unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(
                NSEventMask::KeyDown | NSEventMask::KeyUp | NSEventMask::FlagsChanged,
                &heard,
            )
        };
        if watch.is_none() {
            log::error!("macOS does not tell of the keys pressed in the windows of Hako");
        }
        watch
    }

    /// Tauri passes over the monitor with a key that is let go while Command is
    /// held (`sendEvent:` in tao), so nothing is told of that one.
    fn told(event: &NSEvent) -> Option<Told> {
        let held = event.modifierFlags();
        if event.r#type() == NSEventType::FlagsChanged {
            let released = !held.intersects(
                NSEventModifierFlags::Control
                    | NSEventModifierFlags::Option
                    | NSEventModifierFlags::Shift
                    | NSEventModifierFlags::Command,
            );
            return released.then_some(Told::ModifiersReleased);
        }
        let key = event.keyCode();
        if event.r#type() == NSEventType::KeyUp {
            return Some(Told::KeyReleased(key));
        }
        Some(Told::KeyPressed {
            keys: Keys {
                hotkey: Hotkey {
                    key,
                    control: held.contains(NSEventModifierFlags::Control),
                    option: held.contains(NSEventModifierFlags::Option),
                    shift: held.contains(NSEventModifierFlags::Shift),
                    command: held.contains(NSEventModifierFlags::Command),
                },
                function: held.contains(NSEventModifierFlags::Function),
            },
            repeated: event.isARepeat(),
        })
    }

    /// What is printed on a key, in the layout the user types letters with: the
    /// one beside an input method such as Japanese. `None` when nothing is.
    pub fn printed(key: u16) -> Option<String> {
        MainThreadMarker::new()?;
        // SAFETY: the caller owns what a function with "Copy" in its name gives,
        // and this one is called on the main thread, as it asks for.
        let source = unsafe {
            let source = TISCopyCurrentASCIICapableKeyboardLayoutInputSource();
            CFRetained::from_raw(NonNull::new(source.cast_mut())?)
        };
        // SAFETY: the property is a CFData, which lives as long as the source.
        let layout = unsafe {
            TISGetInputSourceProperty(&source, kTISPropertyUnicodeKeyLayoutData)
                .cast::<CFData>()
                .as_ref()?
        };
        let mut dead_key = 0;
        let mut length = 0;
        let mut text = [0u16; 4];
        // SAFETY: the layout is what the property holds, and it lives until the
        // call returns. The rest is written to variables of the types it takes,
        // and no more of the text than there is room for.
        let status = unsafe {
            UCKeyTranslate(
                layout.byte_ptr(),
                key,
                DISPLAY,
                0,
                LMGetKbdType().into(),
                NO_DEAD_KEYS,
                &mut dead_key,
                text.len(),
                &mut length,
                text.as_mut_ptr(),
            )
        };
        succeeded(status).ok()?;
        let text = String::from_utf16_lossy(text.get(..length)?);
        let shown = !text.is_empty() && !text.contains(|c: char| c.is_control() || c == ' ');
        shown.then_some(text)
    }

    fn succeeded(status: Status) -> Result<(), String> {
        if status == NO_ERROR {
            Ok(())
        } else {
            Err(format!("macOS answered {status}"))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn lists_the_shortcuts_of_macos() {
            let shortcuts = ThisMac.shortcuts().expect("the shortcuts");
            // Command+Shift+3, which takes a picture of the screen.
            let screenshot = Keys::from(Hotkey {
                key: 20,
                shift: true,
                command: true,
                ..Hotkey::default()
            });
            assert!(shortcuts.contains(&screenshot), "{shortcuts:?}");
        }
    }
}

/// Linux builds are for checking and testing the code, and press nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    use super::Told;
    use crate::hotkey::key::Keys;
    use crate::hotkey::listener::Mac;

    pub struct ThisMac;

    impl Mac for ThisMac {
        fn register(&self, _id: u32, _keys: Keys, _alone: bool) -> Result<(), String> {
            Ok(())
        }

        fn unregister(&self, _id: u32) {}

        fn shortcuts(&self) -> Result<Vec<Keys>, String> {
            Ok(Vec::new())
        }

        fn watch_keys(&self, _on: bool) {}
    }

    pub fn start(_told: impl Fn(Told) -> bool + 'static) -> Result<(), String> {
        Ok(())
    }

    pub fn printed(_key: u16) -> Option<String> {
        None
    }
}

pub use imp::{ThisMac, printed, start};
