//! How long what was copied is kept, which the user chooses in the settings. Read
//! each time it is needed, so that a change of it counts at once. No Tauri types.

use serde::{Deserialize, Serialize};

use crate::support::{preferences, usage};

/// The name of the setting.
const SETTING: &str = "clipboardHistoryPeriod";

/// A day in milliseconds.
const DAY: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Period {
    Day,
    Week,
    #[default]
    Month,
    ThreeMonths,
}

impl Period {
    /// The time before which nothing is kept, at `now`. Both are in milliseconds
    /// since 1970.
    pub const fn since(self, now: i64) -> i64 {
        let days = match self {
            Period::Day => 1,
            Period::Week => 7,
            Period::Month => 30,
            Period::ThreeMonths => 90,
        };
        now - days * DAY
    }
}

/// The one the user chose.
pub fn read() -> Period {
    preferences::read(SETTING).unwrap_or_default()
}

pub fn write(period: Period) -> Result<(), String> {
    preferences::write(SETTING, &period)
}

/// The time before which nothing is kept now.
pub fn kept_since() -> i64 {
    read().since(usage::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_797_000_000_000;

    #[test]
    fn a_month_is_kept_until_the_user_chooses() {
        assert_eq!(Period::default(), Period::Month);
    }

    #[test]
    fn each_goes_back_as_many_days_as_it_says() {
        for (period, days) in [
            (Period::Day, 1),
            (Period::Week, 7),
            (Period::Month, 30),
            (Period::ThreeMonths, 90),
        ] {
            assert_eq!(NOW - period.since(NOW), days * 86_400_000, "{period:?}");
        }
    }

    #[test]
    fn nothing_is_kept_from_before_the_period_that_was_chosen() {
        let before = usage::now();
        let since = kept_since();
        let after = usage::now();

        assert!((read().since(before)..=read().since(after)).contains(&since));
    }

    /// The page and the file of the settings have it by these names.
    #[test]
    fn each_has_its_name() {
        let names = [
            (Period::Day, "day"),
            (Period::Week, "week"),
            (Period::Month, "month"),
            (Period::ThreeMonths, "threeMonths"),
        ];
        for (period, name) in names {
            assert_eq!(serde_json::to_value(period).unwrap(), name);
            assert_eq!(
                serde_json::from_value::<Period>(name.into()).unwrap(),
                period
            );
        }
    }
}
