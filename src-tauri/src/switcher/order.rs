//! The windows from the one used last to the one used longest ago, as Hako is
//! told of them. macOS does not say when a window was used, so those not used
//! since Hako started come after, the ones that were on the screen then first.
//! Kept in memory alone. Pure, no Tauri types.

use std::cmp::Reverse;
use std::time::{Duration, Instant};

/// The number macOS has for a window.
pub type Id = u32;
/// The process of an app.
pub type App = i32;

/// How long after a switch macOS can still be telling of it. Past that, what
/// comes to the front is what the user chose.
const FOLLOWS_WITHIN: Duration = Duration::from_secs(1);

/// How long an app that came to the front can go on answering with the window it had
/// before. AltTab measured a quarter of a second on macOS 27.
const OUTDATED_FOR: Duration = Duration::from_secs(1);

/// How Hako knows of a window that has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Known {
    /// The app told so by itself as it changed, or uses the window Hako asked for.
    Told,
    /// The app was asked as it came to the front.
    Answered,
}

#[derive(Debug)]
struct Used {
    window: Id,
    app: App,
    told: Option<Instant>,
    answered: Option<Instant>,
}

/// A switch macOS was asked for.
#[derive(Clone, Copy, Debug)]
struct Asked {
    to: Id,
    app: App,
    at: Instant,
    /// When Hako was done with it. The app can hang until then.
    done: Option<Instant>,
    /// Whether it is known since which window of the app has the keyboard.
    known: bool,
}

#[derive(Debug, Default)]
pub struct Order {
    used: Vec<Used>,
    /// How the windows lay when Hako started, or was allowed to look.
    at_first: Vec<Id>,
    /// The last one, and those before it that macOS can still be telling of.
    asked: Vec<Asked>,
}

impl Order {
    /// How the windows lay at first, from the front to the back, and after them
    /// those that were not on the screen. It can come after windows were used,
    /// and changes nothing about those.
    pub fn began(&mut self, windows: Vec<Id>) {
        self.at_first = windows;
    }

    /// The window had the keyboard at that time. An app can take long to say which of
    /// its windows it is, so this can come after what is of later.
    pub fn used(&mut self, window: Id, app: App, known: Known, at: Instant) {
        let place = self.used.iter().position(|used| used.window == window);
        let place = place.unwrap_or_else(|| {
            self.used.push(Used {
                window,
                app,
                told: None,
                answered: None,
            });
            self.used.len() - 1
        });
        let used = &mut self.used[place];
        let last = match known {
            Known::Told => &mut used.told,
            Known::Answered => &mut used.answered,
        };
        *last = (*last).max(Some(at));
        if let Some(asked) = self.asked.last_mut() {
            asked.known |=
                asked.at <= at && asked.app == app && (asked.to == window || known == Known::Told);
        }
    }

    /// Forgets all but these windows, which are those that are open.
    pub fn keep_only(&mut self, open: &[Id]) {
        self.used.retain(|used| open.contains(&used.window));
        self.at_first.retain(|id| open.contains(id));
    }

    /// Puts the windows in order, with the app that is in front now. Those Hako
    /// knows nothing of keep the order they come in, at the end.
    ///
    /// Once the app Hako switched to is in front, its window counts as used,
    /// though macOS has yet to tell which it is: a second switch right after the
    /// first would go to the same window again and not back.
    pub fn sort<T>(
        &self,
        windows: &mut [T],
        id: impl Fn(&T) -> Id,
        in_front: Option<App>,
        now: Instant,
    ) {
        let switched_to = self
            .asked
            .last()
            .filter(|asked| asked.follows(now) && !asked.known && in_front == Some(asked.app))
            .map(|asked| asked.to);
        windows.sort_by_key(|window| {
            let id = id(window);
            let used = self.used.iter().find(|used| used.window == id);
            let at_first = self.at_first.iter().position(|other| *other == id);
            (
                switched_to != Some(id),
                Reverse(used.and_then(|used| self.last_used(used))),
                at_first.unwrap_or(usize::MAX),
            )
        });
    }

    /// An answer does not count when the app told of another of its windows right after.
    fn last_used(&self, of: &Used) -> Option<Instant> {
        let answered = of.answered.filter(|answered| {
            !self.used.iter().any(|other| {
                other.app == of.app
                    && other.window != of.window
                    && other
                        .told
                        .is_some_and(|told| told >= *answered && told - *answered < OUTDATED_FOR)
            })
        });
        of.told.max(answered)
    }

    /// Hako asked macOS to switch. The order stays until the app is in front: a
    /// window that did not take the keyboard would lead the order.
    pub fn asked(&mut self, to: Id, app: App, at: Instant) {
        self.asked.retain(|before| before.follows(at));
        self.asked.push(Asked {
            to,
            app,
            at,
            done: None,
            known: false,
        });
    }

    /// Hako is done with the switch. `uses` is whether the app now uses the window.
    pub fn done(&mut self, to: Id, uses: bool, at: Instant) {
        let asked = self
            .asked
            .iter_mut()
            .find(|asked| asked.to == to && asked.done.is_none());
        let Some(asked) = asked else { return };
        asked.done = Some(at);
        let app = asked.app;
        if uses {
            self.used(to, app, Known::Told, at);
        }
    }

    /// Whether that app comes to the front because Hako asked for it. macOS can
    /// tell so after it told which window has the keyboard.
    pub fn is_ours(&self, app: App, now: Instant) -> bool {
        self.asked
            .iter()
            .any(|asked| asked.app == app && asked.follows(now))
    }
}

impl Asked {
    /// Whether macOS can still be telling of it.
    fn follows(&self, now: Instant) -> bool {
        self.done
            .is_none_or(|done| now.saturating_duration_since(done) < FOLLOWS_WITHIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::orders;

    const APP: App = 7;

    fn ms(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    fn sorted(order: &Order, windows: &[Id]) -> Vec<Id> {
        sorted_with(order, windows, None, Instant::now())
    }

    fn sorted_with(order: &Order, windows: &[Id], in_front: Option<App>, now: Instant) -> Vec<Id> {
        let mut windows = windows.to_vec();
        order.sort(&mut windows, |id| *id, in_front, now);
        windows
    }

    #[test]
    fn starts_from_the_front_to_the_back_with_the_unknown_at_the_end() {
        let mut order = Order::default();
        order.began(vec![3, 1, 2]);
        assert_eq!(sorted(&order, &[9, 1, 2, 3, 8]), [3, 1, 2, 9, 8]);
    }

    #[test]
    fn the_window_used_last_comes_first() {
        let start = Instant::now();
        let mut order = Order::default();
        order.began(vec![1, 2, 3, 4]);
        order.used(3, APP, Known::Told, ms(start, 10));
        order.used(2, APP, Known::Told, ms(start, 20));
        assert_eq!(sorted(&order, &[1, 2, 3, 4]), [2, 3, 1, 4]);
        order.used(3, APP, Known::Told, ms(start, 30));
        assert_eq!(sorted(&order, &[1, 2, 3, 4]), [3, 2, 1, 4]);
    }

    /// Every order in which what macOS told can come.
    #[test]
    fn what_comes_late_goes_where_it_belongs() {
        let start = Instant::now();
        #[derive(Clone, Copy, Debug)]
        enum Told {
            Began,
            Used(Id, u64),
        }
        let told = [
            Told::Began,
            Told::Used(3, 10),
            Told::Used(2, 20),
            Told::Used(3, 30),
            Told::Used(4, 40),
        ];
        for turn in orders(&told) {
            let mut order = Order::default();
            for told in &turn {
                match *told {
                    Told::Began => order.began(vec![1, 2, 3, 4, 5]),
                    Told::Used(id, at) => order.used(id, APP, Known::Told, ms(start, at)),
                }
            }
            assert_eq!(
                sorted(&order, &[5, 4, 3, 2, 1]),
                [4, 3, 2, 1, 5],
                "{turn:?}"
            );
        }
    }

    #[test]
    fn a_closed_window_is_forgotten() {
        let start = Instant::now();
        let mut order = Order::default();
        order.began(vec![1, 2]);
        order.used(2, APP, Known::Told, start);
        order.keep_only(&[1]);
        // macOS can give the number to another window.
        assert_eq!(sorted(&order, &[2, 1]), [1, 2]);
    }

    #[test]
    fn a_switch_counts_once_the_app_is_in_front_until_it_is_known() {
        let start = Instant::now();
        let mut order = Order::default();
        order.began(vec![1, 2, 3]);
        order.asked(3, APP, start);
        let now =
            |order: &Order, in_front, at| sorted_with(order, &[1, 2, 3], in_front, ms(start, at));
        assert_eq!(now(&order, Some(APP), 5), [3, 1, 2]);
        assert_eq!(now(&order, Some(8), 5), [1, 2, 3]);
        assert_eq!(now(&order, None, 5), [1, 2, 3]);
        // The app hangs.
        assert_eq!(now(&order, Some(APP), 5000), [3, 1, 2]);
        order.done(3, false, ms(start, 6000));
        assert_eq!(now(&order, Some(APP), 6999), [3, 1, 2]);
        assert_eq!(now(&order, Some(APP), 7000), [1, 2, 3]);
        // The app stayed in another of its windows.
        order.used(2, APP, Known::Told, ms(start, 20));
        assert_eq!(now(&order, Some(APP), 6500), [2, 1, 3]);
    }

    #[test]
    fn a_switch_that_worked_counts_as_used() {
        let start = Instant::now();
        let mut order = Order::default();
        order.used(1, 8, Known::Told, start);
        order.asked(3, APP, ms(start, 10));
        order.done(3, true, ms(start, 40));
        assert_eq!(sorted(&order, &[1, 2, 3]), [3, 1, 2]);
    }

    /// An app answers with the window it had before for a moment, and what it tells
    /// can come before or after that answer.
    #[test]
    fn an_outdated_answer_changes_nothing() {
        let start = Instant::now();
        const OTHER: App = 8;
        let told = [
            (5, APP, Known::Told, 10),
            (1, OTHER, Known::Told, 2000),
            (5, APP, Known::Answered, 3000),
            (3, APP, Known::Told, 3240),
        ];
        for turn in orders(&told) {
            let mut order = Order::default();
            for (window, app, known, at) in turn.iter().copied() {
                order.used(window, app, known, ms(start, at));
            }
            assert_eq!(sorted(&order, &[1, 3, 5]), [3, 1, 5], "{turn:?}");
        }
        // One that nothing told otherwise counts.
        let mut order = Order::default();
        order.used(1, OTHER, Known::Told, start);
        order.used(5, APP, Known::Answered, ms(start, 10));
        assert_eq!(sorted(&order, &[1, 3, 5]), [5, 1, 3]);
    }

    #[test]
    fn an_answer_counts_when_the_app_told_of_another_window_before() {
        let start = Instant::now();
        let mut order = Order::default();
        order.used(3, APP, Known::Told, ms(start, 10));
        order.used(5, APP, Known::Answered, ms(start, 2000));
        assert_eq!(sorted(&order, &[1, 3, 5]), [5, 3, 1]);
    }

    /// An app can go on answering with the window it had before.
    #[test]
    fn an_answer_with_another_window_says_nothing_of_a_switch() {
        let start = Instant::now();
        let mut order = Order::default();
        order.asked(3, APP, start);
        order.used(2, APP, Known::Answered, ms(start, 5));
        let now = sorted_with(&order, &[1, 2, 3], Some(APP), ms(start, 20));
        assert_eq!(now, [3, 2, 1]);
    }

    #[test]
    fn the_app_that_is_left_says_nothing_of_the_switch() {
        let start = Instant::now();
        let mut order = Order::default();
        order.began(vec![1, 2]);
        order.asked(2, APP, start);
        order.used(1, 8, Known::Told, ms(start, 5));
        let now = sorted_with(&order, &[1, 2], Some(APP), ms(start, 20));
        assert_eq!(now, [2, 1]);
    }

    #[test]
    fn what_was_before_a_switch_says_nothing_of_it() {
        let start = Instant::now();
        let mut order = Order::default();
        order.began(vec![1, 2]);
        order.asked(2, APP, ms(start, 10));
        order.used(1, APP, Known::Told, ms(start, 9));
        assert_eq!(
            sorted_with(&order, &[1, 2], Some(APP), ms(start, 20)),
            [2, 1]
        );
    }

    #[test]
    fn an_app_is_ours_until_a_second_after_hako_is_done() {
        let start = Instant::now();
        let mut order = Order::default();
        assert!(!order.is_ours(APP, start));
        order.asked(2, APP, start);
        assert!(order.is_ours(APP, ms(start, 5000)));
        assert!(!order.is_ours(8, ms(start, 5)));
        // The next switch does not take it away.
        order.asked(4, 9, ms(start, 5000));
        order.done(2, true, ms(start, 6000));
        assert!(order.is_ours(APP, ms(start, 6999)));
        assert!(!order.is_ours(APP, ms(start, 7000)));
        assert!(order.is_ours(9, ms(start, 7000)));
    }

    #[test]
    fn a_switch_that_is_done_leaves_one_that_is_not() {
        let start = Instant::now();
        let mut order = Order::default();
        order.asked(2, APP, start);
        order.asked(4, 9, ms(start, 10));
        order.done(4, true, ms(start, 20));
        assert!(order.is_ours(APP, ms(start, 5000)));
        assert!(!order.is_ours(9, ms(start, 5000)));
    }
}
