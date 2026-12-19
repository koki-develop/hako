//! The launcher window: showing it, hiding it, and where it appears.

mod platform;

use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, Theme, WebviewWindow,
    Window, WindowEvent,
};

use crate::items;
use crate::placement::{self, Display, Point};
use platform::Material;

/// The label `tauri.conf.json` gives the one window by default.
const WINDOW_LABEL: &str = "main";

/// Tells the webview the launcher has just been shown, so it focuses the input
/// and empties it of anything that reached it after the launcher was hidden.
const SHOWN_EVENT: &str = "launcher-shown";

/// Tells the webview the launcher has just been hidden, so it empties itself
/// while nobody sees it: macOS shows the window again with what it drew last,
/// before the webview can draw anything new.
const HIDDEN_EVENT: &str = "launcher-hidden";

/// How far the glass is tinted toward black in dark mode, as dark as
/// Spotlight, and toward white in light mode, so that the names on it read
/// over a page of the other brightness too.
const GLASS_TINT: f64 = 0.85;

/// Finishes the window to the material `tauri.conf.json` put behind the page,
/// and records which material that is. Once, before the launcher is first shown.
pub fn finish(app: &AppHandle) {
    match platform::finish(&window(app), corner_radius(app), GLASS_TINT) {
        Ok(Material::LiquidGlass) => log::info!("the launcher shows Liquid Glass"),
        Ok(Material::Hud) => log::info!("the launcher shows the HUD"),
        Ok(Material::None) => log::error!("the launcher has no material"),
        Err(error) => log::error!("failed to finish the launcher's material: {error}"),
    }
}

/// Shows the launcher on the display under the cursor and gives it the keyboard.
/// The items are brought up to date meanwhile, so an app installed since the
/// last time is found.
static STATE: std::sync::Mutex<(bool, bool)> = std::sync::Mutex::new((false, false));

#[tauri::command]
pub fn launcher_ready(app: AppHandle) {
    {
        let s = STATE.lock().unwrap();
        if s.0 { return; }
    }
    log::info!("PROBE page ready, prewarming");
    let _ = platform::prewarm(&window(&app), true);
    log::info!("PROBE after prewarm on: {}", platform::debug(&window(&app)));
    let _ = app.emit("probe-reveal", ());
}

#[tauri::command]
pub fn launcher_painted(app: AppHandle) {
    let wanted = {
        let mut s = STATE.lock().unwrap();
        if s.0 { return; }
        s.0 = true;
        s.1
    };
    let _ = platform::prewarm(&window(&app), false);
    log::info!("PROBE prewarmed, wanted {wanted}: {}", platform::debug(&window(&app)));
    if wanted {
        if let Err(error) = try_show(&app) {
            log::error!("failed to show the launcher: {error}");
        }
        log::info!("PROBE after show: {}", platform::debug(&window(&app)));
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let h2 = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                log::info!("PROBE 0.5s after show: {}", platform::debug(&window(&h2)));
            });
        });
    }
}

pub fn show(app: &AppHandle) {
    {
        let mut s = STATE.lock().unwrap();
        if !s.0 {
            s.1 = true;
            log::info!("PROBE show waits for the page");
            items::refresh(app);
            return;
        }
    }
    if let Err(error) = try_show(app) {
        log::error!("failed to show the launcher: {error}");
    }
    items::refresh(app);
}

/// Hides the launcher and hands the keyboard back to the app that had it.
pub fn hide(app: &AppHandle) {
    if let Err(error) = try_hide(app) {
        log::error!("failed to hide the launcher: {error}");
    }
}

/// Shows the launcher, or hides it when it is showing.
pub fn toggle(app: &AppHandle) {
    {
        let mut s = STATE.lock().unwrap();
        if !s.0 {
            s.1 = !s.1;
            return;
        }
    }
    match window(app).is_visible() {
        Ok(true) => hide(app),
        Ok(false) => show(app),
        Err(error) => log::error!("failed to read whether the launcher is showing: {error}"),
    }
}

/// Hides the launcher window alone, for when another app is about to take the
/// keyboard.
pub fn hide_window(app: &AppHandle) {
    if let Err(error) = try_hide_window(app) {
        log::error!("failed to hide the launcher: {error}");
    }
}

/// Hands the keyboard back to the app that had it before the launcher was
/// shown, unless the launcher is showing again: for when the launcher hid its
/// window for an app that then did not take the keyboard.
pub fn return_keyboard(app: &AppHandle) {
    let handle = app.clone();
    // On the main thread, which also shows the launcher, so that it cannot be
    // shown again between the look and the hiding.
    let asked = app.run_on_main_thread(move || match window(&handle).is_visible() {
        Ok(true) => {}
        Ok(false) =>
        {
            #[cfg(target_os = "macos")]
            if let Err(error) = handle.hide() {
                log::error!("failed to give the keyboard back: {error}");
            }
        }
        Err(error) => log::error!("failed to read whether the launcher is showing: {error}"),
    });
    if let Err(error) = asked {
        log::error!("failed to give the keyboard back: {error}");
    }
}

/// Hides the launcher when the webview asks, which it does on Escape.
#[tauri::command]
pub fn hide_launcher(app: AppHandle) {
    hide(&app);
}

/// Makes the launcher `height` points tall, which the webview asks for when
/// the candidates under the input change, also while it is hidden. The top
/// edge stays where it is.
#[tauri::command]
pub fn resize_launcher(app: AppHandle, height: f64) {
    if let Err(error) = try_resize(&app, height) {
        log::error!("failed to resize the launcher: {error}");
    }
}

/// Whether the launcher is drawn in light or in dark: the appearance of the
/// Mac, which the launcher follows.
pub fn theme(app: &AppHandle) -> tauri::Result<Theme> {
    window(app).theme()
}

/// Hides the launcher when it loses the keyboard: a click outside it, or a
/// switch to another app. The app that took the keyboard keeps it, so this
/// hides the window alone. It can also come after one of the other ways has
/// hidden the launcher: the webview then empties itself twice, which changes
/// nothing.
///
/// When the Mac changes between light and dark, the items are brought up to
/// date, as some icons are drawn otherwise in each.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::Focused(false) => hide_window(window.app_handle()),
        WindowEvent::ThemeChanged(theme) if window.label() == WINDOW_LABEL => {
            let appearance = match theme {
                Theme::Dark => "dark",
                _ => "light",
            };
            log::info!("the appearance changed to {appearance}");
            items::refresh(window.app_handle());
        }
        _ => {}
    }
}

fn try_show(app: &AppHandle) -> tauri::Result<()> {
    let window = window(app);
    // It comes back as tall as the page last made it: the page gets the list
    // for an empty input ready, and sizes the window to it, while the launcher
    // is hidden.
    if let Some(position) = position(app, &window)? {
        window.set_position(position)?;
    }
    #[cfg(target_os = "macos")]
    app.show()?;
    window.show()?;
    redraw_shadow(&window);
    window.set_focus()?;
    app.emit(SHOWN_EVENT, ())
}

fn try_hide(app: &AppHandle) -> tauri::Result<()> {
    try_hide_window(app)?;
    // Hiding the app as well makes macOS give the keyboard back to the app
    // that had it before the launcher was shown.
    #[cfg(target_os = "macos")]
    app.hide()?;
    Ok(())
}

/// Every way the launcher is hidden comes here, so the webview hears of each.
/// A webview that did not hear of it is no reason to stop hiding the app.
fn try_hide_window(app: &AppHandle) -> tauri::Result<()> {
    window(app).hide()?;
    if let Err(error) = app.emit(HIDDEN_EVENT, ()) {
        log::error!("failed to tell the webview the launcher was hidden: {error}");
    }
    Ok(())
}

fn try_resize(app: &AppHandle, height: f64) -> tauri::Result<()> {
    let window = window(app);
    // macOS keeps the bottom edge in place when a window changes size, so the
    // top edge is put back.
    let position = window.outer_position()?;
    set_height(&window, height)?;
    window.set_position(position)?;
    redraw_shadow(&window);
    Ok(())
}

/// macOS keeps the shadow of the window's shape when it was last drawn, which
/// the glass leaves square at the corners, so it is drawn again whenever the
/// window shows or changes size.
fn redraw_shadow(window: &WebviewWindow) {
    if let Err(error) = platform::redraw_shadow(window) {
        log::error!("failed to redraw the launcher's shadow: {error}");
    }
}

/// The radius of the corners `tauri.conf.json` gives the window effect.
fn corner_radius(app: &AppHandle) -> f64 {
    app.config()
        .app
        .windows
        .iter()
        .find(|window| window.label == WINDOW_LABEL)
        .and_then(|window| window.window_effects.as_ref())
        .and_then(|effects| effects.radius)
        .unwrap_or(0.0)
}

fn set_height(window: &WebviewWindow, height: f64) -> tauri::Result<()> {
    let width = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?)
        .width;
    window.set_size(LogicalSize::new(width, height))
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
