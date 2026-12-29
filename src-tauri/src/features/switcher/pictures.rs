//! The pictures of the windows, and which are to be taken next. They are kept in
//! memory alone, for the list to show at once the next time. Pure, no Tauri types.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::order::Id;

/// How many are taken at once. One takes about twice as long for all, and four are
/// not faster on every Mac. The Macs of CI took 0.4 to 0.8 seconds for 20.
const AT_ONCE: usize = 2;

/// How long one can take before the next goes ahead of it. Its picture still
/// counts when it comes.
const GOES_ON_AFTER: Duration = Duration::from_secs(5);

/// A PNG.
#[derive(Clone, Debug)]
pub struct Picture {
    pub png: Arc<Vec<u8>>,
    /// No two have the same one while Hako runs.
    pub number: u64,
}

#[derive(Debug, Default)]
pub struct Pictures {
    kept: HashMap<Id, Picture>,
    /// How many there were so far.
    count: u64,
    waiting: VecDeque<Id>,
    taking: Vec<(Id, Instant)>,
}

impl Pictures {
    pub fn of(&self, window: Id) -> Option<&Picture> {
        self.kept.get(&window)
    }

    /// The list shows these windows, in this order: each gets a new picture. Gives
    /// those to take now. Those of a list that is over are not taken any more.
    #[must_use]
    pub fn want(&mut self, windows: &[Id], now: Instant) -> Vec<Id> {
        let taking: Vec<Id> = self.fresh(now).map(|(id, _)| id).collect();
        self.waiting = windows
            .iter()
            .copied()
            .filter(|id| !taking.contains(id))
            .collect();
        self.next(now)
    }

    /// The list is over.
    pub fn want_no_more(&mut self) {
        self.waiting.clear();
    }

    /// One was taken, or could not be, and the picture from before stays. Gives
    /// those to take now.
    #[must_use]
    pub fn came(&mut self, window: Id, picture: Option<Vec<u8>>, now: Instant) -> Vec<Id> {
        let asked = self.taking.iter().position(|(id, _)| *id == window);
        // Without that it closed meanwhile, or the permission is gone.
        if let Some(asked) = asked {
            self.taking.swap_remove(asked);
            if let Some(png) = picture {
                self.count += 1;
                let png = Arc::new(png);
                let number = self.count;
                self.kept.insert(window, Picture { png, number });
            }
        }
        self.next(now)
    }

    /// Those to take now, also because one takes too long. It is asked for again at the
    /// time [`Pictures::goes_on_at`] says.
    #[must_use]
    pub fn next(&mut self, now: Instant) -> Vec<Id> {
        let room = AT_ONCE
            .saturating_sub(self.fresh(now).count())
            .min(self.waiting.len());
        let next: Vec<Id> = self.waiting.drain(..room).collect();
        // One that never came is taken anew.
        self.taking.retain(|(id, _)| !next.contains(id));
        self.taking.extend(next.iter().map(|id| (*id, now)));
        next
    }

    pub fn goes_on_at(&self, now: Instant) -> Option<Instant> {
        if self.waiting.is_empty() {
            return None;
        }
        self.fresh(now)
            .map(|(_, since)| since + GOES_ON_AFTER)
            .min()
    }

    /// Those being taken that hold up others.
    fn fresh(&self, now: Instant) -> impl Iterator<Item = (Id, Instant)> {
        self.taking
            .iter()
            .copied()
            .filter(move |(_, since)| now.saturating_duration_since(*since) < GOES_ON_AFTER)
    }

    /// Drops the pictures of windows that are closed.
    pub fn keep_only(&mut self, open: &[Id]) {
        self.kept.retain(|id, _| open.contains(id));
        self.waiting.retain(|id| open.contains(id));
        self.taking.retain(|(id, _)| open.contains(id));
    }

    /// Hako may not see the windows any more.
    pub fn drop_all(&mut self) {
        *self = Pictures {
            count: self.count,
            ..Pictures::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(byte: u8) -> Option<Vec<u8>> {
        Some(vec![byte])
    }

    fn of(pictures: &Pictures, window: Id) -> Option<u8> {
        pictures.of(window).map(|picture| picture.png[0])
    }

    #[test]
    fn takes_two_at_once_in_the_order_of_the_list() {
        let now = Instant::now();
        let mut pictures = Pictures::default();

        assert_eq!(pictures.want(&[3, 1, 2, 4], now), [3, 1]);
        assert_eq!(pictures.came(1, picture(1), now), [2]);
        assert_eq!(pictures.came(3, None, now), [4]);
        assert!(pictures.came(2, picture(2), now).is_empty());

        assert_eq!(of(&pictures, 1), Some(1));
        assert_eq!(of(&pictures, 3), None);
        assert!(pictures.came(4, picture(4), now).is_empty());
    }

    #[test]
    fn one_that_takes_long_holds_up_no_other_and_still_counts() {
        let start = Instant::now();
        let late = start + GOES_ON_AFTER;
        let mut pictures = Pictures::default();
        assert_eq!(pictures.want(&[1, 2, 3, 4], start), [1, 2]);
        assert_eq!(pictures.goes_on_at(start), Some(late));

        assert!(pictures.next(late - Duration::from_millis(1)).is_empty());
        assert_eq!(pictures.next(late), [3, 4]);
        assert_eq!(pictures.goes_on_at(late), None);
        assert!(pictures.came(1, picture(1), late).is_empty());

        assert_eq!(of(&pictures, 1), Some(1));
    }

    #[test]
    fn one_that_never_comes_is_taken_again_for_the_next_list() {
        let start = Instant::now();
        let mut pictures = Pictures::default();
        assert_eq!(pictures.want(&[1], start), [1]);
        let later = start + GOES_ON_AFTER * 10;
        assert_eq!(pictures.want(&[1, 2, 3], later), [1, 2]);
        assert_eq!(pictures.goes_on_at(later), Some(later + GOES_ON_AFTER));
        assert_eq!(pictures.came(1, picture(1), later), [3]);
        assert_eq!(of(&pictures, 1), Some(1));
    }

    #[test]
    fn the_picture_from_before_stays_until_a_new_one_comes() {
        let now = Instant::now();
        let mut pictures = Pictures::default();
        let _ = pictures.want(&[1], now);
        let _ = pictures.came(1, picture(1), now);

        assert_eq!(pictures.want(&[1], now), [1]);
        assert_eq!(of(&pictures, 1), Some(1));
        let _ = pictures.came(1, None, now);
        assert_eq!(of(&pictures, 1), Some(1));
        assert_eq!(pictures.want(&[1], now), [1]);
        let _ = pictures.came(1, picture(2), now);
        assert_eq!(of(&pictures, 1), Some(2));
    }

    #[test]
    fn each_has_a_number_of_its_own_also_after_all_were_dropped() {
        let now = Instant::now();
        let mut pictures = Pictures::default();
        let take = |pictures: &mut Pictures| {
            let _ = pictures.want(&[1], now);
            let _ = pictures.came(1, picture(1), now);
            pictures.of(1).unwrap().number
        };
        let first = take(&mut pictures);
        let second = take(&mut pictures);
        pictures.drop_all();
        let third = take(&mut pictures);
        assert!(first < second && second < third);
    }

    #[test]
    fn a_list_that_is_over_has_no_more_taken() {
        let now = Instant::now();
        let mut pictures = Pictures::default();
        assert_eq!(pictures.want(&[1, 2, 3], now), [1, 2]);
        pictures.want_no_more();
        assert!(pictures.came(1, picture(1), now).is_empty());

        // The one still being taken is not taken twice.
        assert_eq!(pictures.want(&[2, 3], now), [3]);
        assert!(pictures.came(2, picture(2), now).is_empty());
        assert_eq!(of(&pictures, 2), Some(2));
    }

    #[test]
    fn nothing_is_kept_of_a_window_that_closed() {
        let now = Instant::now();
        let mut pictures = Pictures::default();
        let _ = pictures.want(&[1, 2, 3], now);
        let _ = pictures.came(1, picture(1), now);

        pictures.keep_only(&[3]);

        assert_eq!(of(&pictures, 1), None);
        // Its picture comes after it closed.
        let _ = pictures.came(2, picture(2), now);
        assert_eq!(of(&pictures, 2), None);
    }

    #[test]
    fn nothing_is_kept_without_the_permission() {
        let now = Instant::now();
        let mut pictures = Pictures::default();
        let _ = pictures.want(&[1, 2, 3], now);
        let _ = pictures.came(1, picture(1), now);

        pictures.drop_all();

        assert!(pictures.came(2, picture(2), now).is_empty());
        assert_eq!([1, 2, 3].map(|id| of(&pictures, id)), [None; 3]);
    }
}
