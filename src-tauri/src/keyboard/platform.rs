//! What only macOS can do for the keyboard: tell what a key types, press keys
//! and tell whether one is down.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use objc2::MainThreadMarker;
    use objc2_core_foundation::{CFData, CFRetained, CFString, CFType};
    use objc2_core_graphics::{
        CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    };

    // What Hako uses of Carbon, as its headers have it (`TextInputSources.h`,
    // `UnicodeUtilities.h`). objc2 has no bindings for it.
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: &'static CFString;

        fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> *const CFType;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *const CFType;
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
        ) -> i32;
    }

    /// The modifiers of Carbon, as `Events.h` has them.
    pub mod modifiers {
        pub const COMMAND: u32 = 1 << 8;
        pub const SHIFT: u32 = 1 << 9;
        pub const OPTION: u32 = 1 << 11;
        pub const CONTROL: u32 = 1 << 12;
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
    unsafe fn typed(layout: *const CFType, key: u16, modifiers: u32) -> Option<String> {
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

    /// Presses the key with ⌘ and lets it go. The events go in where those of the
    /// session do: ones put in as from the hardware can leave ⌘ held.
    pub fn press_with_command(key: u16) -> Result<(), String> {
        let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
        let events = [true, false].map(|down| {
            let event = CGEvent::new_keyboard_event(source.as_deref(), key, down)?;
            let flags = CGEventFlags::MaskCommand | CGEventFlags(LEFT_COMMAND);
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

    /// Whether Enter is down, on the letters or on the number pad.
    pub fn is_enter_down() -> bool {
        ENTERS
            .into_iter()
            .any(|key| CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, key))
    }

    #[cfg(test)]
    mod tests {
        use std::process::Command;

        use objc2_core_foundation::{CFArray, CFDictionary};

        use super::*;
        use crate::keyboard::key_of_paste;

        unsafe extern "C" {
            static kTISPropertyInputSourceID: &'static CFString;

            fn TISCreateInputSourceList(
                properties: &CFDictionary,
                all_installed: u8,
            ) -> *const CFArray<CFType>;
        }

        /// The key that pastes in a layout of macOS, whether the user has it.
        fn in_layout(name: &str) -> u16 {
            let id = CFString::from_str(&format!("com.apple.keylayout.{name}"));
            // SAFETY: the names are constants of macOS, whose values are texts,
            // and the caller owns what a function with "Create" in its name gives.
            let layouts = unsafe {
                let wanted = CFDictionary::from_slices(&[kTISPropertyInputSourceID], &[&*id]);
                let layouts = TISCreateInputSourceList(wanted.as_opaque(), 1);
                CFRetained::from_raw(NonNull::new(layouts.cast_mut()).expect(name))
            };
            let layout = layouts.get(0).expect(name);
            key_of_paste(|key| {
                let layout = CFRetained::into_raw(layout.clone());
                // SAFETY: the layout was given up right before.
                unsafe { typed(layout.as_ptr(), key, modifiers::COMMAND) }
            })
        }

        const ON_THE_MAIN_THREAD: &str = "HAKO_TEST_ON_THE_MAIN_THREAD";

        /// macOS ends a process that asks for layouts on another thread than the
        /// main one, which tests run on only when they run one at a time.
        #[test]
        fn finds_the_key_that_pastes_in_each_layout() {
            if std::env::var_os(ON_THE_MAIN_THREAD).is_none() {
                let again = Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "--test-threads=1"])
                    .arg("keyboard::platform::imp::tests::finds_the_key_that_pastes_in_each_layout")
                    .env(ON_THE_MAIN_THREAD, "1")
                    .output()
                    .unwrap();
                let said = String::from_utf8_lossy(&again.stdout);
                assert!(again.status.success(), "{:?}: {said}", again.status);
                assert!(said.contains("1 passed"), "{said}");
                return;
            }
            assert!(MainThreadMarker::new().is_some());
            for (name, key) in [
                ("ABC", 9),
                ("US", 9),
                ("KANA", 9),
                ("Russian", 9),
                ("Dvorak", 47),
                ("DVORAK-QWERTYCMD", 9),
            ] {
                assert_eq!(in_layout(name), key, "{name}");
            }
        }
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

    pub fn is_enter_down() -> bool {
        false
    }
}

pub use imp::*;
