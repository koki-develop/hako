//! What only macOS can do for the panes of System Settings: choose a language, and
//! tell what their conditions ask about.

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::autoreleasepool;
    use objc2_core_foundation::{
        CFArray, CFDictionary, CFPreferencesGetAppBooleanValue, CFRetained, CFString, CFType,
    };
    use objc2_foundation::{NSArray, NSBundle, NSString};
    use objc2_io_kit::{
        IOPSCopyPowerSourcesInfo, IOPSCopyPowerSourcesList, IOPSGetPowerSourceDescription,
    };

    use crate::system_settings::read::{Language, is_same};

    /// Which of `available` macOS takes for the language.
    pub fn preferred(available: &[String], language: Language) -> Option<String> {
        autoreleasepool(|_| {
            let wanted = match language {
                Language::Own => NSBundle::mainBundle().preferredLocalizations(),
                Language::English => NSArray::from_retained_slice(&[NSString::from_str("en")]),
            };
            let available: Vec<_> = available
                .iter()
                .map(|language| NSString::from_str(language))
                .collect();
            let chosen = NSBundle::preferredLocalizationsFromArray_forPreferences(
                &NSArray::from_retained_slice(&available),
                Some(&wanted),
            )
            .firstObject()?
            .to_string();
            // With none that will do, macOS gives any.
            wanted
                .iter()
                .any(|wanted| is_same(&wanted.to_string(), &chosen))
                .then_some(chosen)
        })
    }

    /// Whether the setting `key` of the app `domain` is on.
    pub fn preference(domain: &str, key: &str) -> bool {
        // SAFETY: null is allowed where macOS would say whether the setting is
        // there and is on or off. Without one it is off.
        unsafe {
            CFPreferencesGetAppBooleanValue(
                &CFString::from_str(key),
                &CFString::from_str(domain),
                std::ptr::null_mut(),
            )
        }
    }

    /// Whether the Mac has a battery of its own.
    pub fn has_battery() -> bool {
        let Some(info) = IOPSCopyPowerSourcesInfo() else {
            return false;
        };
        // SAFETY: `info` is what the function before gave, as each of these asks,
        // and a source is one of the list.
        let sources = unsafe { IOPSCopyPowerSourcesList(Some(&info)) };
        let Some(sources) = sources else {
            return false;
        };
        // SAFETY: the list holds objects of Core Foundation.
        let sources: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(sources) };
        sources.iter().any(|source| {
            // SAFETY: as above.
            let about = unsafe { IOPSGetPowerSourceDescription(Some(&info), Some(&source)) };
            about.is_some_and(|about| {
                // SAFETY: a description has texts for keys, and objects of Core
                // Foundation for values.
                let about: CFRetained<CFDictionary<CFString, CFType>> =
                    unsafe { CFRetained::cast_unchecked(about) };
                about
                    .get(&CFString::from_static_str("Type"))
                    .and_then(|kind| kind.downcast::<CFString>().ok())
                    .is_some_and(|kind| kind.to_string() == "InternalBattery")
            })
        })
    }
}

/// Linux builds are for checking and testing the code. They are in Japanese, as
/// Hako is, and know nothing of the machine.
#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::system_settings::read::{Language, is_same};

    pub fn preferred(available: &[String], language: Language) -> Option<String> {
        let wanted = match language {
            Language::Own => "ja",
            Language::English => "en",
        };
        available
            .iter()
            .filter(|language| is_same(language, wanted))
            .min()
            .cloned()
    }

    pub fn preference(_domain: &str, _key: &str) -> bool {
        false
    }

    pub fn has_battery() -> bool {
        false
    }
}

pub use imp::{has_battery, preference, preferred};

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::system_settings::read::Language;

    fn chosen(available: &[&str]) -> Option<String> {
        let available: Vec<String> = available.iter().map(ToString::to_string).collect();
        preferred(&available, Language::English)
    }

    #[test]
    fn takes_the_english_there_is_and_no_other_language_for_it() {
        assert_eq!(chosen(&["de", "en", "en_GB", "ja"]).as_deref(), Some("en"));
        assert_eq!(chosen(&["de", "en_GB", "ja"]).as_deref(), Some("en_GB"));
        assert_eq!(chosen(&["de", "ja"]), None);
        assert_eq!(chosen(&[]), None);
    }

    #[test]
    fn tells_a_setting_that_is_on_from_one_nobody_set() {
        let domain = format!("me.koki.hako.tests.{}", std::process::id());
        assert!(!preference(&domain, "isOn"));
        let defaults = |arguments: &[&str]| {
            let done = std::process::Command::new("/usr/bin/defaults")
                .args(arguments)
                .status()
                .unwrap();
            assert!(done.success());
        };
        // Hako asks for each once in a while, and macOS may keep what it said.
        defaults(&["write", &format!("{domain}.on"), "isOn", "-bool", "true"]);
        let on = preference(&format!("{domain}.on"), "isOn");
        defaults(&["delete", &format!("{domain}.on")]);
        assert!(on);
    }

    #[test]
    fn tells_whether_there_is_a_battery_as_macos_does() {
        let said = std::process::Command::new("/usr/bin/pmset")
            .args(["-g", "batt"])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&said.stdout);
        assert_eq!(has_battery(), said.contains("InternalBattery"), "{said}");
    }
}
