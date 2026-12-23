//! What only macOS can do for the clipboard history: the keychain its key is
//! in, and keeping its folder out of the backups of Time Machine.

pub use imp::{TeamKeychain, exclude_from_backup};

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;
    use std::ptr;

    use objc2_core_foundation::{
        CFBoolean, CFData, CFDictionary, CFRetained, CFString, CFType, Type,
    };
    use objc2_foundation::{NSNumber, NSString, NSURL, NSURLIsExcludedFromBackupKey};
    use objc2_security::{
        SecCopyErrorMessageString, SecItemAdd, SecItemCopyMatching, errSecDuplicateItem,
        errSecItemNotFound, errSecSuccess, kSecAttrAccessible,
        kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly, kSecAttrService, kSecClass,
        kSecClassGenericPassword, kSecReturnData, kSecUseDataProtectionKeychain, kSecValueData,
    };

    use crate::clipboard::history::key::{Added, Key, Keychain};

    /// The keychain that keeps what each app has apart from the others (the
    /// data protection keychain, TN3137). The signature of an app says which
    /// of it the app reaches, and the profile in the app that it may: no other
    /// app reads the key, and macOS asks the user nothing. To an app signed
    /// without them, as a build made by hand is, macOS says that there is no
    /// key, and refuses to keep one.
    pub struct TeamKeychain {
        /// What the item is called.
        service: &'static str,
    }

    impl TeamKeychain {
        pub const HISTORY: TeamKeychain = TeamKeychain {
            service: "Hako クリップボード履歴",
        };

        /// What finds the item.
        fn item(&self) -> Vec<(&'static CFString, CFRetained<CFType>)> {
            // SAFETY: these are constants of macOS.
            unsafe {
                vec![
                    (kSecClass, retained(kSecClassGenericPassword)),
                    (kSecUseDataProtectionKeychain, yes()),
                    (kSecAttrService, CFString::from_str(self.service).into()),
                ]
            }
        }
    }

    impl Keychain for TeamKeychain {
        fn read(&self) -> Result<Option<Key>, String> {
            let mut query = self.item();
            // SAFETY: a constant of macOS.
            query.push((unsafe { kSecReturnData }, yes()));
            let mut found: *const CFType = ptr::null();
            // SAFETY: each value is of the type its key asks for, and `found`
            // is written before the call returns.
            let status = unsafe { SecItemCopyMatching(&dictionary(&query), &mut found) };
            if status == errSecItemNotFound {
                return Ok(None);
            }
            if status != errSecSuccess {
                return Err(failure("read the key from the keychain", status));
            }
            let found = ptr::NonNull::new(found.cast_mut())
                .ok_or_else(|| "the keychain gave no key".to_owned())?;
            // SAFETY: the function gives an object that the caller releases.
            let found = unsafe { CFRetained::from_raw(found) };
            let data = found
                .downcast::<CFData>()
                .map_err(|_| "the keychain gave something else than data".to_owned())?;
            Key::from_bytes(&data.to_vec()).map(Some)
        }

        fn add(&self, key: &Key) -> Result<Added, String> {
            let mut item = self.item();
            // SAFETY: these are constants of macOS.
            unsafe {
                item.push((kSecValueData, CFData::from_bytes(key.bytes()).into()));
                // Hako also starts behind the lock screen, after an update. The
                // key is no use on another Mac, where the history is not.
                item.push((
                    kSecAttrAccessible,
                    retained(kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly),
                ));
            }
            // SAFETY: each value is of the type its key asks for, and the
            // result is one the caller may leave out.
            let status = unsafe { SecItemAdd(&dictionary(&item), ptr::null_mut()) };
            match status {
                _ if status == errSecSuccess => Ok(Added::Kept),
                _ if status == errSecDuplicateItem => Ok(Added::AlreadyThere),
                _ => Err(failure("keep the key in the keychain", status)),
            }
        }
    }

    fn dictionary(pairs: &[(&'static CFString, CFRetained<CFType>)]) -> CFRetained<CFDictionary> {
        let keys: Vec<&CFString> = pairs.iter().map(|(key, _)| *key).collect();
        let values: Vec<&CFType> = pairs.iter().map(|(_, value)| &**value).collect();
        CFDictionary::from_slices(&keys, &values)
            .as_opaque()
            .retain()
    }

    fn retained(text: &'static CFString) -> CFRetained<CFType> {
        text.retain().into()
    }

    fn yes() -> CFRetained<CFType> {
        CFBoolean::new(true).retain().into()
    }

    /// What macOS says of `status`, which holds nothing of the item.
    fn failure(doing: &str, status: i32) -> String {
        // SAFETY: the second argument is reserved and has to be null.
        let message = unsafe { SecCopyErrorMessageString(status, ptr::null_mut()) }
            .map_or_else(String::new, |message| format!(": {message}"));
        format!("could not {doing} ({status}){message}")
    }

    /// Has Time Machine leave out `folder` and what is in it.
    pub fn exclude_from_backup(folder: &Path) -> Result<(), String> {
        // A thread of Hako's own has no pool for the objects macOS hands back.
        objc2::rc::autoreleasepool(|_| {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
            // SAFETY: the value of this key is a boolean in an NSNumber.
            unsafe {
                url.setResourceValue_forKey_error(
                    Some(&NSNumber::new_bool(true)),
                    NSURLIsExcludedFromBackupKey,
                )
            }
            .map_err(|error| {
                format!(
                    "could not keep {} out of the backups: {}",
                    folder.display(),
                    error.localizedDescription()
                )
            })
        })
    }

    #[cfg(test)]
    mod tests {
        use std::process::Command;

        use super::*;
        use crate::testing::Folder;

        #[test]
        fn keeps_the_folder_and_what_is_in_it_out_of_the_backups() {
            let folder = Folder::new();
            let file = folder.join("history.db");
            std::fs::write(&file, b"").unwrap();

            exclude_from_backup(folder.path()).unwrap();

            for path in [folder.path(), &file] {
                let answer = Command::new("/usr/bin/tmutil")
                    .arg("isexcluded")
                    .arg(path)
                    .output()
                    .unwrap();
                let answer = String::from_utf8_lossy(&answer.stdout).into_owned();
                assert!(answer.starts_with("[Excluded]"), "{answer}");
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    use crate::clipboard::history::key::{Added, Key, Keychain};

    pub struct TeamKeychain;

    impl TeamKeychain {
        pub const HISTORY: TeamKeychain = TeamKeychain;
    }

    impl Keychain for TeamKeychain {
        fn read(&self) -> Result<Option<Key>, String> {
            Err("only macOS has the keychain".to_owned())
        }

        fn add(&self, _key: &Key) -> Result<Added, String> {
            Err("only macOS has the keychain".to_owned())
        }
    }

    #[expect(clippy::unnecessary_wraps, reason = "macOS can fail to")]
    pub fn exclude_from_backup(_folder: &Path) -> Result<(), String> {
        Ok(())
    }
}
