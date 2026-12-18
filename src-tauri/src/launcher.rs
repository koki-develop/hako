//! The launcher window: showing it, hiding it, and where it appears.

use tauri::{
    AppHandle, Emitter, LogicalPosition, Manager, Monitor, WebviewWindow, Window, WindowEvent,
};

use crate::placement::{self, Display, Point};

/// The label `tauri.conf.json` gives the one window by default.
const WINDOW_LABEL: &str = "main";

/// Tells the webview the launcher has just been shown, so it starts from an
/// empty, focused input.
const SHOWN_EVENT: &str = "launcher-shown";

/// Shows the launcher on the display under the cursor and gives it the keyboard.
pub fn show(app: &AppHandle) {
    if let Err(error) = try_show(app) {
        eprintln!("failed to show the launcher: {error}");
    }
}

/// Hides the launcher and hands the keyboard back to the app that had it.
pub fn hide(app: &AppHandle) {
    if let Err(error) = try_hide(app) {
        eprintln!("failed to hide the launcher: {error}");
    }
}

/// Shows the launcher, or hides it when it is showing.
pub fn toggle(app: &AppHandle) {
    match window(app).is_visible() {
        Ok(true) => hide(app),
        Ok(false) => show(app),
        Err(error) => eprintln!("failed to read whether the launcher is showing: {error}"),
    }
}

/// Hides the launcher when the webview asks, which it does on Escape.
#[tauri::command]
pub fn hide_launcher(app: AppHandle) {
    hide(&app);
}

/// Hides the launcher when it loses the keyboard: a click outside it, or a
/// switch to another app. The app that took the keyboard keeps it, so this
/// hides the window alone.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::Focused(false) = event
        && let Err(error) = window.hide()
    {
        eprintln!("failed to hide the launcher: {error}");
    }
}

fn try_show(app: &AppHandle) -> tauri::Result<()> {
    let window = window(app);
    if let Some(position) = position(app, &window)? {
        window.set_position(position)?;
    }
    #[cfg(target_os = "macos")]
    app.show()?;
    window.show()?;
    window.set_focus()?;
    app.emit(SHOWN_EVENT, ())
}

fn try_hide(app: &AppHandle) -> tauri::Result<()> {
    window(app).hide()?;
    // Hiding the app as well makes macOS give the keyboard back to the app
    // that had it before the launcher was shown.
    #[cfg(target_os = "macos")]
    app.hide()?;
    Ok(())
}

fn window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window(WINDOW_LABEL)
        .expect("tauri.conf.json declares the launcher window")
}

/// Where to put the launcher, or `None` when no display is connected.
fn position(
    app: &AppHandle,
    window: &WebviewWindow,
) -> tauri::Result<Option<LogicalPosition<f64>>> {
    let Some(primary) = app.primary_monitor()? else {
        return Ok(None);
    };
    let displays: Vec<Display> = app.available_monitors()?.iter().map(display).collect();
    let cursor = app.cursor_position()?;
    let width = f64::from(window.outer_size()?.width) / window.scale_factor()?;

    let point = placement::launcher_position(
        Point {
            x: cursor.x,
            y: cursor.y,
        },
        display(&primary),
        &displays,
        width,
    );
    Ok(Some(LogicalPosition::new(point.x, point.y)))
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
