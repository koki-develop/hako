//! Where the card with a translation goes beside the text it is of. Only arithmetic, in
//! points from the top left of the primary display.
//!
//! The place is chosen once, before the translation is there, and stays on its side of the
//! text from then on: a card that jumps is lost to the eye. So it goes by how long the
//! translation is going to be, as far as the text tells, and one that gets longer than the
//! room there scrolls within the card. Only once the translation is in the place of the text,
//! what is left of the card goes to where that ends.

use crate::support::placement::{Frame, Point};

/// How high a line is taken to be around the pointer, for a text that no app says the place of.
const LINE_OF_TEXT: f64 = 20.0;

/// A line at the point, which is on one display.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn line_at(point: Point) -> Frame {
    Frame {
        x: point.x,
        y: point.y - LINE_OF_TEXT / 2.0,
        width: 1.0,
        height: LINE_OF_TEXT,
    }
}

/// How far the card is from the line above or below it.
const GAP: f64 = 10.0;
/// How far the card is from the text beside it.
const GAP_BESIDE: f64 = 16.0;
/// How far the card stays from the edges of the display.
const EDGE: f64 = 8.0;
/// How far the card reaches past the text on each side, which is how far its own text is from
/// its edge: both begin at the same place, and the eye finds the line again.
const INSET: f64 = 16.0;
/// The card is as wide as the text within these.
const NARROWEST: f64 = 320.0;
const WIDEST: f64 = 632.0;
/// How wide it is beside the text.
const WIDTH_BESIDE: f64 = 352.0;
/// Room for the button that takes the translation back, which is all of the card then.
const WIDTH_OF_THE_BUTTON: f64 = 140.0;
/// How much higher than the text it begins beside it, for the first lines to be level.
const ABOVE_THE_FIRST_LINE: f64 = 13.0;

/// What a line of the translation and the rest of the card take (`style.css` of its page).
const LINE: f64 = 22.5;
const FULL_WIDTH: f64 = 15.0;
const AROUND_THE_LINES: f64 = 55.0;
/// How much longer a translation may be than its text, which takes about as much room in
/// Japanese as in English.
const LONGER: f64 = 1.3;

/// Where the card is, and how it grows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    side: Side,
    x: f64,
    width: f64,
    /// The edge that stays where it is as the card grows.
    from: f64,
    /// How high the card can get.
    room: f64,
    /// Where the display ends, but for what stays free.
    left: f64,
    right: f64,
    bottom: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Below,
    Above,
    Beside,
}

impl Place {
    /// For a card on the text at `of`, on a display with the part `usable`.
    pub fn new(of: Frame, text: &str, usable: Frame) -> Place {
        let (left, right) = (usable.x + EDGE, usable.x + usable.width - EDGE);
        let (top, bottom) = (usable.y + EDGE, usable.y + usable.height - EDGE);
        // Of a text that is partly out of sight, what shows.
        let text_top = of.y.clamp(top, bottom);
        let text_bottom = (of.y + of.height).clamp(top, bottom);

        let width = (of.width + 2.0 * INSET)
            .clamp(NARROWEST, WIDEST)
            .min(right - left);
        let x = (of.x - INSET).clamp(left, right - width);
        let expected = height_of(text, width);
        let below = Place {
            side: Side::Below,
            x,
            width,
            from: text_bottom + GAP,
            room: bottom - text_bottom - GAP,
            left,
            right,
            bottom,
        };
        let above = Place {
            side: Side::Above,
            from: text_top - GAP,
            room: text_top - GAP - top,
            ..below
        };
        if let Some(fits) = [below, above].into_iter().find(|at| at.room >= expected) {
            return fits;
        }

        let on_the_right = of.x + of.width + GAP_BESIDE;
        let on_the_left = of.x - GAP_BESIDE - WIDTH_BESIDE;
        let beside = [on_the_right, on_the_left]
            .into_iter()
            .find(|x| *x >= left && x + WIDTH_BESIDE <= right);
        if let Some(x) = beside {
            let expected = height_of(text, WIDTH_BESIDE).min(bottom - top);
            let from = (text_top - ABOVE_THE_FIRST_LINE).clamp(top, bottom - expected);
            return Place {
                side: Side::Beside,
                x,
                width: WIDTH_BESIDE,
                from,
                room: bottom - from,
                ..below
            };
        }

        let roomier = if above.room > below.room {
            above
        } else {
            below
        };
        if roomier.room >= LEAST_ROOM {
            return roomier;
        }
        // The text fills the display, so some of it is covered.
        Place {
            side: Side::Above,
            from: bottom,
            room: expected.min(bottom - top),
            ..below
        }
    }

    /// The card at the height its page asks for.
    pub fn frame(&self, height: f64) -> Frame {
        let height = height.min(self.room);
        let y = match self.side {
            Side::Above => (self.from - height).floor(),
            Side::Below | Side::Beside => self.from.ceil(),
        };
        Frame {
            x: self.x.round(),
            y,
            width: self.width.round(),
            height,
        }
    }

    /// Where it is once its text went that far.
    pub fn moved(&self, by: Point) -> Place {
        Place {
            x: self.x + by.x,
            from: self.from + by.y,
            ..*self
        }
    }

    /// For the button that takes it back, once another text that begins at `x` and ends at
    /// `end` is in the place of the one the card was on, and its field begins `went_up`
    /// higher.
    pub fn after(&self, x: f64, end: f64, went_up: f64) -> Place {
        let x = x.min(self.right - WIDTH_OF_THE_BUTTON).max(self.left);
        let from = match self.side {
            Side::Above => self.from - went_up,
            Side::Below | Side::Beside => (end + GAP).min(self.bottom - LINE - GAP),
        };
        Place { x, from, ..*self }
    }

    /// Whether its bottom stays where it is as it grows.
    pub fn grows_up(&self) -> bool {
        self.side == Side::Above
    }

    /// Whether that much fits on the display under a card of the height.
    pub fn has_room_below(&self, height: f64, room: f64) -> bool {
        let card = self.frame(height);
        card.y + card.height + room <= self.bottom
    }
}

/// The least room a card is of use in: three lines.
const LEAST_ROOM: f64 = AROUND_THE_LINES + 3.0 * LINE;

/// How high a card of the width is going to be with the translation of the text.
fn height_of(text: &str, width: f64) -> f64 {
    let in_a_line = width - 2.0 * INSET;
    let lines: f64 = text
        .lines()
        .map(|line| {
            let halves: f64 = line
                .chars()
                .map(|c| if c.is_ascii() { 0.5 } else { 1.0 })
                .sum();
            (halves * FULL_WIDTH * LONGER / in_a_line).ceil().max(1.0)
        })
        .sum();
    lines.max(1.0) * LINE + AROUND_THE_LINES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::placement::Screen;

    const DISPLAY: Frame = Frame {
        x: 0.0,
        y: 25.0,
        width: 1440.0,
        height: 800.0,
    };
    const SHORT: &str =
        "Most people open a new tool expecting it to work the way the last one did.";

    fn at(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_text_of_no_place_is_on_the_display_with_the_pointer() {
        let screen = |x: f64| {
            let frame = Frame { x, ..DISPLAY };
            Screen {
                frame,
                usable: frame,
            }
        };
        let (first, second) = (screen(0.0), screen(1440.0));
        let at = line_at(Point {
            x: 1800.0,
            y: 300.0,
        });
        assert_eq!(Screen::of(at, &[first, second]), Some(second));
    }

    #[test]
    fn goes_below_the_text_with_the_lines_beginning_at_the_same_place() {
        let card = Place::new(at(200.0, 300.0, 600.0, 72.0), SHORT, DISPLAY);
        assert_eq!(card.frame(100.0), at(184.0, 382.0, 632.0, 100.0));
        // It grows down, and its top stays.
        assert_eq!(card.frame(180.0).y, 382.0);
    }

    #[test]
    fn goes_above_the_text_at_the_bottom_of_the_display_and_grows_up() {
        let card = Place::new(at(200.0, 760.0, 600.0, 40.0), SHORT, DISPLAY);
        for height in [90.0, 140.0] {
            let frame = card.frame(height);
            assert_eq!(frame.y + frame.height, 750.0);
        }
    }

    #[test]
    fn goes_beside_a_text_with_no_room_above_or_below() {
        let long = [SHORT; 60].join("\n");
        for (x, expected) in [(100.0, 716.0), (800.0, 432.0)] {
            let card = Place::new(at(x, 60.0, 600.0, 700.0), &long, DISPLAY);
            let frame = card.frame(5000.0);
            assert_eq!((frame.x, frame.width), (expected, 352.0));
            assert!(
                frame.y >= 33.0 && frame.y + frame.height <= 817.0,
                "{frame:?}"
            );
        }
    }

    #[test]
    fn begins_level_with_the_text_beside_it() {
        let lines = [SHORT; 6].join("\n");
        let card = Place::new(at(100.0, 130.0, 600.0, 600.0), &lines, DISPLAY);
        assert_eq!(card.frame(200.0), at(716.0, 117.0, 352.0, 200.0));
    }

    #[test]
    fn stays_on_the_display_whatever_the_text() {
        let long = [SHORT; 60].join("\n");
        for text in ["a", SHORT, &long] {
            for of in [
                at(-40.0, 300.0, 30.0, 20.0),
                at(1420.0, 300.0, 200.0, 20.0),
                at(0.0, 25.0, 1440.0, 800.0),
                at(0.0, -5000.0, 1440.0, 20_000.0),
                at(300.0, -90.0, 600.0, 400.0),
                at(300.0, 700.0, 600.0, 4000.0),
            ] {
                let frame = Place::new(of, text, DISPLAY).frame(f64::INFINITY);
                assert!(
                    frame.x >= 8.0 && frame.x + frame.width <= 1432.0,
                    "{of:?} {frame:?}"
                );
                assert!(
                    frame.y >= 33.0 && frame.y + frame.height <= 817.0 && frame.height > 70.0,
                    "{of:?} {frame:?}"
                );
            }
        }
    }

    #[test]
    fn is_wide_enough_for_its_buttons_on_one_word() {
        let card = Place::new(at(500.0, 300.0, 40.0, 20.0), "word", DISPLAY);
        assert_eq!(card.frame(80.0).width, 320.0);
    }

    #[test]
    fn goes_to_the_end_of_the_text_that_is_in_the_place_of_the_other() {
        let below = Place::new(at(300.0, 200.0, 500.0, 44.0), SHORT, DISPLAY);
        let button = below.after(300.0, 288.0, 0.0).frame(40.0);
        assert_eq!((button.x, button.y), (300.0, 298.0));
        // Its field is as high as the display, or begins past its edge.
        let button = below.after(-80.0, 2000.0, 0.0).frame(40.0);
        assert!(button.x >= 8.0 && button.y + button.height <= 825.0);
        assert!(below.after(1400.0, 288.0, 0.0).frame(40.0).x <= 1292.0);
    }

    #[test]
    fn stays_above_a_field_that_grows_up() {
        let above = Place::new(at(300.0, 780.0, 500.0, 20.0), SHORT, DISPLAY);
        assert!(above.grows_up());
        let button = above.after(300.0, 800.0, 24.0).frame(40.0);
        assert_eq!(button.y + button.height, 770.0 - 24.0);
    }
}
