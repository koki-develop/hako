//! The keyboard: what its keys type in the layout the user has, and pressing
//! the keys that paste in the app that has it.

use std::thread;
use std::time::Duration;

// `tests/layouts.rs` asks it of layouts the user does not have.
pub mod platform;

#[cfg(target_os = "macos")]
pub use platform::is_secured;
#[cfg(feature = "claude-code")]
pub use platform::press;
pub use platform::{modifiers, printed};

/// How often Hako looks whether Enter is still down.
const KEY_WAIT: Duration = Duration::from_millis(5);

/// Waits until Enter is up, as the app that gets the keyboard would take the rest of a
/// long press for its own. Says no once `is_wanted` does, and stops waiting. Not on the
/// main thread.
pub fn wait_for_enter_to_be_up(is_wanted: impl Fn() -> bool) -> bool {
    while platform::is_enter_down() {
        if !is_wanted() {
            return false;
        }
        thread::sleep(KEY_WAIT);
    }
    true
}

/// Where V is on a keyboard with the letters of an American one, and on any
/// whose layout has no V.
const V: u16 = 9;

/// Presses ⌘V, which the app that has the keyboard hears as from the user. macOS
/// lets it through only once the user allows Hako to control apps, and says
/// nothing when it does not. On the main thread.
pub fn press_paste() -> Result<(), String> {
    platform::press_with_command(key_of_paste(platform::typed_with_command))
}

/// The key that types V while ⌘ is held, which `typed` tells of each. An app
/// looks for its shortcut by what is typed, and a layout can have other letters
/// then than without ⌘.
pub fn key_of_paste(typed: impl Fn(u16) -> Option<String>) -> u16 {
    (0..128)
        .find(|key| typed(*key).is_some_and(|typed| typed.eq_ignore_ascii_case("v")))
        .unwrap_or(V)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pastes_with_the_key_that_types_v() {
        let dvorak = |key| match key {
            9 => Some("k".to_owned()),
            47 => Some("v".to_owned()),
            _ => None,
        };
        assert_eq!(key_of_paste(dvorak), 47);
        assert_eq!(key_of_paste(|key| (key == V).then(|| "V".to_owned())), V);
    }

    #[test]
    fn pastes_with_the_usual_key_where_none_types_v() {
        assert_eq!(key_of_paste(|_| None), V);
        assert_eq!(key_of_paste(|_| Some("м".to_owned())), V);
    }
}
