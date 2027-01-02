//! The model that translates, which the user chooses in the settings. No Tauri types.

use serde::{Deserialize, Serialize};

use crate::support::preferences;

/// The name of the setting.
const SETTING: &str = "translationModel";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Model {
    Opus,
    #[default]
    Sonnet,
    Haiku,
}

impl Model {
    /// What Claude Code calls the newest of them that it knows.
    pub fn name(self) -> &'static str {
        match self {
            Model::Opus => "opus",
            Model::Sonnet => "sonnet",
            Model::Haiku => "haiku",
        }
    }
}

/// The one the user chose.
pub fn read() -> Model {
    preferences::read(SETTING).unwrap_or_default()
}

pub fn write(model: Model) -> Result<(), String> {
    preferences::write(SETTING, &model)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page and the file of the settings have it by these names.
    #[test]
    fn each_has_its_name() {
        for (model, name) in [
            (Model::Opus, "opus"),
            (Model::Sonnet, "sonnet"),
            (Model::Haiku, "haiku"),
        ] {
            assert_eq!(serde_json::to_value(model).unwrap(), name);
        }
        assert_eq!(Model::default(), Model::Sonnet);
    }
}
