//! When a pane is there on this Mac. System Settings says so in its files with a
//! small language of its own (`device.mouse == YES`), of which what the panes use
//! is read here. No Tauri types.

use std::collections::BTreeMap;

use super::read::Pane;

/// A setting of the Mac, by the app it belongs to and its name.
pub type Preference = (String, String);

/// Something that has to be so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    Always,
    Battery(bool),
    Preference(Preference, bool),
    /// One about something Hako does not know.
    Unknown,
}

impl Condition {
    /// The condition written as `text`, where the names in `preferences` stand for
    /// settings of the Mac.
    pub fn parse(text: Option<&str>, preferences: &[Preference]) -> Condition {
        let Some(text) = text else {
            return Condition::Always;
        };
        let words: Vec<&str> = text.split_whitespace().collect();
        let (name, is) = match words[..] {
            [name, "==", "YES"] => (name, true),
            [name, "!=", "YES"] => (name, false),
            _ => return Condition::Unknown,
        };
        if let Some(preference) = preferences.iter().find(|(_, key)| key == name) {
            return Condition::Preference(preference.clone(), is);
        }
        match name {
            "powersource.battery" => Condition::Battery(is),
            _ => Condition::Unknown,
        }
    }

    /// Whether it is so on a Mac with these `facts`, if that can be told.
    pub fn holds(&self, facts: &Facts) -> Option<bool> {
        match self {
            Condition::Always => Some(true),
            Condition::Battery(is) => Some(facts.battery == *is),
            Condition::Preference(preference, is) => {
                Some(facts.preferences.get(preference).copied().unwrap_or(false) == *is)
            }
            Condition::Unknown => None,
        }
    }
}

/// What the conditions ask about, as it is on this Mac now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub battery: bool,
    pub preferences: BTreeMap<Preference, bool>,
}

impl Facts {
    /// What the conditions of `panes` ask about, from what macOS says.
    pub fn of(
        panes: &[Pane],
        preference: impl Fn(&str, &str) -> bool,
        has_battery: impl Fn() -> bool,
    ) -> Facts {
        let preferences = panes
            .iter()
            .flat_map(|pane| &pane.faces)
            .filter_map(|face| match &face.when {
                Condition::Preference(asked, _) => {
                    Some((asked.clone(), preference(&asked.0, &asked.1)))
                }
                _ => None,
            })
            .collect();
        Facts {
            battery: has_battery(),
            preferences,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controllers() -> Preference {
        ("com.apple.GameController".to_owned(), "showPane".to_owned())
    }

    #[test]
    fn reads_whether_something_is_or_is_not_so() {
        let asked = [controllers()];
        for (text, condition) in [
            (None, Condition::Always),
            (Some("powersource.battery == YES"), Condition::Battery(true)),
            (
                Some("powersource.battery != YES"),
                Condition::Battery(false),
            ),
            (
                Some("showPane == YES"),
                Condition::Preference(controllers(), true),
            ),
            (Some("device.mouse == YES"), Condition::Unknown),
            (Some("powersource.battery == NO"), Condition::Unknown),
            (
                Some("powersource.battery == YES AND showPane == YES"),
                Condition::Unknown,
            ),
            (Some(""), Condition::Unknown),
        ] {
            assert_eq!(Condition::parse(text, &asked), condition, "{text:?}");
        }
    }

    #[test]
    fn tells_what_is_so_on_this_mac_and_what_cannot_be_told() {
        let facts = Facts {
            battery: true,
            preferences: [(controllers(), true)].into(),
        };
        let nothing = Facts::default();
        for (condition, on_facts, on_nothing) in [
            (Condition::Always, Some(true), Some(true)),
            (Condition::Battery(true), Some(true), Some(false)),
            (Condition::Battery(false), Some(false), Some(true)),
            (
                Condition::Preference(controllers(), true),
                Some(true),
                // A setting nobody set is off.
                Some(false),
            ),
            (Condition::Unknown, None, None),
        ] {
            assert_eq!(condition.holds(&facts), on_facts, "{condition:?}");
            assert_eq!(condition.holds(&nothing), on_nothing, "{condition:?}");
        }
    }
}
