//! What only macOS can do for the permissions: tell whether Hako may control
//! other apps, and ask for it.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CStr;

    use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};
    use objc2_core_graphics::CGRequestPostEventAccess;

    // What Hako uses of it, as its header has it (`AXUIElement.h`).
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        static kAXTrustedCheckOptionPrompt: &'static CFString;

        fn AXIsProcessTrustedWithOptions(options: &CFDictionary) -> u8;
    }

    pub fn controls_apps() -> bool {
        is_trusted(false)
    }

    pub fn ask_to_control_apps() {
        is_trusted(true);
    }

    /// Asks in both ways there are: apps have come to be listed after either, and
    /// Apple says of neither that it does so. The second is for pressing keys
    /// alone, which System Settings has in the same list.
    pub fn request_to_control_apps() {
        is_trusted(true);
        CGRequestPostEventAccess();
    }

    pub fn tells_all_apps_from_some() -> bool {
        all_apps().is_some()
    }

    /// Whether the user lets Hako control every app. With `ask`, macOS asks them
    /// when they do not, and answers without waiting for it.
    fn is_trusted(ask: bool) -> bool {
        // SAFETY: it is a constant of macOS.
        let prompt = unsafe { kAXTrustedCheckOptionPrompt };
        let mut names = vec![prompt];
        let mut values: Vec<&CFType> = vec![CFBoolean::new(ask).as_ref()];
        if let Some((app, every)) = all_apps() {
            names.push(app);
            values.push(every.as_ref());
        }
        let options = CFDictionary::from_slices(&names, &values);
        // SAFETY: each value is of the type its name asks for, and the function
        // only reads them.
        unsafe { AXIsProcessTrustedWithOptions(options.as_opaque()) != 0 }
    }

    /// The option that names the app Hako wants to control, and its value for
    /// all of them. They came with macOS 27.3: without them, it says that Hako
    /// is allowed when it is for one app alone.
    fn all_apps() -> Option<(&'static CFString, &'static CFString)> {
        Some((
            constant(c"kAXTrustedCheckOptionTargetBundleIdentifier")?,
            constant(c"kAXTrustedCheckTargetAllApplications")?,
        ))
    }

    /// A text macOS has under `name`, when this one does.
    fn constant(name: &CStr) -> Option<&'static CFString> {
        // SAFETY: the name ends with a zero, and nothing is loaded or run.
        let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
        // SAFETY: what macOS has under the names above is a pointer to a text
        // that is there for as long as Hako runs.
        unsafe { found.cast::<*const CFString>().as_ref()?.as_ref() }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn finds_a_text_by_its_name_only_when_macos_has_it() {
            // SAFETY: it is a constant of macOS.
            let prompt = unsafe { kAXTrustedCheckOptionPrompt };
            assert_eq!(constant(c"kAXTrustedCheckOptionPrompt"), Some(prompt));
            assert_eq!(constant(c"kAXTrustedCheckOptionThatIsNotThere"), None);
        }
    }
}

/// Linux builds are for checking and testing the code, and control no app.
#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn controls_apps() -> bool {
        false
    }

    pub fn ask_to_control_apps() {}

    pub fn request_to_control_apps() {}

    pub fn tells_all_apps_from_some() -> bool {
        false
    }
}

pub use imp::{
    ask_to_control_apps, controls_apps, request_to_control_apps, tells_all_apps_from_some,
};
