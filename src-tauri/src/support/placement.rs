//! Where the windows go, as plain arithmetic over what the windowing
//! layer reports. Nothing here touches a window, so it runs in a unit test.

/// A display as `tauri::Monitor` reports it: its origin and size multiplied by
/// its own scale factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
}

/// A position in the points macOS lays windows out in, shared by every display.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The top-left corner for a launcher `window_width` points wide: centred
/// across the display under the cursor, a quarter of the way down it.
///
/// `cursor` is the cursor as `tauri::AppHandle::cursor_position` reports it,
/// multiplied by the scale factor of `primary` whichever display it is on.
/// The launcher goes to `primary` when the cursor is on none of `displays`.
pub fn launcher_position(
    cursor: Point,
    primary: Display,
    displays: &[Display],
    window_width: f64,
) -> Point {
    let screen = Frame::under(cursor, primary, displays);
    Point {
        x: (screen.x + (screen.width - window_width) / 2.0).round(),
        y: (screen.y + screen.height / 4.0).round(),
    }
}

/// The top-left corner for a window of that size in points, in the middle of
/// the display under the cursor, which is found as for the launcher.
pub fn centre(
    cursor: Point,
    primary: Display,
    displays: &[Display],
    window_width: f64,
    window_height: f64,
) -> Point {
    let screen = Frame::under(cursor, primary, displays);
    screen.centre(window_width, window_height)
}

/// Whether some of the place is on one of the displays.
pub fn is_on(place: Frame, displays: &[Display]) -> bool {
    displays
        .iter()
        .map(|display| Frame::of(*display))
        .any(|on| {
            place.x < on.x + on.width
                && on.x < place.x + place.width
                && place.y < on.y + on.height
                && on.y < place.y + place.height
        })
}

/// The display under the cursor, which is found as for the launcher.
pub fn under(cursor: Point, primary: Display, displays: &[Display]) -> Display {
    let cursor = Point {
        x: cursor.x / primary.scale_factor,
        y: cursor.y / primary.scale_factor,
    };
    the_one_with(cursor, displays).unwrap_or(primary)
}

fn the_one_with(point: Point, displays: &[Display]) -> Option<Display> {
    let holds = |display: &&Display| Frame::of(**display).contains(point);
    displays.iter().find(holds).copied()
}

/// How far a window is from what it is beside.
const GAP: f64 = 16.0;

/// The top-left corner for a window of that size in points, beside another: on
/// its right, else on its left, and at the right edge of its display when
/// neither has room. Without another, at the right edge of the display under
/// the cursor, which is found as for the launcher.
pub fn beside(
    other: Option<Frame>,
    cursor: Point,
    primary: Display,
    displays: &[Display],
    window_width: f64,
    window_height: f64,
) -> Point {
    let screen = other
        .and_then(|other| Frame::of_the_one_with(other.middle(), displays))
        .unwrap_or_else(|| Frame::under(cursor, primary, displays));
    let edge = screen.x + screen.width - window_width - GAP;
    let around = other.unwrap_or(screen);
    let x = other
        .and_then(|other| {
            let right = other.x + other.width + GAP;
            let left = other.x - GAP - window_width;
            [right, left]
                .into_iter()
                .find(|x| (screen.x..=edge + GAP).contains(x))
        })
        .unwrap_or(edge);
    let highest = screen.y + GAP;
    let lowest = (screen.y + screen.height - window_height - GAP).max(highest);
    Point {
        x: x.round(),
        y: (around.middle().y - window_height / 2.0)
            .clamp(highest, lowest)
            .round(),
    }
}

/// How far a notice is from the bottom of its display, which leaves the text field at
/// the bottom of a chat free.
const NOTICE_ABOVE_THE_BOTTOM: f64 = 96.0;

/// How far a notice is from the Dock at least.
const NOTICE_ABOVE_THE_DOCK: f64 = 24.0;

/// The top-left corner for a notice of that size in points: at the bottom of the display,
/// in the middle.
pub fn at_the_bottom(screen: Screen, width: f64, height: f64) -> Point {
    let Screen { frame, usable } = screen;
    let bottom = frame.y + frame.height;
    // A Dock that hides itself still takes a few points, which come to less than the first.
    let dock = bottom - (usable.y + usable.height);
    let above = NOTICE_ABOVE_THE_BOTTOM.max(dock + NOTICE_ABOVE_THE_DOCK);
    Point {
        x: (frame.x + (frame.width - width) / 2.0).round(),
        y: (bottom - above - height).round(),
    }
}

/// How far the clipboard history over the launcher is from the top left corner of the
/// launcher: to the right, and down past the input, so that what is typed there shows.
const OVER_RIGHT: f64 = 20.0;
const OVER_DOWN: f64 = 72.0;

/// The top-left corner for the clipboard history over a launcher that is there.
pub fn over(launcher: Frame) -> Point {
    Point {
        x: launcher.x + OVER_RIGHT,
        y: launcher.y + OVER_DOWN,
    }
}

/// A display as macOS has it, in points from the top left of the primary one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub frame: Frame,
    /// What the menu bar and the Dock leave of it.
    pub usable: Frame,
}

impl Screen {
    /// The display a window at `window` is on: the one it covers the most of, and the
    /// first, which macOS has the primary one be, when it is on none.
    pub fn of(window: Frame, screens: &[Screen]) -> Option<Screen> {
        let mut found = screens.first()?;
        let mut most = 0.0;
        for screen in screens {
            let covered = shared(window, screen.frame);
            if covered > most {
                (found, most) = (screen, covered);
            }
        }
        Some(*found)
    }
}

/// How much two frames have in common, in square points.
fn shared(one: Frame, other: Frame) -> f64 {
    let along = |start: f64, length: f64, other_start: f64, other_length: f64| {
        ((start + length).min(other_start + other_length) - start.max(other_start)).max(0.0)
    };
    along(one.x, one.width, other.x, other.width) * along(one.y, one.height, other.y, other.height)
}

/// The frame of a window or a display, in points.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    /// The display under the cursor, or `primary` when it is on none. The
    /// cursor is in the units of [`launcher_position`].
    fn under(cursor: Point, primary: Display, displays: &[Display]) -> Self {
        Self::of(under(cursor, primary, displays))
    }

    fn of_the_one_with(point: Point, displays: &[Display]) -> Option<Self> {
        the_one_with(point, displays).map(Self::of)
    }

    fn middle(&self) -> Point {
        Point {
            x: self.x + self.width / 2.0,
            y: self.y + self.height / 2.0,
        }
    }

    /// The top-left corner for a window of that size in the middle.
    pub fn centre(&self, width: f64, height: f64) -> Point {
        Point {
            x: (self.x + (self.width - width) / 2.0).round(),
            y: (self.y + (self.height - height) / 2.0).round(),
        }
    }

    pub fn of(display: Display) -> Self {
        Self {
            x: f64::from(display.x) / display.scale_factor,
            y: f64::from(display.y) / display.scale_factor,
            width: f64::from(display.width) / display.scale_factor,
            height: f64::from(display.height) / display.scale_factor,
        }
    }

    /// The part of it that is in the other, which there may be none of.
    #[cfg(all(feature = "claude-code", any(target_os = "macos", test)))]
    pub fn within(&self, other: Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let width = (self.x + self.width).min(other.x + other.width) - x;
        let height = (self.y + self.height).min(other.y + other.height) - y;
        (width >= 0.0 && height >= 0.0).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }

    /// The right and bottom edges belong to the neighbouring display.
    pub fn contains(&self, point: Point) -> bool {
        (self.x..self.x + self.width).contains(&point.x)
            && (self.y..self.y + self.height).contains(&point.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW_WIDTH: f64 = 750.0;

    const RETINA: Display = Display {
        x: 0,
        y: 0,
        width: 3024,
        height: 1964,
        scale_factor: 2.0,
    };

    #[test]
    fn tells_a_place_that_is_partly_on_a_display_from_one_that_is_on_none() {
        let beside = Display { x: 3024, ..RETINA };
        let at = |x, y| Frame {
            x,
            y,
            width: 800.0,
            height: 1.0,
        };
        for (x, y, on_one, on_both) in [
            (100.0, 100.0, true, true),
            (1400.0, 100.0, true, true),
            (-700.0, 100.0, true, true),
            (-800.0, 100.0, false, false),
            (1600.0, 100.0, false, true),
            (100.0, 982.0, false, false),
        ] {
            assert_eq!(is_on(at(x, y), &[RETINA]), on_one, "{x}, {y}");
            assert_eq!(is_on(at(x, y), &[RETINA, beside]), on_both, "{x}, {y}");
        }
    }

    #[cfg(feature = "claude-code")]
    #[test]
    fn gives_the_part_of_a_frame_that_is_in_another() {
        let frame = |x, y, width, height| Frame {
            x,
            y,
            width,
            height,
        };
        let window = frame(100.0, 100.0, 400.0, 300.0);
        for (text, shown) in [
            (
                frame(120.0, 120.0, 50.0, 20.0),
                Some(frame(120.0, 120.0, 50.0, 20.0)),
            ),
            (
                frame(120.0, 80.0, 50.0, 40.0),
                Some(frame(120.0, 100.0, 50.0, 20.0)),
            ),
            (frame(120.0, 20.0, 50.0, 40.0), None),
            (frame(600.0, 120.0, 50.0, 40.0), None),
        ] {
            assert_eq!(text.within(window), shown, "{text:?}");
        }
    }

    #[test]
    fn centres_across_and_sits_a_quarter_down_a_single_display() {
        let display = Display {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        let cursor = Point { x: 100.0, y: 100.0 };

        let position = launcher_position(cursor, display, &[display], WINDOW_WIDTH);

        assert_eq!(position, Point { x: 585.0, y: 270.0 });
    }

    #[test]
    fn works_in_points_on_a_retina_display() {
        let cursor = Point { x: 200.0, y: 200.0 };

        let position = launcher_position(cursor, RETINA, &[RETINA], WINDOW_WIDTH);

        assert_eq!(position, Point { x: 381.0, y: 246.0 });
    }

    #[test]
    fn follows_the_cursor_to_an_external_display_beside_a_retina_one() {
        // 1920x1080 at 1x, to the right of a 1512-point-wide Retina display.
        let external = Display {
            x: 1512,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        // The point (2000, 500), reported at the Retina display's scale.
        let cursor = Point {
            x: 4000.0,
            y: 1000.0,
        };

        let position = launcher_position(cursor, RETINA, &[RETINA, external], WINDOW_WIDTH);

        assert_eq!(
            position,
            Point {
                x: 2097.0,
                y: 270.0
            }
        );
    }

    #[test]
    fn follows_the_cursor_to_a_retina_display_beside_another() {
        // 1920x1080 points at 2x, to the right of a 1512-point-wide Retina
        // display and 100 points lower.
        let external = Display {
            x: 3024,
            y: 200,
            width: 3840,
            height: 2160,
            scale_factor: 2.0,
        };
        // The point (2000, 500), reported at the Retina display's scale.
        let cursor = Point {
            x: 4000.0,
            y: 1000.0,
        };

        let position = launcher_position(cursor, RETINA, &[RETINA, external], WINDOW_WIDTH);

        assert_eq!(
            position,
            Point {
                x: 2097.0,
                y: 370.0
            }
        );
    }

    #[test]
    fn stays_on_the_retina_display_while_the_cursor_is_on_it() {
        let external = Display {
            x: 1512,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        // The point (1000, 500), reported at the Retina display's scale. Read
        // as a point as it stands, it would be on the external display.
        let cursor = Point {
            x: 2000.0,
            y: 1000.0,
        };

        let position = launcher_position(cursor, RETINA, &[external, RETINA], WINDOW_WIDTH);

        assert_eq!(position, Point { x: 381.0, y: 246.0 });
    }

    #[test]
    fn follows_the_cursor_to_a_display_left_of_and_above_the_primary() {
        let primary = Display {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        let left = Display {
            x: -2560,
            y: -360,
            width: 2560,
            height: 1440,
            scale_factor: 1.0,
        };
        let cursor = Point {
            x: -1000.0,
            y: -100.0,
        };

        let position = launcher_position(cursor, primary, &[primary, left], WINDOW_WIDTH);

        assert_eq!(position, Point { x: -1655.0, y: 0.0 });
    }

    #[test]
    fn gives_a_shared_edge_to_the_display_that_starts_there() {
        let left = Display {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        let right = Display {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        let cursor = Point {
            x: 1920.0,
            y: 500.0,
        };

        let position = launcher_position(cursor, left, &[left, right], WINDOW_WIDTH);

        assert_eq!(
            position,
            Point {
                x: 2505.0,
                y: 270.0
            }
        );
    }

    #[test]
    fn falls_back_to_the_primary_display_when_the_cursor_is_on_none() {
        let primary = Display {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        let right = Display {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        let cursor = Point {
            x: 500.0,
            y: 5000.0,
        };

        let position = launcher_position(cursor, primary, &[primary, right], WINDOW_WIDTH);

        assert_eq!(position, Point { x: 585.0, y: 270.0 });
    }

    #[test]
    fn falls_back_to_the_primary_display_when_no_display_is_listed() {
        let primary = Display {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        let cursor = Point { x: 100.0, y: 100.0 };

        let position = launcher_position(cursor, primary, &[], WINDOW_WIDTH);

        assert_eq!(position, Point { x: 585.0, y: 270.0 });
    }

    #[test]
    fn centres_a_window_on_the_display_under_the_cursor() {
        // 1920x1080 at 1x, to the right of a 1512-point-wide Retina display.
        let external = Display {
            x: 1512,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };
        let displays = [RETINA, external];
        let on_retina = Point { x: 200.0, y: 200.0 };
        // The point (2000, 500), reported at the Retina display's scale.
        let on_external = Point {
            x: 4000.0,
            y: 1000.0,
        };

        assert_eq!(
            centre(on_retina, RETINA, &displays, 580.0, 220.0),
            Point { x: 466.0, y: 381.0 }
        );
        assert_eq!(
            centre(on_external, RETINA, &displays, 580.0, 220.0),
            Point {
                x: 2182.0,
                y: 430.0
            }
        );
    }

    #[test]
    fn rounds_to_whole_points() {
        // 1470x957 points at 2x: neither the centre nor the quarter is whole.
        let display = Display {
            x: 0,
            y: 0,
            width: 2940,
            height: 1914,
            scale_factor: 2.0,
        };
        let cursor = Point { x: 100.0, y: 100.0 };

        let position = launcher_position(cursor, display, &[display], 751.0);

        assert_eq!(position, Point { x: 360.0, y: 239.0 });
    }

    const DISPLAY: Display = Display {
        x: 0,
        y: 0,
        width: 1440,
        height: 900,
        scale_factor: 1.0,
    };

    fn beside_at(other: Option<Frame>, displays: &[Display]) -> Point {
        let cursor = Point { x: 10.0, y: 10.0 };
        beside(other, cursor, displays[0], displays, 400.0, 340.0)
    }

    fn settings_at(x: f64, y: f64) -> Option<Frame> {
        Some(Frame {
            x,
            y,
            width: 720.0,
            height: 600.0,
        })
    }

    #[test]
    fn goes_to_the_right_of_the_other_window_and_as_high() {
        let position = beside_at(settings_at(100.0, 80.0), &[DISPLAY]);
        assert_eq!(position, Point { x: 836.0, y: 210.0 });
    }

    #[test]
    fn goes_to_the_left_when_there_is_no_room_on_the_right() {
        let position = beside_at(settings_at(600.0, 80.0), &[DISPLAY]);
        assert_eq!(position, Point { x: 184.0, y: 210.0 });
    }

    #[test]
    fn goes_to_the_edge_of_the_display_when_neither_side_has_room() {
        let position = beside_at(settings_at(360.0, 80.0), &[DISPLAY]);
        assert_eq!(
            position,
            Point {
                x: 1024.0,
                y: 210.0
            }
        );
    }

    #[test]
    fn goes_to_the_edge_of_the_display_without_another_window() {
        let position = beside_at(None, &[DISPLAY]);
        assert_eq!(
            position,
            Point {
                x: 1024.0,
                y: 280.0
            }
        );
    }

    #[test]
    fn stays_on_the_display_of_the_other_window() {
        let second = Display { x: 1440, ..DISPLAY };
        let position = beside_at(settings_at(1500.0, 80.0), &[DISPLAY, second]);
        assert_eq!(
            position,
            Point {
                x: 2236.0,
                y: 210.0
            }
        );
        // The room on its right is on the other display.
        let position = beside_at(settings_at(700.0, 80.0), &[DISPLAY, second]);
        assert_eq!(position, Point { x: 284.0, y: 210.0 });
    }

    #[test]
    fn does_not_leave_the_display_when_the_other_window_is_low() {
        let position = beside_at(settings_at(100.0, 600.0), &[DISPLAY]);
        assert_eq!(position, Point { x: 836.0, y: 544.0 });
    }

    /// A display with the menu bar at the top, and a Dock that takes as much of each side.
    fn screen(frame: Frame, [left, right, bottom]: [f64; 3]) -> Screen {
        const MENU_BAR: f64 = 33.0;
        let usable = Frame {
            x: frame.x + left,
            y: frame.y + MENU_BAR,
            width: frame.width - left - right,
            height: frame.height - MENU_BAR - bottom,
        };
        Screen { frame, usable }
    }

    const PRIMARY: Frame = Frame {
        x: 0.0,
        y: 0.0,
        width: 1470.0,
        height: 956.0,
    };

    fn notice(screen: Screen) -> (f64, f64) {
        let at = at_the_bottom(screen, 150.0, 40.0);
        // What is left under it.
        let below = screen.frame.y + screen.frame.height - (at.y + 40.0);
        (at.x - screen.frame.x, below)
    }

    #[test]
    fn a_notice_is_in_the_middle_at_the_bottom_wherever_the_dock_is() {
        for dock in [
            [0.0; 3],
            // It hides itself.
            [0.0, 0.0, 4.0],
            [80.0, 0.0, 0.0],
            [0.0, 80.0, 0.0],
        ] {
            assert_eq!(notice(screen(PRIMARY, dock)), (660.0, 96.0), "{dock:?}");
        }
    }

    #[test]
    fn a_notice_is_above_a_tall_dock_and_no_lower_over_a_short_one() {
        assert_eq!(notice(screen(PRIMARY, [0.0, 0.0, 100.0])), (660.0, 124.0));
        assert_eq!(notice(screen(PRIMARY, [0.0, 0.0, 72.0])), (660.0, 96.0));
        assert_eq!(notice(screen(PRIMARY, [0.0, 0.0, 40.0])), (660.0, 96.0));
    }

    #[test]
    fn the_history_over_the_launcher_leaves_what_is_typed_in_sight() {
        // On the primary display, and on one to the left of it and above.
        for (x, y) in [(377.0, 245.0), (-1305.5, -830.0)] {
            let launcher = Frame {
                x,
                y,
                width: 750.0,
                height: 60.0,
            };
            assert_eq!(
                over(launcher),
                Point {
                    x: x + 20.0,
                    y: y + 72.0
                }
            );
        }
    }

    #[test]
    fn a_notice_is_on_the_display_of_the_launcher() {
        let primary = screen(PRIMARY, [0.0, 0.0, 80.0]);
        for (x, y) in [
            (1470.0, 0.0),
            (-2560.0, -200.0),
            (-500.0, -1440.0),
            (0.0, 956.0),
        ] {
            let other = Frame {
                x,
                y,
                width: 2560.0,
                height: 1440.0,
            };
            let other = screen(other, [0.0; 3]);
            let launcher = Frame {
                x: x + 905.0,
                y: y + 360.0,
                width: 750.0,
                height: 385.0,
            };
            let found = Screen::of(launcher, &[primary, other]);
            assert_eq!(found, Some(other), "{x} {y}");
            assert_eq!(notice(other), (1205.0, 96.0), "{x} {y}");
        }
    }
}
