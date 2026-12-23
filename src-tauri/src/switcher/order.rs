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

/// A switch macOS was asked for.
#[derive(Clone, Copy, Debug)]
struct Asked {
    to: Id,
    app: App,
    at: Instant,
    /// Whether macOS told since which window has the keyboard.
    told: bool,
}

#[derive(Debug, Default)]
pub struct Order {
    /// When each window was last used, from the last to the first.
    used: Vec<(Id, Instant)>,
    /// How the windows lay when Hako started, or was allowed to look.
    at_first: Vec<Id>,
    asked: Option<Asked>,
}

impl Order {
    /// How the windows lay at first, from the front to the back, and after them
    /// those that were not on the screen. It can come after windows were used,
    /// and changes nothing about those.
    pub fn began(&mut self, windows: Vec<Id>) {
        self.at_first = windows;
    }

    /// The window has the keyboard, as macOS told at that time. An app can take
    /// long to say which of its windows it is, so this can come after what was
    /// told later.
    pub fn used(&mut self, window: Id, at: Instant) {
        let known = self.used.iter().position(|(id, _)| *id == window);
        if let Some(known) = known {
            if self.used[known].1 >= at {
                return;
            }
            self.used.remove(known);
        }
        let place = self.used.partition_point(|(_, other)| *other > at);
        self.used.insert(place, (window, at));
        if let Some(asked) = &mut self.asked {
            asked.told |= asked.at <= at;
        }
    }

    pub fn closed(&mut self, window: Id) {
        self.used.retain(|(id, _)| *id != window);
        self.at_first.retain(|id| *id != window);
        self.asked = self.asked.filter(|asked| asked.to != window);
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
            .lately(now)
            .filter(|asked| !asked.told && in_front == Some(asked.app))
            .map(|asked| asked.to);
        windows.sort_by_key(|window| {
            let id = id(window);
            let used = self.used.iter().find(|(other, _)| *other == id);
            let at_first = self.at_first.iter().position(|other| *other == id);
            (
                switched_to != Some(id),
                Reverse(used.map(|(_, at)| *at)),
                at_first.unwrap_or(usize::MAX),
            )
        });
    }

    /// Hako asked macOS to switch. The order stays until the app is in front: a
    /// window that did not take the keyboard would lead the order.
    pub fn asked(&mut self, to: Id, app: App, at: Instant) {
        self.asked = Some(Asked {
            to,
            app,
            at,
            told: false,
        });
    }

    /// Whether that app comes to the front because Hako asked for it. macOS can
    /// tell so after it told which window has the keyboard.
    pub fn is_ours(&self, app: App, now: Instant) -> bool {
        self.lately(now).is_some_and(|asked| asked.app == app)
    }

    fn lately(&self, now: Instant) -> Option<Asked> {
        self.asked
            .filter(|asked| now.saturating_duration_since(asked.at) < FOLLOWS_WITHIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        order.used(3, ms(start, 10));
        order.used(2, ms(start, 20));
        assert_eq!(sorted(&order, &[1, 2, 3, 4]), [2, 3, 1, 4]);
        order.used(3, ms(start, 30));
        assert_eq!(sorted(&order, &[1, 2, 3, 4]), [3, 2, 1, 4]);
    }

    /// Every order in which what macOS told can come.
    #[test]
    fn what_comes_late_goes_where_it_belongs() {
        let start = Instant::now();
        #[derive(Clone, Copy)]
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
        for turn in permutations(told.len()) {
            let mut order = Order::default();
            for index in &turn {
                match told[*index] {
                    Told::Began => order.began(vec![1, 2, 3, 4, 5]),
                    Told::Used(id, at) => order.used(id, ms(start, at)),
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
        order.used(2, start);
        order.closed(2);
        // macOS can give the number to another window.
        assert_eq!(sorted(&order, &[2, 1]), [1, 2]);
    }

    #[test]
    fn a_switch_counts_once_the_app_is_in_front_until_macos_tells() {
        let start = Instant::now();
        let mut order = Order::default();
        order.began(vec![1, 2, 3]);
        order.asked(3, APP, start);
        let now =
            |order: &Order, in_front, at| sorted_with(order, &[1, 2, 3], in_front, ms(start, at));
        assert_eq!(now(&order, Some(APP), 5), [3, 1, 2]);
        assert_eq!(now(&order, Some(8), 5), [1, 2, 3]);
        assert_eq!(now(&order, None, 5), [1, 2, 3]);
        assert_eq!(now(&order, Some(APP), 999), [3, 1, 2]);
        assert_eq!(now(&order, Some(APP), 1000), [1, 2, 3]);
        // The app stayed in another of its windows.
        order.used(2, ms(start, 20));
        assert_eq!(now(&order, Some(APP), 30), [2, 1, 3]);
    }

    #[test]
    fn what_was_before_a_switch_says_nothing_of_it() {
        let start = Instant::now();
        let mut order = Order::default();
        order.began(vec![1, 2]);
        order.asked(2, APP, ms(start, 10));
        order.used(1, ms(start, 9));
        assert_eq!(
            sorted_with(&order, &[1, 2], Some(APP), ms(start, 20)),
            [2, 1]
        );
    }

    #[test]
    fn an_app_is_ours_for_a_second_whether_macos_told_or_not() {
        let start = Instant::now();
        let mut order = Order::default();
        assert!(!order.is_ours(APP, start));
        order.asked(2, APP, start);
        for _ in 0..2 {
            assert!(order.is_ours(APP, ms(start, 999)));
            assert!(!order.is_ours(APP, ms(start, 1000)));
            assert!(!order.is_ours(8, ms(start, 5)));
            order.used(2, ms(start, 20));
        }
    }

    #[test]
    fn a_switch_to_a_closed_window_is_forgotten() {
        let start = Instant::now();
        let mut order = Order::default();
        order.asked(2, APP, start);
        order.closed(2);
        assert!(!order.is_ours(APP, start));
    }

    fn permutations(count: usize) -> Vec<Vec<usize>> {
        if count == 0 {
            return vec![Vec::new()];
        }
        permutations(count - 1)
            .into_iter()
            .flat_map(|shorter| {
                (0..count).map(move |place| {
                    let mut longer = shorter.clone();
                    longer.insert(place, count - 1);
                    longer
                })
            })
            .collect()
    }
}
