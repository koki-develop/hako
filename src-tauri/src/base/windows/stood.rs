//! Where a window stood on the screen as Hako ended, for the next Hako to open it there
//! again (`handover.rs`). macOS restores windows itself, but after every end of an app, and
//! not where they were among those of the other apps.
//!
//! Every later Hako has to read it, so it is only added to.

mod platform;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, WebviewWindow};

use crate::base::launcher;
pub use platform::{put_last, put_on_top, put_under};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Stood {
    /// None for one in full screen, which opens as it would the first time.
    pub frame: Option<Frame>,
    pub among: Among,
}

/// In points from the top left corner of the primary display.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    /// Without the frame that macOS draws, as Tauri makes a window.
    pub width: f64,
    pub height: f64,
}

/// Where it was among the windows of the other apps.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Among {
    /// Before all of them, with the keyboard.
    #[default]
    InFront,
    /// Before all of them, while another app had the keyboard: the Finder, or one whose only
    /// window floats over the others.
    OnTop,
    /// Right under the window with that number.
    Under(u32),
    /// Behind all of them.
    Last,
    /// Out of sight: put away in the Dock, or hidden with Hako.
    InTheDock,
}

/// For a window that is not on the screen yet, `about_to` is where it was about to show. On
/// the main thread.
pub fn of(
    app: &AppHandle,
    window: &WebviewWindow,
    about_to: Option<Among>,
) -> tauri::Result<Stood> {
    let among = if let Some(among) = about_to {
        among
    } else if !window.is_visible()? {
        Among::InTheDock
    } else if launcher::is_over_a_window(app) {
        Among::InFront
    } else {
        platform::among(window)?
    };
    let frame = if window.is_fullscreen()? {
        None
    } else {
        let scale = window.scale_factor()?;
        let place = window.outer_position()?.to_logical::<f64>(scale);
        let size = window.inner_size()?.to_logical::<f64>(scale);
        Some(Frame {
            x: place.x,
            y: place.y,
            width: size.width,
            height: size.height,
        })
    };
    Ok(Stood { frame, among })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// What a Hako that was released gives stays readable, so a change here is only to add.
    #[test]
    fn reads_what_every_hako_before_gives() {
        let frame = json!({ "x": 1.0, "y": 2.0, "width": 760.0, "height": 480.0 });
        let samples = [
            (json!("inFront"), Among::InFront),
            (json!("onTop"), Among::OnTop),
            (json!({ "under": 3 }), Among::Under(3)),
            (json!("last"), Among::Last),
            (json!("inTheDock"), Among::InTheDock),
        ];
        for (given, among) in samples {
            let given = json!({ "frame": frame, "among": given });
            let stood = Stood {
                frame: Some(Frame {
                    x: 1.0,
                    y: 2.0,
                    width: 760.0,
                    height: 480.0,
                }),
                among,
            };
            assert_eq!(serde_json::to_value(&stood).unwrap(), given);
            assert_eq!(serde_json::from_value::<Stood>(given).unwrap(), stood);
        }
    }
}
