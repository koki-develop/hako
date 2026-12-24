//! What only macOS can do for the permissions: tell whether Hako may control
//! other apps or the Finder, ask for it, find the window of System Settings, and keep the steps
//! beside it from taking its place.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CStr;

    use objc2::runtime::NSObjectProtocol;
    use objc2::{msg_send, sel};
    use objc2_app_kit::{NSRunningApplication, NSWindow};
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, CFType};
    use objc2_core_graphics::{CGRequestPostEventAccess, CGWindowListOption, kCGNullWindowID};
    use objc2_core_services::{
        AEDeterminePermissionToAutomateTarget, errAEEventNotPermitted,
        errAEEventWouldRequireUserConsent, typeWildCard,
    };
    use objc2_foundation::{NSAppleEventDescriptor, ns_string};
    use tauri::WebviewWindow;

    use crate::icon::with_pool;
    use crate::permissions::control::Control;
    use crate::permissions::finder::Finder;
    use crate::permissions::waiting::Settings;
    use crate::placement::Frame;
    use crate::system::listed;

    /// What macOS answers when the user said no, and before it asked them.
    const DENIED: i32 = errAEEventNotPermitted;
    const NOT_ASKED_YET: i32 = errAEEventWouldRequireUserConsent;

    // What Hako uses of it, as its header has it (`AXUIElement.h`).
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        static kAXTrustedCheckOptionPrompt: &'static CFString;

        fn AXIsProcessTrustedWithOptions(options: &CFDictionary) -> u8;
    }

    /// It is right as this process starts, and not once the user changed it since.
    pub fn control() -> Control {
        if is_trusted(false, all_apps()) {
            Control::All
        } else if is_trusted(false, None) {
            Control::Some
        } else {
            Control::None
        }
    }

    /// Has macOS ask the user. From 27.3 on it lists Hako among the apps that
    /// asked lately instead, for the user to add from there. Apps have come to be
    /// listed after either way to ask, and Apple says of neither that it does so.
    /// The second is for pressing keys alone, which System Settings has in the
    /// same list.
    pub fn ask_to_control_apps() {
        is_trusted(true, all_apps());
        if tells_all_apps_from_some() {
            CGRequestPostEventAccess();
        }
    }

    pub fn tells_all_apps_from_some() -> bool {
        all_apps().is_some()
    }

    pub fn probe(way: &str) -> i32 {
        #[link(name = "ApplicationServices", kind = "framework")]
        unsafe extern "C" {
            fn AXIsProcessTrusted() -> u8;
        }
        match way {
            // SAFETY: it takes nothing.
            "trusted" => i32::from(unsafe { AXIsProcessTrusted() }),
            "options" => i32::from(is_trusted(false, None)),
            "cg" => i32::from(objc2_core_graphics::CGPreflightPostEventAccess()),
            _ => {
                // SAFETY: the paths and names end with a zero, and the function is
                // called with what it takes.
                unsafe {
                    let library = libc::dlopen(
                        c"/System/Library/PrivateFrameworks/TCC.framework/TCC".as_ptr(),
                        libc::RTLD_NOW,
                    );
                    let found = libc::dlsym(library, c"TCCAccessPreflight".as_ptr());
                    if found.is_null() {
                        return 99;
                    }
                    let ask: unsafe extern "C" fn(&CFString, *const std::ffi::c_void) -> i32 =
                        std::mem::transmute(found);
                    ask(
                        &CFString::from_static_str("kTCCServiceAccessibility"),
                        std::ptr::null(),
                    ) + 50
                }
            }
        }
    }

    /// Whether the user lets Hako have the Finder do anything, or what macOS says
    /// instead, as while the Finder does not run. With `ask`, macOS asks a user it did
    /// not ask yet, and answers once they did. Not on the main thread.
    pub fn control_finder(ask: bool) -> Result<Finder, i32> {
        let answer = with_pool(|| {
            let finder = NSAppleEventDescriptor::descriptorWithBundleIdentifier(ns_string!(
                "com.apple.finder"
            ));
            // SAFETY: the address is that of the descriptor, which outlives the call.
            unsafe {
                AEDeterminePermissionToAutomateTarget(
                    finder.aeDesc(),
                    typeWildCard,
                    typeWildCard,
                    ask,
                )
            }
        });
        match answer {
            0 => Ok(Finder::Allowed),
            DENIED => Ok(Finder::Denied),
            NOT_ASKED_YET => Ok(Finder::NotAskedYet),
            other => Err(other),
        }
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

    /// Has a click on the window, its title bar too, leave Hako where it is and
    /// the keyboard with System Settings. macOS has that for a panel alone, which
    /// Tauri does not make, or with a method that is not part of its API: Wine
    /// uses it for the same. That is looked up first, as calling it where macOS
    /// does not have it would stop Hako.
    pub fn keep_behind_on_click(window: &WebviewWindow) -> Result<(), String> {
        let pointer = window.ns_window().map_err(|error| error.to_string())?;
        // SAFETY: Tauri hands out the NSWindow, which is there for as long as
        // this call, on the main thread.
        let window: &NSWindow = unsafe { &*pointer.cast() };
        if !window.respondsToSelector(sel!(_setPreventsActivation:)) {
            return Err("macOS cannot keep Hako behind on a click".to_owned());
        }
        // SAFETY: the method takes a BOOL and returns nothing.
        let () = unsafe { msg_send![window, _setPreventsActivation: true] };
        Ok(())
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
    use tauri::WebviewWindow;

    use crate::permissions::control::Control;
    use crate::permissions::finder::Finder;
    use crate::permissions::waiting::Settings;

    pub fn control() -> Control {
        Control::None
    }

    pub fn ask_to_control_apps() {}

    pub fn settings() -> Option<Settings> {
        None
    }

    pub fn tells_all_apps_from_some() -> bool {
        false
    }

    pub fn probe(_way: &str) -> i32 {
        0
    }

    pub fn control_finder(_ask: bool) -> Result<Finder, i32> {
        Ok(Finder::NotAskedYet)
    }

    pub fn keep_behind_on_click(_window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }
}

pub use imp::{
    ask_to_control_apps, control, control_finder, keep_behind_on_click, probe, settings,
    tells_all_apps_from_some,
};
