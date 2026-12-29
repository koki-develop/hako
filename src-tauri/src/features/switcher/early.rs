//! The windows apps told of before macOS said that the app is in front, which can come
//! after the user went on to another window of it. Pure, no Tauri types.

use std::time::{Duration, Instant};

use super::order::{App, Id};

/// How long after an app told of its window macOS can say that the app came to the front.
/// It took up to 0.65 seconds on a busy Mac.
const COMES_WITHIN: Duration = Duration::from_secs(1);

/// In the order they were told of, and none for longer than that.
#[derive(Debug, Default)]
pub struct Early(Vec<(App, Id, Instant)>);

impl Early {
    /// The app told that the window has its keyboard, and is not known to be in front.
    pub fn told(&mut self, app: App, window: Id, at: Instant) {
        self.forget_old(at);
        self.0.push((app, window, at));
    }

    /// The app came to the front. Gives the windows of it the user went through, each with
    /// when it was used: the last is the one they are in now.
    pub fn came(&mut self, app: App, at: Instant) -> Vec<(Id, Instant)> {
        self.forget_old(at);
        let mut used: Vec<_> = (self.0)
            .extract_if(.., |(of, ..)| *of == app)
            .map(|(_, window, told)| (window, told))
            .collect();
        if let Some(last) = used.last_mut() {
            // It can have been told of after macOS said so, and heard of before.
            last.1 = last.1.max(at);
        }
        used
    }

    fn forget_old(&mut self, now: Instant) {
        self.0
            .retain(|(.., told)| now.saturating_duration_since(*told) < COMES_WITHIN);
    }
}

#[cfg(test)]
mod tests {
    use super::super::order::{Known, Order};
    use super::*;

    const APP: App = 7;
    const HAKO: App = 8;
    const RED: Id = 1;
    const GREEN: Id = 2;
    const SETTINGS: Id = 3;

    fn ms(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    /// The user leaves the settings of Hako for the app, and goes to its red window and back
    /// to the green one before macOS says that it is in front.
    fn after_two_windows(start: Instant) -> Order {
        let mut order = Order::default();
        order.began(vec![SETTINGS, GREEN, RED]);
        order.used(SETTINGS, HAKO, Known::Told, start);
        let mut early = Early::default();
        early.told(APP, RED, ms(start, 100));
        early.told(APP, GREEN, ms(start, 120));
        for (window, at) in early.came(APP, ms(start, 750)) {
            order.used(window, APP, Known::Told, at);
        }
        order
    }

    fn sorted(order: &Order, windows: &[Id], now: Instant) -> Vec<Id> {
        let mut windows = windows.to_vec();
        order.sort(&mut windows, |id| *id, Some(APP), now);
        windows
    }

    #[test]
    fn a_window_left_before_its_app_was_known_in_front_was_used() {
        let start = Instant::now();
        let order = after_two_windows(start);
        assert_eq!(
            sorted(&order, &[SETTINGS, RED, GREEN], ms(start, 1000)),
            [GREEN, RED, SETTINGS]
        );
    }

    #[test]
    fn one_that_closed_since_is_not_gone_back_to() {
        let start = Instant::now();
        let mut order = after_two_windows(start);
        order.keep_only(&[SETTINGS, GREEN]);
        // macOS can give its number to a new window.
        assert_eq!(
            sorted(&order, &[RED, SETTINGS, GREEN], ms(start, 1000)),
            [GREEN, SETTINGS, RED]
        );
    }

    #[test]
    fn only_the_last_counts_as_used_now() {
        let start = Instant::now();
        let mut early = Early::default();
        early.told(APP, RED, ms(start, 10));
        early.told(APP, GREEN, ms(start, 20));
        assert_eq!(
            early.came(APP, ms(start, 300)),
            [(RED, ms(start, 10)), (GREEN, ms(start, 300))]
        );
        assert_eq!(early.came(APP, ms(start, 310)), []);
    }

    #[test]
    fn the_last_stays_the_last_when_heard_of_before_its_app() {
        let start = Instant::now();
        let mut early = Early::default();
        early.told(APP, RED, ms(start, 11));
        early.told(APP, GREEN, ms(start, 12));
        assert_eq!(
            early.came(APP, ms(start, 10)),
            [(RED, ms(start, 11)), (GREEN, ms(start, 12))]
        );
    }

    #[test]
    fn those_of_another_app_do_not_count() {
        let start = Instant::now();
        let mut early = Early::default();
        early.told(APP, RED, ms(start, 10));
        early.told(HAKO, SETTINGS, ms(start, 20));
        assert_eq!(early.came(HAKO, ms(start, 30)), [(SETTINGS, ms(start, 30))]);
        assert_eq!(early.came(APP, ms(start, 40)), [(RED, ms(start, 40))]);
    }

    #[test]
    fn one_told_of_long_before_does_not_count_and_is_not_kept() {
        let start = Instant::now();
        let mut early = Early::default();
        early.told(APP, RED, start);
        early.told(APP, GREEN, ms(start, 1000));
        assert_eq!(early.0.len(), 1);
        assert_eq!(early.came(APP, ms(start, 1999)), [(GREEN, ms(start, 1999))]);
        early.told(APP, RED, ms(start, 3000));
        assert_eq!(early.came(APP, ms(start, 4000)), []);
    }
}
