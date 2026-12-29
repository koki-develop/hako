//! When the file of the history is made again, without what is too old and what
//! was deleted. Pure, no Tauri types.

/// How long nothing old is looked for, in milliseconds: a day. It is taken from
/// the clock, as waiting stands still while the Mac sleeps.
const A_DAY: i64 = 24 * 60 * 60 * 1000;

pub struct Tidying {
    last: i64,
    /// How often the page had used the history at the last look.
    used: u64,
}

/// How the page uses the history.
#[derive(Clone, Copy)]
pub struct Use {
    /// Whether it shows it.
    pub open: bool,
    /// Counts the times it did something with it.
    pub used: u64,
    /// Whether the user deleted something since it was tidied.
    pub deleted: bool,
}

impl Tidying {
    /// The history was opened at `now`, which tidies it.
    pub fn new(now: i64) -> Tidying {
        Tidying { last: now, used: 0 }
    }

    /// Whether to tidy at `now`. It keeps everyone else from the history for about
    /// a second, so it waits until nobody used it from one look to the next.
    pub fn is_due(&mut self, page: Use, now: i64) -> bool {
        let left_alone = page.used == std::mem::replace(&mut self.used, page.used);
        let due =
            left_alone && !page.open && (page.deleted || now.saturating_sub(self.last) >= A_DAY);
        if due {
            self.last = now;
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_797_000_000_000;

    const LEFT_ALONE: Use = Use {
        open: false,
        used: 0,
        deleted: false,
    };

    const A_DAY: i64 = 86_400_000;

    #[test]
    fn tidies_once_a_day() {
        let mut tidying = Tidying::new(NOW);
        assert!(!tidying.is_due(LEFT_ALONE, NOW + A_DAY - 1));
        assert!(tidying.is_due(LEFT_ALONE, NOW + A_DAY));
        assert!(!tidying.is_due(LEFT_ALONE, NOW + A_DAY + 1));
        // The Mac slept for two days.
        assert!(tidying.is_due(LEFT_ALONE, NOW + 3 * A_DAY));
        assert!(!tidying.is_due(LEFT_ALONE, NOW + 3 * A_DAY + 1));
    }

    #[test]
    fn what_was_deleted_goes_once_the_history_is_left_alone() {
        let mut tidying = Tidying::new(NOW);
        let deleted = Use {
            used: 2,
            deleted: true,
            ..LEFT_ALONE
        };
        assert!(!tidying.is_due(deleted, NOW + 1));
        assert!(tidying.is_due(deleted, NOW + 2));
    }

    #[test]
    fn waits_while_the_history_is_shown() {
        let mut tidying = Tidying::new(NOW);
        let shown = Use {
            open: true,
            deleted: true,
            ..LEFT_ALONE
        };
        assert!(!tidying.is_due(shown, NOW + A_DAY));
        assert!(tidying.is_due(LEFT_ALONE, NOW + A_DAY + 1));
    }
}
