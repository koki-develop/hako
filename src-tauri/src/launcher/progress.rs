//! How far the launcher's page has come while Hako starts, for the record: a
//! page that is not ready for long says nothing itself. Pure, no Tauri types.

use std::fmt;
use std::time::Duration;

/// What the page goes through until it is ready, in the usual order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// WebKit has begun to load the page, so the process that draws it runs.
    Loading,
    Loaded,
    /// The page has asked for the items, so its code runs.
    Asked,
    /// The page was given the items with every kind of item listed.
    Listed,
    /// The page has sized the window to its list.
    Sized,
}

/// When the page came to each step for the first time, from the start of Hako, and
/// how many icons it was given of those it asked for.
#[derive(Debug, Default)]
pub struct Progress {
    loading: Option<Duration>,
    loaded: Option<Duration>,
    asked: Option<Duration>,
    listed: Option<Duration>,
    sized: Option<Duration>,
    icons_asked: u32,
    icons_given: u32,
}

impl Progress {
    pub fn reached(&mut self, step: Step, at: Duration) {
        let first = match step {
            Step::Loading => &mut self.loading,
            Step::Loaded => &mut self.loaded,
            Step::Asked => &mut self.asked,
            Step::Listed => &mut self.listed,
            Step::Sized => &mut self.sized,
        };
        first.get_or_insert(at);
    }

    pub fn asked_for_icon(&mut self) {
        self.icons_asked += 1;
    }

    pub fn given_icon(&mut self) {
        self.icons_given += 1;
    }
}

impl fmt::Display for Progress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let steps = [
            ("loading", self.loading),
            ("loaded", self.loaded),
            ("asked for the items", self.asked),
            ("had every item", self.listed),
            ("sized the window", self.sized),
        ];
        for (step, at) in steps {
            match at {
                Some(at) => write!(f, "{step} at {} ms, ", at.as_millis())?,
                None => write!(f, "{step} not yet, ")?,
            }
        }
        write!(
            f,
            "{} of {} icons given",
            self.icons_given, self.icons_asked
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn says_what_a_page_that_never_began_has_not_done() {
        assert_eq!(
            Progress::default().to_string(),
            "loading not yet, loaded not yet, asked for the items not yet, \
             had every item not yet, sized the window not yet, 0 of 0 icons given"
        );
    }

    #[test]
    fn says_when_each_step_was_reached_and_which_icons_are_missing() {
        let mut progress = Progress::default();
        progress.reached(Step::Loading, ms(812));
        // The page asks before all of it is loaded.
        progress.reached(Step::Asked, ms(1390));
        progress.reached(Step::Loaded, ms(1400));
        progress.reached(Step::Listed, ms(2500));
        progress.reached(Step::Sized, ms(2520));
        for _ in 0..9 {
            progress.asked_for_icon();
        }
        progress.given_icon();
        assert_eq!(
            progress.to_string(),
            "loading at 812 ms, loaded at 1400 ms, asked for the items at 1390 ms, \
             had every item at 2500 ms, sized the window at 2520 ms, 1 of 9 icons given"
        );
    }

    #[test]
    fn keeps_the_first_time_of_a_step() {
        let mut progress = Progress::default();
        progress.reached(Step::Asked, ms(900));
        progress.reached(Step::Asked, ms(5000));
        assert!(
            progress
                .to_string()
                .contains("asked for the items at 900 ms")
        );
    }
}
