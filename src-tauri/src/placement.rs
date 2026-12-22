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
#[derive(Clone, Copy, Debug, PartialEq)]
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
    let screen = Screen::under(cursor, primary, displays);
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
    let screen = Screen::under(cursor, primary, displays);
    Point {
        x: (screen.x + (screen.width - window_width) / 2.0).round(),
        y: (screen.y + (screen.height - window_height) / 2.0).round(),
    }
}

/// A display's frame in points.
struct Screen {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Screen {
    /// The display under the cursor, or `primary` when it is on none. The
    /// cursor is in the units of [`launcher_position`].
    fn under(cursor: Point, primary: Display, displays: &[Display]) -> Self {
        let cursor = Point {
            x: cursor.x / primary.scale_factor,
            y: cursor.y / primary.scale_factor,
        };
        displays
            .iter()
            .map(|display| Self::of(*display))
            .find(|screen| screen.contains(cursor))
            .unwrap_or_else(|| Self::of(primary))
    }

    fn of(display: Display) -> Self {
        Self {
            x: f64::from(display.x) / display.scale_factor,
            y: f64::from(display.y) / display.scale_factor,
            width: f64::from(display.width) / display.scale_factor,
            height: f64::from(display.height) / display.scale_factor,
        }
    }

    /// The right and bottom edges belong to the neighbouring display.
    fn contains(&self, point: Point) -> bool {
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
}
