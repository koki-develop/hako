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

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: tauri::image::Image = tauri::include_image!("./icons/tray.png");

    fn frames(calm: bool) -> Vec<(Duration, Vec<u8>)> {
        lap(ICON.rgba(), ICON.width() as usize, calm)
    }

    /// The opaque pixels of the icon or a frame, as (x, y, alpha).
    fn drawn(rgba: &[u8]) -> Vec<(usize, usize, u8)> {
        rgba.chunks(4)
            .enumerate()
            .filter(|(_, pixel)| pixel[3] > 0)
            .map(|(i, pixel)| {
                let width = ICON.width() as usize;
                (i % width, i / width, pixel[3])
            })
            .collect()
    }

    /// The rows the box is in, with the H taken away.
    fn box_rows(frame: &[u8]) -> Option<Range<usize>> {
        let h = draw(
            ICON.rgba(),
            ICON.width() as usize,
            Place {
                above: 0,
                opacity: 0,
            },
        );
        let h = drawn(&h);
        let rows: Vec<usize> = drawn(frame)
            .into_iter()
            .filter(|pixel| !h.contains(pixel))
            .map(|(_, y, _)| y)
            .collect();
        Some(*rows.iter().min()?..*rows.iter().max()? + 1)
    }

    #[test]
    fn a_lap_starts_and_ends_as_the_icon() {
        for calm in [false, true] {
            let frames = frames(calm);

            assert_eq!(frames[0], (Duration::ZERO, ICON.rgba().to_vec()));
            assert!(frames.last().unwrap().1 == ICON.rgba());
            assert!(frames.last().unwrap().0 < LAP);
        }
    }

    #[test]
    fn the_box_fades_away_and_comes_back() {
        for calm in [false, true] {
            let opacity: Vec<i32> = frames(calm)
                .iter()
                .map(|(_, frame)| i32::from(frame[(15 * ICON.width() as usize + 22) * 4 + 3]))
                .collect();
            let gone = opacity.iter().position(|opacity| *opacity == 0).unwrap();

            assert!(
                opacity[..=gone]
                    .windows(2)
                    .all(|of| (0..50).contains(&(of[0] - of[1])))
            );
        }
    }

    #[test]
    fn the_h_stays_as_it_is() {
        let outside = |rgba: &[u8]| -> Vec<_> {
            drawn(rgba)
                .into_iter()
                .filter(|(x, y, _)| !(16..28).contains(x) || *y > 20)
                .collect()
        };
        for calm in [false, true] {
            for (_, frame) in frames(calm) {
                assert_eq!(outside(&frame), outside(ICON.rgba()));
            }
        }
    }

    #[test]
    fn the_new_box_falls_whole_from_above() {
        let place = box_rows(ICON.rgba()).unwrap();
        let rows: Vec<_> = frames(false)
            .iter()
            .filter_map(|(_, frame)| box_rows(frame))
            .collect();

        assert!(rows.iter().all(|rows| rows.len() == place.len()));
        assert_eq!(
            rows.iter().map(|rows| rows.start).min(),
            Some(place.start - FALL as usize)
        );
    }

    #[test]
    fn nothing_moves_on_a_mac_set_to_reduce_motion() {
        let place = box_rows(ICON.rgba());

        for (_, frame) in frames(true) {
            assert!(box_rows(&frame).is_none_or(|rows| Some(rows) == place));
        }
    }
}
