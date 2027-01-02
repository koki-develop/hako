//! The color of the skin of the emoji that have one, which the user chooses in the settings.
//! No Tauri types.

use serde::{Deserialize, Serialize};

use crate::support::preferences;

/// The name of the setting.
const SETTING: &str = "emojiTone";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    /// The yellow of an emoji without one.
    #[default]
    None,
    Light,
    MediumLight,
    Medium,
    MediumDark,
    Dark,
}

impl Tone {
    /// Where it is among those from light to dark.
    pub const fn place(self) -> Option<usize> {
        match self {
            Tone::None => None,
            Tone::Light => Some(0),
            Tone::MediumLight => Some(1),
            Tone::Medium => Some(2),
            Tone::MediumDark => Some(3),
            Tone::Dark => Some(4),
        }
    }
}

/// The one the user chose.
pub fn read() -> Tone {
    preferences::read(SETTING).unwrap_or_default()
}

pub fn write(tone: Tone) -> Result<(), String> {
    preferences::write(SETTING, &tone)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page and the file of the settings have it by these names.
    #[test]
    fn each_has_its_name() {
        let names = [
            (Tone::None, "none"),
            (Tone::Light, "light"),
            (Tone::MediumLight, "mediumLight"),
            (Tone::Medium, "medium"),
            (Tone::MediumDark, "mediumDark"),
            (Tone::Dark, "dark"),
        ];
        for (tone, name) in names {
            assert_eq!(serde_json::to_value(tone).unwrap(), name);
            assert_eq!(serde_json::from_value::<Tone>(name.into()).unwrap(), tone);
        }
    }
}
