//! What macOS says of the displays and the cursor, for `placement.rs` to put a
//! window where the user is.

mod platform;

use tauri::{AppHandle, Monitor};

use crate::support::placement::{Display, Point};
pub use platform::screens;

/// Works out something, such as a place, from the cursor, the primary display and every display,
/// in the units Tauri gives them, or `None` when no display is connected.
pub fn place<T>(
    app: &AppHandle,
    at: impl FnOnce(Point, Display, &[Display]) -> T,
) -> tauri::Result<Option<T>> {
    let Some(primary) = app.primary_monitor()? else {
        return Ok(None);
    };
    let displays: Vec<Display> = app.available_monitors()?.iter().map(display).collect();
    let cursor = app.cursor_position()?;
    let cursor = Point {
        x: cursor.x,
        y: cursor.y,
    };
    Ok(Some(at(cursor, display(&primary), &displays)))
}

fn display(monitor: &Monitor) -> Display {
    Display {
        x: monitor.position().x,
        y: monitor.position().y,
        width: monitor.size().width,
        height: monitor.size().height,
        scale_factor: monitor.scale_factor(),
    }
}
