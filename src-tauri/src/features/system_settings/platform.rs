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

    /// The languages Hako is in, the one it shows first.
    pub fn own() -> Vec<String> {
        autoreleasepool(|_| {
            NSBundle::mainBundle()
                .preferredLocalizations()
                .iter()
                .map(|language| language.to_string())
                .collect()
        })
    }

    /// The one macOS takes of `available` for someone who reads `wanted`. When none
    /// will do it gives any, and of an empty list one that is `wanted`.
    pub fn choose(available: &[String], wanted: &[String]) -> Option<String> {
        autoreleasepool(|_| {
            let array = |languages: &[String]| {
                let languages: Vec<_> = languages
                    .iter()
                    .map(|language| NSString::from_str(language))
                    .collect();
                NSArray::from_retained_slice(&languages)
            };
            NSBundle::preferredLocalizationsFromArray_forPreferences(
                &array(available),
                Some(&array(wanted)),
            )
            .firstObject()
            .map(|chosen| chosen.to_string())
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
    use crate::features::system_settings::read::is_same;

    pub fn own() -> Vec<String> {
        vec!["ja".to_owned()]
    }

    pub fn choose(available: &[String], wanted: &[String]) -> Option<String> {
        available
            .iter()
            .filter(|language| wanted.iter().any(|wanted| is_same(language, wanted)))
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

use super::read::{Language, is_same};
pub use imp::{has_battery, preference};

/// Which of `available` to take for the language, if one will do.
pub fn preferred(available: &[String], language: Language) -> Option<String> {
    match language {
        Language::Own => one_of(available, &imp::own()),
        Language::English => one_of(available, &["en".to_owned()]),
    }
}

/// The same for a Hako in Japanese, as the app is. A test runs outside the app, where
/// macOS has it in the language of the Mac.
#[cfg(test)]
pub fn preferred_in_japanese(available: &[String], language: Language) -> Option<String> {
    match language {
        Language::Own => one_of(available, &["ja".to_owned()]),
        Language::English => preferred(available, language),
    }
}

/// The one of `available` that is best for someone who reads `wanted`, unless they
/// read none of them.
fn one_of(available: &[String], wanted: &[String]) -> Option<String> {
    imp::choose(available, wanted).filter(|chosen| {
        available.contains(chosen) && wanted.iter().any(|wanted| is_same(wanted, chosen))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[cfg(target_os = "macos")]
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

    #[cfg(target_os = "macos")]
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
