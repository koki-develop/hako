//! What only macOS can do for the keyboard: tell what a key types, press keys, and tell
//! whether one is down or an app keeps them for itself.

/// The modifiers of Carbon, as `Events.h` has them.
pub mod modifiers {
    pub const COMMAND: u32 = 1 << 8;
    pub const SHIFT: u32 = 1 << 9;
    pub const OPTION: u32 = 1 << 11;
    pub const CONTROL: u32 = 1 << 12;
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;
    use std::ptr::NonNull;
    #[cfg(feature = "claude-code")]
    use std::time::Duration;

    use objc2::MainThreadMarker;
    use objc2_core_foundation::{CFData, CFRetained, CFString, CFType};
    #[cfg(feature = "claude-code")]
    use objc2_core_graphics::CGEventType;
    use objc2_core_graphics::{
        CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    };

    use super::modifiers;

    // What Hako uses of Carbon, as its headers have it (`TextInputSources.h`,
    // `UnicodeUtilities.h`, `CarbonEventsCore.h`). objc2 has no bindings for it.
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: &'static CFString;

        fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> *const CFType;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *const CFType;
        fn TISGetInputSourceProperty(source: &CFType, property: &CFString) -> *const c_void;
        fn LMGetKbdType() -> u8;
        safe fn IsSecureEventInputEnabled() -> u8;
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
        ) -> i32;
    }

    /// `kUCKeyActionDisplay` and `kUCKeyTranslateNoDeadKeysMask`.
    const DISPLAY: u16 = 3;
    const NO_DEAD_KEYS: u32 = 1;

    /// `kVK_Return` and `kVK_ANSI_KeypadEnter`.
    const ENTERS: [u16; 2] = [36, 76];

    /// `NX_DEVICELCMDKEYMASK`: the left ⌘, and not only some ⌘. Some apps, such
    /// as Emacs, take a key pressed with neither for one without ⌘.
    const LEFT_COMMAND: u64 = 0x8;

    /// What is printed on a key, in the layout the user types letters with: the
    /// one beside an input method such as Japanese. `None` when nothing is. On
    /// the main thread.
    pub fn printed(key: u16) -> Option<String> {
        MainThreadMarker::new()?;
        // SAFETY: it is called on the main thread, as it asks for, and the caller
        // owns what a function with "Copy" in its name gives.
        unsafe {
            typed(
                TISCopyCurrentASCIICapableKeyboardLayoutInputSource(),
                key,
                0,
            )
        }
    }

    /// What a key types while ⌘ is held, in the layout there is now. On the main
    /// thread.
    pub fn typed_with_command(key: u16) -> Option<String> {
        MainThreadMarker::new()?;
        // SAFETY: it is called on the main thread, as it asks for, and the caller
        // owns what a function with "Copy" in its name gives.
        unsafe {
            typed(
                TISCopyCurrentKeyboardLayoutInputSource(),
                key,
                modifiers::COMMAND,
            )
        }
    }

    /// What a key types in the layout, which this lets go of, or nothing for one
    /// that types no letter. On the main thread.
    ///
    /// # Safety
    ///
    /// The layout is one the caller owns, or null.
    pub unsafe fn typed(layout: *const CFType, key: u16, modifiers: u32) -> Option<String> {
        // SAFETY: the caller owns it.
        let source = unsafe { CFRetained::from_raw(NonNull::new(layout.cast_mut())?) };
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
                // As events have them.
                modifiers >> 8,
                LMGetKbdType().into(),
                NO_DEAD_KEYS,
                &mut dead_key,
                text.len(),
                &mut length,
                text.as_mut_ptr(),
            )
        };
        if status != 0 {
            return None;
        }
        let text = String::from_utf16_lossy(text.get(..length)?);
        let shown = !text.is_empty() && !text.contains(|c: char| c.is_control() || c == ' ');
        shown.then_some(text)
    }

    /// Presses the key with ⌘ and lets it go.
    pub fn press_with_command(key: u16) -> Result<(), String> {
        press(key, modifiers::COMMAND)
    }

    /// Presses the key with the modifiers and lets it go. The events go in where those of
    /// the session do: ones put in as from the hardware can leave ⌘ held.
    pub fn press(key: u16, held: u32) -> Result<(), String> {
        let flags = [
            (
                modifiers::COMMAND,
                CGEventFlags::MaskCommand.0 | LEFT_COMMAND,
            ),
            (modifiers::SHIFT, CGEventFlags::MaskShift.0),
            (modifiers::OPTION, CGEventFlags::MaskAlternate.0),
            (modifiers::CONTROL, CGEventFlags::MaskControl.0),
        ];
        let flags = flags.into_iter().filter(|(one, _)| held & one != 0);
        let flags = CGEventFlags(flags.fold(0, |all, (_, flag)| all | flag));
        let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
        let events = [true, false].map(|down| {
            let event = CGEvent::new_keyboard_event(source.as_deref(), key, down)?;
            CGEvent::set_flags(Some(&event), flags);
            Some(event)
        });
        // Both or none, as a key that is not let go goes on typing.
        let [Some(down), Some(up)] = events else {
            return Err("macOS made no event of the keys".to_owned());
        };
        for event in [down, up] {
            CGEvent::post(CGEventTapLocation::SessionEventTap, Some(&event));
        }
        Ok(())
    }

    /// How long ago the user pressed a key or the mouse.
    #[cfg(feature = "claude-code")]
    pub fn since_a_press() -> Duration {
        let since = [
            CGEventType::KeyDown,
            CGEventType::LeftMouseDown,
            CGEventType::RightMouseDown,
        ]
        .map(|what| {
            let of_the_user = CGEventSourceStateID::HIDSystemState;
            CGEventSource::seconds_since_last_event_type(of_the_user, what)
        });
        let since = since.into_iter().fold(f64::INFINITY, f64::min);
        Duration::try_from_secs_f64(since).unwrap_or(Duration::MAX)
    }

    /// Whether an app has macOS keep the keys from all others, as for a password.
    pub fn is_secured() -> bool {
        IsSecureEventInputEnabled() != 0
    }

    /// Whether Enter is down, on the letters or on the number pad.
    pub fn is_enter_down() -> bool {
        ENTERS
            .into_iter()
            .any(|key| CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, key))
    }
}

/// Linux builds are for checking and testing the code, and press nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn printed(_key: u16) -> Option<String> {
        None
    }

    pub fn typed_with_command(_key: u16) -> Option<String> {
        None
    }

    pub fn press_with_command(_key: u16) -> Result<(), String> {
        Ok(())
    }

    #[cfg(feature = "claude-code")]
    pub fn press(_key: u16, _held: u32) -> Result<(), String> {
        Ok(())
    }

    #[cfg(feature = "claude-code")]
    pub fn since_a_press() -> std::time::Duration {
        std::time::Duration::MAX
    }

    pub fn is_enter_down() -> bool {
        false
    }
}

pub use imp::*;
