//! The keys of the hotkeys: which can be one, how they read, and how they are
//! kept. A key is told by its place on the keyboard (`HIToolbox/Events.h`), as
//! macOS tells it, and what is printed on it depends on the layout.

use serde::{Deserialize, Serialize};

use crate::support::keyboard::modifiers;

/// The V and the J of an American keyboard.
const V: u16 = 9;
#[cfg(feature = "claude-code")]
const J: u16 = 38;
pub const RETURN: u16 = 36;
const TAB: u16 = 48;
const SPACE: u16 = 49;
const DELETE: u16 = 51;
pub const ESCAPE: u16 = 53;
pub const ENTER: u16 = 76;
const FORWARD_DELETE: u16 = 117;
pub const LEFT: u16 = 123;
pub const RIGHT: u16 = 124;
pub const DOWN: u16 = 125;
pub const UP: u16 = 126;

/// F1 to F20, in order.
const FUNCTION_KEYS: [u16; 20] = [
    122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90,
];

/// The keys that move, with what they read as. macOS marks these as pressed
/// with fn whether it is held or not, and the function keys too.
const MOVING_KEYS: [(u16, &str); 10] = [
    (LEFT, "←"),
    (RIGHT, "→"),
    (DOWN, "↓"),
    (UP, "↑"),
    (115, "↖"),
    (119, "↘"),
    (116, "⇞"),
    (121, "⇟"),
    (FORWARD_DELETE, "⌦"),
    (114, "Help"),
];

/// The keys that read the same in every layout and that macOS does not mark as
/// pressed with fn. One that reads as a sign, here or above, has its word in
/// `src/shared/keys/hotkey.ts`.
const NAMED_KEYS: [(u16, &str); 9] = [
    (RETURN, "↩"),
    (TAB, "⇥"),
    (SPACE, "Space"),
    (DELETE, "⌫"),
    (ESCAPE, "⎋"),
    (ENTER, "⌤"),
    (71, "⌧"),
    (102, "英数"),
    (104, "かな"),
];

/// The keys of the number pad that have a character, which are printed as others
/// on the keyboard are.
const PAD_KEYS: [u16; 17] = [
    65, 67, 69, 75, 78, 81, 82, 83, 84, 85, 86, 87, 88, 89, 91, 92, 95,
];

/// A key and what is held down with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub key: u16,
    #[serde(default)]
    pub control: bool,
    #[serde(default)]
    pub option: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub command: bool,
}

/// Keys as they are pressed, or as macOS lists its own shortcuts: with whether
/// fn is held too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    pub hotkey: Hotkey,
    pub function: bool,
}

impl Hotkey {
    pub const OPTION_SPACE: Hotkey = Hotkey {
        key: SPACE,
        control: false,
        option: true,
        shift: false,
        command: false,
    };

    pub const SHIFT_COMMAND_V: Hotkey = Hotkey {
        key: V,
        control: false,
        option: false,
        shift: true,
        command: true,
    };

    pub const OPTION_TAB: Hotkey = Hotkey {
        key: TAB,
        ..Hotkey::OPTION_SPACE
    };

    pub const CONTROL_COMMAND_SPACE: Hotkey = Hotkey {
        key: SPACE,
        control: true,
        option: false,
        shift: false,
        command: true,
    };

    #[cfg(feature = "claude-code")]
    pub const COMMAND_J: Hotkey = Hotkey {
        key: J,
        control: false,
        option: false,
        shift: false,
        command: true,
    };

    /// Escape alone, which is for what shows for a while.
    #[cfg(feature = "claude-code")]
    pub const ESCAPE: Hotkey = Hotkey {
        key: ESCAPE,
        command: false,
        ..Hotkey::COMMAND_J
    };

    /// Return alone, for the same.
    #[cfg(feature = "claude-code")]
    pub const RETURN: Hotkey = Hotkey {
        key: RETURN,
        ..Hotkey::ESCAPE
    };

    /// The same key on a keypad.
    #[cfg(feature = "claude-code")]
    pub const ENTER: Hotkey = Hotkey {
        key: ENTER,
        ..Hotkey::ESCAPE
    };

    pub const fn control_option(key: u16) -> Hotkey {
        Hotkey {
            key,
            control: true,
            option: true,
            shift: false,
            command: false,
        }
    }

    /// What is held down with the key, as Carbon has it.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn held(&self) -> u32 {
        [
            (self.control, modifiers::CONTROL),
            (self.option, modifiers::OPTION),
            (self.shift, modifiers::SHIFT),
            (self.command, modifiers::COMMAND),
        ]
        .iter()
        .filter(|(held, _)| *held)
        .fold(0, |all, (_, bit)| all | bit)
    }

    pub fn has_modifiers(&self) -> bool {
        self.control || self.option || self.shift || self.command
    }

    /// Whether it can be pressed without typing: with more than Shift held, or
    /// a function key.
    pub fn is_apart_from_typing(&self) -> bool {
        self.command || self.option || self.control || FUNCTION_KEYS.contains(&self.key)
    }

    /// What it reads as, as macOS writes shortcuts. `printed` is what the layout
    /// has on the key.
    pub fn name(&self, printed: impl FnOnce(u16) -> Option<String>) -> String {
        let held = [
            (self.control, "⌃"),
            (self.option, "⌥"),
            (self.shift, "⇧"),
            (self.command, "⌘"),
        ];
        let mut parts: Vec<String> = held
            .iter()
            .filter(|(held, _)| *held)
            .map(|(_, sign)| (*sign).to_owned())
            .collect();
        parts.push(self.key_name(printed));
        parts.join(" ")
    }

    fn key_name(&self, printed: impl FnOnce(u16) -> Option<String>) -> String {
        if let Some(number) = FUNCTION_KEYS.iter().position(|key| *key == self.key) {
            return format!("F{}", number + 1);
        }
        let named = MOVING_KEYS.iter().chain(&NAMED_KEYS);
        if let Some((_, name)) = named.into_iter().find(|(key, _)| *key == self.key) {
            return (*name).to_owned();
        }
        match printed(self.key) {
            Some(printed) if PAD_KEYS.contains(&self.key) => format!("テンキー {printed}"),
            Some(printed) => printed.to_uppercase(),
            None => format!("キー {}", self.key),
        }
    }
}

impl From<Hotkey> for Keys {
    fn from(hotkey: Hotkey) -> Keys {
        Keys {
            hotkey,
            function: false,
        }
    }
}

impl Keys {
    /// Escape, with Shift or alone.
    pub fn is_escape(&self) -> bool {
        self.hotkey.key == ESCAPE && !self.hotkey.is_apart_from_typing()
    }

    /// Tab, forward or back.
    pub fn is_tab(&self) -> bool {
        self.hotkey.key == TAB && !self.hotkey.is_apart_from_typing()
    }

    /// Return or Enter, with Shift or alone.
    pub fn is_return(&self) -> bool {
        matches!(self.hotkey.key, RETURN | ENTER) && !self.hotkey.is_apart_from_typing()
    }

    /// Delete, backward or forward, with Shift or alone.
    pub fn is_delete(&self) -> bool {
        matches!(self.hotkey.key, DELETE | FORWARD_DELETE) && !self.hotkey.is_apart_from_typing()
    }

    /// Whether a hotkey can be made of them. One is pressed without fn, but for
    /// the keys that have it always.
    pub fn can_be_hotkey(&self) -> bool {
        self.hotkey.is_apart_from_typing()
            && (!self.function || has_function_always(self.hotkey.key))
    }
}

fn has_function_always(key: u16) -> bool {
    FUNCTION_KEYS.contains(&key) || MOVING_KEYS.iter().any(|(moving, _)| *moving == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u16 = 0;
    const F: u16 = 3;
    const UP: u16 = 126;
    const F5: u16 = 96;

    fn us(key: u16) -> Option<String> {
        match key {
            A => Some("a".to_owned()),
            83 => Some("1".to_owned()),
            93 => Some("¥".to_owned()),
            _ => None,
        }
    }

    fn with(key: u16, held: &str) -> Hotkey {
        Hotkey {
            key,
            control: held.contains('⌃'),
            option: held.contains('⌥'),
            shift: held.contains('⇧'),
            command: held.contains('⌘'),
        }
    }

    #[test]
    fn reads_as_macos_writes_shortcuts() {
        for (key, held, name) in [
            (SPACE, "⌥", "⌥ Space"),
            (A, "⌘⇧⌥⌃", "⌃ ⌥ ⇧ ⌘ A"),
            (UP, "⌃", "⌃ ↑"),
            (F5, "", "F5"),
            (90, "⇧", "⇧ F20"),
            (93, "⌘", "⌘ ¥"),
            (102, "⌘", "⌘ 英数"),
            (104, "⌥", "⌥ かな"),
            (83, "⌘", "⌘ テンキー 1"),
            (10, "⌘", "⌘ キー 10"),
        ] {
            assert_eq!(with(key, held).name(us), name);
        }
    }

    #[test]
    fn is_apart_from_typing_with_more_than_shift_held_or_as_a_function_key() {
        for (key, held, apart) in [
            (A, "⌘", true),
            (A, "⌥", true),
            (A, "⌃", true),
            (A, "⇧⌘", true),
            (F5, "", true),
            (F5, "⇧", true),
            (A, "", false),
            (A, "⇧", false),
            (UP, "", false),
            (RETURN, "", false),
            (SPACE, "⇧", false),
            (102, "", false),
        ] {
            assert_eq!(
                with(key, held).is_apart_from_typing(),
                apart,
                "{held} and {key}"
            );
        }
    }

    fn keys(key: u16, held: &str, function: bool) -> Keys {
        Keys {
            hotkey: with(key, held),
            function,
        }
    }

    #[test]
    fn a_hotkey_has_no_fn_but_on_the_keys_that_always_have_it() {
        assert!(keys(F, "⌃", false).can_be_hotkey());
        assert!(!keys(F, "⌃", true).can_be_hotkey());
        assert!(keys(UP, "⌃", true).can_be_hotkey());
        assert!(keys(F5, "", true).can_be_hotkey());
        assert!(!keys(UP, "", true).can_be_hotkey());
    }

    #[test]
    fn is_kept_and_read_back() {
        let hotkey = with(A, "⌃⌥");
        let kept = serde_json::to_string(&hotkey).expect("JSON");
        assert_eq!(serde_json::from_str::<Hotkey>(&kept).expect("read"), hotkey);
        assert_eq!(
            serde_json::from_str::<Hotkey>(r#"{"key":49,"option":true}"#).expect("read"),
            Hotkey::OPTION_SPACE
        );
    }
}
