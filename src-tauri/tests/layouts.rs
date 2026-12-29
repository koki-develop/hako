//! Which key pastes in layouts of macOS that the user may not have. macOS ends
//! a process that asks for one on another thread than the main one, and Rust
//! gives each test a thread of its own, so this is a program and no `#[test]`.

#[path = "../src/support"]
#[expect(
    dead_code,
    unused_imports,
    reason = "Hako uses more of it than this does"
)]
mod support {
    pub mod keyboard;
}

fn main() {
    #[cfg(target_os = "macos")]
    macos::finds_the_key_that_pastes_in_each_layout();
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ptr::NonNull;

    use objc2_core_foundation::{CFArray, CFDictionary, CFRetained, CFString, CFType};

    use crate::support::keyboard::{key_of_paste, modifiers, platform::typed};

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyInputSourceID: &'static CFString;

        fn TISCreateInputSourceList(
            properties: &CFDictionary,
            all_installed: u8,
        ) -> *const CFArray<CFType>;
    }

    pub fn finds_the_key_that_pastes_in_each_layout() {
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

    /// The key that pastes in a layout of macOS, whether the user has it.
    fn in_layout(name: &str) -> u16 {
        let id = CFString::from_str(&format!("com.apple.keylayout.{name}"));
        // SAFETY: the names are constants of macOS, whose values are texts, and
        // the caller owns what a function with "Create" in its name gives.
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
}
