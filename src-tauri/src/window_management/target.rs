//! Where a window goes, as plain arithmetic in the points macOS lays windows out
//! in, which start at the top left of the primary display.

use serde::{Deserialize, Serialize};

use crate::placement::{Frame, Point};

/// Where on its display a window goes. The names are kept and shown by the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    /// All of it but the menu bar and the Dock, which is not a full screen window.
    Maximized,
}

#[cfg(test)]
impl Place {
    pub const ALL: [Self; 5] = [
        Self::LeftHalf,
        Self::RightHalf,
        Self::TopHalf,
        Self::BottomHalf,
        Self::Maximized,
    ];
}

/// A display as macOS has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub frame: Frame,
    /// What the menu bar and the Dock leave of it.
    pub usable: Frame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Side {
    Left,
    Right,
}

/// How wide the list of Stage Manager is, which macOS does not take off what is usable.
const STAGE_LIST: f64 = 150.0;

/// What a window at `window` can take of its display, beside the list of Stage Manager
/// when that is on a side. Its display is the one it covers the most of, and the first,
/// which macOS has the primary one be, when it is on none.
pub fn area_for(window: Frame, screens: &[Screen], stage_list: Option<Side>) -> Option<Frame> {
    let mut found = screens.first()?;
    let mut most = 0.0;
    for screen in screens {
        let covered = shared(window, screen.frame);
        if covered > most {
            (found, most) = (screen, covered);
        }
    }
    let mut area = found.usable;
    if let Some(side) = stage_list {
        area.width -= STAGE_LIST;
        if side == Side::Left {
            area.x += STAGE_LIST;
        }
    }
    Some(area)
}

/// How much two frames have in common, in square points.
fn shared(one: Frame, other: Frame) -> f64 {
    let along = |start: f64, length: f64, other_start: f64, other_length: f64| {
        ((start + length).min(other_start + other_length) - start.max(other_start)).max(0.0)
    };
    along(one.x, one.width, other.x, other.width) * along(one.y, one.height, other.y, other.height)
}

/// Where the window goes in the area. Of an odd length, the right and the bottom half
/// have the point that is left.
pub fn target(place: Place, area: Frame) -> Frame {
    let (left, top) = ((area.width / 2.0).floor(), (area.height / 2.0).floor());
    match place {
        Place::LeftHalf => Frame {
            width: left,
            ..area
        },
        Place::RightHalf => Frame {
            x: area.x + left,
            width: area.width - left,
            ..area
        },
        Place::TopHalf => Frame {
            height: top,
            ..area
        },
        Place::BottomHalf => Frame {
            y: area.y + top,
            height: area.height - top,
            ..area
        },
        Place::Maximized => area,
    }
}

/// The top-left corner for a window that has `width` and `height` where the target has
/// others: some do not get smaller or larger than they like. It keeps to the side it was
/// sent to, and is in the middle where the target reaches from side to side. One larger
/// than the area has its top left there, as its title bar is what moves it.
pub fn corner(width: f64, height: f64, target: Frame, area: Frame) -> Point {
    Point {
        x: along(width, (target.x, target.width), (area.x, area.width)),
        y: along(height, (target.y, target.height), (area.y, area.height)),
    }
}

fn along(length: f64, target: (f64, f64), area: (f64, f64)) -> f64 {
    let (start, whole) = area;
    if length >= whole - NEAR {
        start
    } else if is_near(length, target.1) {
        target.0
    } else if target.1 >= whole {
        start + ((whole - length) / 2.0).floor()
    } else if target.0 > start {
        start + whole - length
    } else {
        start
    }
}

/// An app may round what it is given.
const NEAR: f64 = 1.0;

pub fn is_near(one: f64, other: f64) -> bool {
    (one - other).abs() <= NEAR
}

pub fn has_corner(frame: Frame, corner: Point) -> bool {
    is_near(frame.x, corner.x) && is_near(frame.y, corner.y)
}

pub fn has_size(frame: Frame, of: Frame) -> bool {
    is_near(frame.width, of.width) && is_near(frame.height, of.height)
}

/// Whether they are the same but for what an app rounds.
pub fn is_same(one: Frame, other: Frame) -> bool {
    has_corner(
        one,
        Point {
            x: other.x,
            y: other.y,
        },
    ) && has_size(one, other)
}

/// How far a window reaches out of the area, in points along both ways.
pub fn overhang(frame: Frame, area: Frame) -> f64 {
    let out = |start: f64, length: f64, area_start: f64, area_length: f64| {
        (area_start - start).max(0.0) + (start + length - area_start - area_length).max(0.0)
    };
    out(frame.x, frame.width, area.x, area.width) + out(frame.y, frame.height, area.y, area.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    /// 1920 by 1080, with the menu bar and the Dock.
    const FIRST: Screen = Screen {
        frame: Frame {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        },
        usable: Frame {
            x: 0.0,
            y: 25.0,
            width: 1920.0,
            height: 985.0,
        },
    };

    /// On its right, higher up, 1441 wide.
    const SECOND: Screen = Screen {
        frame: Frame {
            x: 1920.0,
            y: -200.0,
            width: 1441.0,
            height: 900.0,
        },
        usable: Frame {
            x: 1920.0,
            y: -175.0,
            width: 1441.0,
            height: 875.0,
        },
    };

    const BOTH: [Screen; 2] = [FIRST, SECOND];

    #[test]
    fn halves_an_area_without_a_gap_or_a_point_left_over() {
        let area = frame(1920.0, -175.0, 1441.0, 875.0);
        assert_eq!(
            Place::ALL.map(|place| target(place, area)),
            [
                frame(1920.0, -175.0, 720.0, 875.0),
                frame(2640.0, -175.0, 721.0, 875.0),
                frame(1920.0, -175.0, 1441.0, 437.0),
                frame(1920.0, 262.0, 1441.0, 438.0),
                area,
            ]
        );
    }

    #[test]
    fn a_window_stays_on_the_display_it_covers_the_most_of() {
        let mostly_on_second = frame(1800.0, 100.0, 600.0, 400.0);
        let mostly_on_first = frame(1500.0, 100.0, 600.0, 400.0);
        let as_much_on_both = frame(1720.0, 100.0, 400.0, 400.0);
        assert_eq!(area_for(mostly_on_second, &BOTH, None), Some(SECOND.usable));
        assert_eq!(area_for(mostly_on_first, &BOTH, None), Some(FIRST.usable));
        assert_eq!(area_for(as_much_on_both, &BOTH, None), Some(FIRST.usable));
    }

    #[test]
    fn a_window_on_no_display_goes_to_the_primary_one() {
        let away = frame(9000.0, 9000.0, 600.0, 400.0);
        assert_eq!(area_for(away, &BOTH, None), Some(FIRST.usable));
        assert_eq!(area_for(away, &[], None), None);
    }

    #[test]
    fn leaves_the_list_of_stage_manager_its_side() {
        let window = frame(100.0, 100.0, 600.0, 400.0);
        assert_eq!(
            area_for(window, &BOTH, Some(Side::Left)),
            Some(frame(STAGE_LIST, 25.0, 1920.0 - STAGE_LIST, 985.0))
        );
        assert_eq!(
            area_for(window, &BOTH, Some(Side::Right)),
            Some(frame(0.0, 25.0, 1920.0 - STAGE_LIST, 985.0))
        );
    }

    /// The corners of a window of that size for each place.
    fn corners(width: f64, height: f64) -> [(f64, f64); 5] {
        let area = frame(100.0, 50.0, 1000.0, 800.0);
        Place::ALL.map(|place| {
            let corner = corner(width, height, target(place, area), area);
            (corner.x, corner.y)
        })
    }

    #[test]
    fn a_window_that_is_too_wide_keeps_to_the_side_it_was_sent_to() {
        // Of a half: 500 by 800, or 1000 by 400.
        assert_eq!(corners(600.0, 800.0)[..2], [(100.0, 50.0), (500.0, 50.0)]);
        assert_eq!(
            corners(1000.0, 500.0)[2..4],
            [(100.0, 50.0), (100.0, 350.0)]
        );
    }

    #[test]
    fn a_window_that_stays_small_is_in_the_middle_of_where_it_would_reach_across() {
        assert_eq!(
            corners(300.0, 200.0),
            [
                (100.0, 350.0),
                (800.0, 350.0),
                (450.0, 50.0),
                (450.0, 650.0),
                (450.0, 350.0),
            ]
        );
    }

    #[test]
    fn a_window_larger_than_the_area_shows_its_title_bar() {
        assert_eq!(corners(1200.0, 900.0), [(100.0, 50.0); 5]);
    }

    #[test]
    fn a_window_a_point_off_is_where_it_was_sent() {
        assert_eq!(corners(501.0, 799.0)[1], (600.0, 50.0));
    }

    #[test]
    fn counts_how_far_a_window_reaches_out() {
        let area = frame(100.0, 50.0, 1000.0, 800.0);
        assert_eq!(overhang(area, area), 0.0);
        assert_eq!(overhang(frame(90.0, 60.0, 1100.0, 800.0), area), 110.0);
    }
}
