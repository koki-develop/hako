//! How far the card is from where it first was, as it goes with its text. Pure, no Tauri
//! types.
//!
//! Chromium tells where a text is a third of a second late while the page scrolls, and then
//! of many steps at once. So the card goes ahead by what the wheel was turned, and what the
//! app says then takes the place of that.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::support::placement::{Frame, Point};

/// How long a turn of the wheel counts that the app says nothing of: at the end of a page,
/// nothing scrolls.
const LATE_AT_MOST: Duration = Duration::from_millis(450);

pub struct Following {
    /// Where the text was at first.
    first: Frame,
    last: Frame,
    /// The turns of the wheel that the app is still to tell of, in points.
    ahead: VecDeque<(Instant, f64)>,
    /// Whether a turn up, and one down, moved nothing the last time: at the end of a page, or
    /// over another part of it, as Chromium does not say what scrolls.
    moves_nothing: [bool; 2],
}

impl Following {
    pub fn new(first: Frame) -> Following {
        Following {
            first,
            last: first,
            ahead: VecDeque::new(),
            moves_nothing: [false; 2],
        }
    }

    /// The wheel was turned over what scrolls the text, in an app that tells of that late.
    pub fn turned(&mut self, by: f64, now: Instant) {
        // A trackpad tells of its start and its end with a turn of nothing.
        if by != 0.0 && !self.moves_nothing[way(by)] {
            self.ahead.push_back((now, by));
        }
    }

    /// The app says that the text is there.
    pub fn is_at(&mut self, at: Frame) {
        let mut told = moved(self.last, at).y;
        self.last = at;
        if told != 0.0 {
            self.moves_nothing = [false; 2];
        }
        while let Some((_, by)) = self.ahead.front_mut() {
            if told * *by <= 0.0 {
                break;
            }
            if told.abs() < by.abs() {
                *by -= told;
                break;
            }
            told -= *by;
            self.ahead.pop_front();
        }
    }

    /// How far the card is to be from where it was at first.
    pub fn by(&mut self, now: Instant) -> Point {
        let is_late = |since: &Instant| now.duration_since(*since) > LATE_AT_MOST;
        while let Some((_, by)) = self.ahead.pop_front_if(|(since, _)| is_late(since)) {
            self.moves_nothing[way(by)] = true;
        }
        let Point { x, y } = moved(self.first, self.last);
        let ahead: f64 = self.ahead.iter().map(|(_, by)| by).sum();
        Point { x, y: y + ahead }
    }
}

fn way(by: f64) -> usize {
    usize::from(by > 0.0)
}

/// How far a text went. Of one that is partly out of sight, some apps say where the rest is:
/// its end at the edge stays there, and the other one tells.
fn moved(from: Frame, to: Frame) -> Point {
    let further = |start: f64, end: f64| if end.abs() > start.abs() { end } else { start };
    let (x, y) = (to.x - from.x, to.y - from.y);
    Point {
        x: further(x, x + to.width - from.width),
        y: further(y, y + to.height - from.height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Frame = Frame {
        x: 100.0,
        y: 400.0,
        width: 300.0,
        height: 60.0,
    };

    fn lower(by: f64) -> Frame {
        Frame {
            y: FIRST.y + by,
            ..FIRST
        }
    }

    #[test]
    fn goes_where_the_text_goes() {
        let now = Instant::now();
        let mut following = Following::new(FIRST);
        following.is_at(Frame {
            x: 130.0,
            ..lower(-48.0)
        });
        assert_eq!(following.by(now), Point { x: 30.0, y: -48.0 });
        following.is_at(FIRST);
        assert_eq!(following.by(now), Point { x: 0.0, y: 0.0 });
    }

    #[test]
    fn goes_by_the_end_that_is_still_in_sight() {
        let mut following = Following::new(FIRST);
        // The top is at the edge, and the bottom goes on.
        following.is_at(Frame {
            y: 380.0,
            height: 20.0,
            ..FIRST
        });
        assert_eq!(following.by(Instant::now()).y, -60.0);
    }

    #[test]
    fn goes_ahead_by_the_wheel_until_the_app_tells() {
        let now = Instant::now();
        let mut following = Following::new(FIRST);
        following.turned(0.0, now);
        for _ in 0..4 {
            following.turned(-6.0, now);
        }
        assert_eq!(following.by(now).y, -24.0);
        // It tells of some of them at once, and then of the rest.
        following.is_at(lower(-15.0));
        assert_eq!(following.by(now).y, -24.0);
        following.is_at(lower(-24.0));
        assert_eq!(following.by(now).y, -24.0);
        assert!(following.ahead.is_empty());
    }

    #[test]
    fn comes_back_where_nothing_scrolled() {
        let now = Instant::now();
        let mut following = Following::new(FIRST);
        following.turned(-6.0, now);
        following.is_at(FIRST);
        assert_eq!(following.by(now).y, -6.0);
        let later = now + LATE_AT_MOST * 2;
        assert_eq!(following.by(later).y, 0.0);
        // It does not do so again and again.
        following.turned(-6.0, later);
        assert_eq!(following.by(later).y, 0.0);
        following.turned(6.0, later);
        assert_eq!(following.by(later).y, 6.0);
        // Once the text goes, the wheel is over what it is in.
        following.is_at(lower(-10.0));
        following.turned(-6.0, later);
        assert_eq!(following.by(later).y, -10.0);
    }

    #[test]
    fn a_text_that_went_the_other_way_takes_no_turn_with_it() {
        let now = Instant::now();
        let mut following = Following::new(FIRST);
        following.turned(-6.0, now);
        // Something above it on the page got larger.
        following.is_at(lower(40.0));
        assert_eq!(following.by(now).y, 34.0);
    }
}
