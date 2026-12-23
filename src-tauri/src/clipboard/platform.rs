//! What only macOS can do for the clipboard history: the name of the app
//! something was copied from.

pub use imp::app_name;

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSFileManager, NSString};

    /// The name the Finder shows for the app with a bundle identifier, or `None`
    /// when no such app is on this Mac.
    pub fn app_name(identifier: &str) -> Option<String> {
        autoreleasepool(|_| {
            let app = NSWorkspace::sharedWorkspace()
                .URLForApplicationWithBundleIdentifier(&NSString::from_str(identifier))?;
            let name = NSFileManager::defaultManager()
                .displayNameAtPath(&*app.path()?)
                .to_string();
            // The Finder can be set to show it.
            Some(name.strip_suffix(".app").unwrap_or(&name).to_owned())
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn names_an_app_by_its_identifier() {
            assert_eq!(
                app_name("com.apple.finder").as_deref(),
                Some("Finder"),
                "the runner of CI is in English"
            );
            assert_eq!(app_name("me.koki.hako.nothing"), None);
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn app_name(_identifier: &str) -> Option<String> {
        None
    }
}
