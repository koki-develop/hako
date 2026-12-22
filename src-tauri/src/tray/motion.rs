//! How the menu bar icon moves while Hako updates itself: the box in the H
//! fades away, and a new one falls in from above. Where that ends is the icon
//! as it always is. Pure, no Tauri types.

use std::ops::Range;
use std::time::Duration;

/// From one box going to the next one being in place.
pub const LAP: Duration = Duration::from_millis(1200);
/// A frame of a display, about.
const STEP: Duration = Duration::from_millis(16);

/// Where the box is in the icon, in its pixels.
const BOX_X: Range<usize> = 16..28;
const BOX_Y: Range<usize> = 9..21;
/// How far above its place the new box comes in.
const FALL: f64 = 10.0;

/// The box, as it is at a moment: pixels above its place, and how opaque.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    above: usize,
    opacity: u8,
}

/// The pictures of one lap, each with when it shows. `rgba` is the icon and
/// `width` how many pixels wide it is. With `calm`, for a Mac set to reduce
/// motion, the box fades where it is and nothing moves.
pub fn lap(rgba: &[u8], width: usize, calm: bool) -> Vec<(Duration, Vec<u8>)> {
    let mut frames: Vec<(Duration, Vec<u8>)> = Vec::new();
    let mut last = None;
    let mut at = Duration::ZERO;
    while at < LAP {
        let place = place(at.as_secs_f64() / LAP.as_secs_f64(), calm);
        if last != Some(place) {
            frames.push((at, draw(rgba, width, place)));
            last = Some(place);
        }
        at += STEP;
    }
    frames
}

fn place(lap: f64, calm: bool) -> Place {
    let part = |from: f64, to: f64| ((lap - from) / (to - from)).clamp(0.0, 1.0);
    let (above, opacity) = if calm {
        let gone = part(0.0, 0.35);
        (
            0.0,
            if gone < 1.0 {
                1.0 - gone
            } else {
                part(0.45, 0.8)
            },
        )
    } else if lap < 0.28 {
        (0.0, 1.0 - part(0.0, 0.2))
    } else {
        // It speeds up as it falls.
        let fallen = part(0.28, 0.58);
        (FALL * (1.0 - fallen * fallen), (fallen * 3.0).min(1.0))
    };
    Place {
        above: above.round() as usize,
        opacity: (opacity * 255.0).round() as u8,
    }
}

fn draw(rgba: &[u8], width: usize, place: Place) -> Vec<u8> {
    let mut frame = rgba.to_vec();
    let alpha = |x: usize, y: usize| (y * width + x) * 4 + 3;
    for y in BOX_Y {
        for x in BOX_X {
            frame[alpha(x, y)] = 0;
        }
    }
    for y in BOX_Y {
        for x in BOX_X {
            let Some(to) = y.checked_sub(place.above) else {
                continue;
            };
            let opaque = u16::from(rgba[alpha(x, y)]) * u16::from(place.opacity) / 255;
            frame[alpha(x, to)] = frame[alpha(x, to)].max(opaque as u8);
        }
    }
    frame
}
