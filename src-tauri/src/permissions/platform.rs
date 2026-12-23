//! What only macOS can do for the permissions: tell whether Hako may control
//! other apps, ask for it, and find the window of System Settings.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CStr;

    use objc2_app_kit::NSRunningApplication;
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};
    use objc2_core_graphics::{CGRequestPostEventAccess, CGWindowListOption, kCGNullWindowID};
    use objc2_foundation::ns_string;

    use crate::permissions::Control;
    use crate::permissions::waiting::Settings;
    use crate::placement::Frame;
    use crate::system::listed;

    // What Hako uses of it, as its header has it (`AXUIElement.h`).
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        static kAXTrustedCheckOptionPrompt: &'static CFString;

        fn AXIsProcessTrustedWithOptions(options: &CFDictionary) -> u8;
    }

    pub fn control() -> Control {
        if is_trusted(false, all_apps()) {
            Control::All
        } else if is_trusted(false, None) {
            Control::Some
        } else {
            Control::None
        }
    }

    pub fn ask_to_control_apps() {
        is_trusted(true, all_apps());
    }

    /// Asks in both ways there are: apps have come to be listed after either, and
    /// Apple says of neither that it does so. The second is for pressing keys
    /// alone, which System Settings has in the same list.
    pub fn request_to_control_apps() {
        is_trusted(true, all_apps());
        CGRequestPostEventAccess();
    }

    pub fn tells_all_apps_from_some() -> bool {
        all_apps().is_some()
    }

    /// What is on the screen of System Settings, or nothing when it does not run.
    pub fn settings() -> Option<Settings> {
        let app = NSRunningApplication::runningApplicationsWithBundleIdentifier(ns_string!(
            "com.apple.systempreferences"
        ))
        .firstObject()?;
        let pid = app.processIdentifier();
        let window = listed(CGWindowListOption::OptionOnScreenOnly, kCGNullWindowID)
            .into_iter()
            .find(|window| window.pid == pid && window.layer == 0)
            .map(|window| Frame {
                x: window.frame.origin.x,
                y: window.frame.origin.y,
                width: window.frame.size.width,
                height: window.frame.size.height,
            });
        Some(Settings { window })
    }

    /// Whether the user lets Hako control the apps, or any app at all without
    /// `apps`. With `ask`, macOS asks them when they do not, and answers without
    /// waiting for it.
    fn is_trusted(ask: bool, apps: Option<(&'static CFString, &'static CFString)>) -> bool {
        // SAFETY: it is a constant of macOS.
        let prompt = unsafe { kAXTrustedCheckOptionPrompt };
        let mut names = vec![prompt];
        let mut values: Vec<&CFType> = vec![CFBoolean::new(ask).as_ref()];
        if let Some((app, every)) = apps {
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
    use crate::permissions::Control;
    use crate::permissions::waiting::Settings;

    pub fn control() -> Control {
        Control::None
    }

    pub fn ask_to_control_apps() {}

    pub fn request_to_control_apps() {}

    pub fn settings() -> Option<Settings> {
        None
    }

    pub fn tells_all_apps_from_some() -> bool {
        false
    }
}

pub use imp::{
    ask_to_control_apps, control, request_to_control_apps, settings, tells_all_apps_from_some,
};
