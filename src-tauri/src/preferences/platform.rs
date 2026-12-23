//! Where macOS keeps the settings of an app: its user defaults.

#[cfg(target_os = "macos")]
mod imp {
    use objc2_foundation::{NSString, NSUserDefaults};

    pub fn read(name: &str) -> Option<String> {
        NSUserDefaults::standardUserDefaults()
            .stringForKey(&NSString::from_str(name))
            .map(|text| text.to_string())
    }

    pub fn write(name: &str, text: &str) {
        // SAFETY: a string is one of the types the user defaults hold.
        unsafe {
            NSUserDefaults::standardUserDefaults()
                .setObject_forKey(Some(&NSString::from_str(text)), &NSString::from_str(name));
        }
    }
}

/// Linux builds are for checking and testing the code, and keep nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn read(_name: &str) -> Option<String> {
        None
    }

    pub fn write(_name: &str, _text: &str) {}
}

pub use imp::{read, write};
