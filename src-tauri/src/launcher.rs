//! The launcher window: showing it, hiding it, and where it appears.

mod platform;
mod readiness;

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, Theme, WebviewWindow,
    Window, WindowEvent,
};

use crate::items;
use crate::placement::{self, Display, Point};
use platform::Material;
use readiness::{Readiness, Show};

/// The label `tauri.conf.json` gives the one window by default.
const WINDOW_LABEL: &str = "main";

/// Tells the webview the launcher has just been shown, so it focuses the input
/// and empties it of anything that reached it after the launcher was hidden.
const SHOWN_EVENT: &str = "launcher-shown";

/// Tells the webview the launcher has just been hidden, so it empties itself
/// while nobody sees it: macOS shows the window again with what it drew last,
/// before the webview can draw anything new.
const HIDDEN_EVENT: &str = "launcher-hidden";

/// Tells the webview to draw once while the launcher is out of sight, and to
/// say when it has, with `launcher_drawn`.
const DRAW_EVENT: &str = "launcher-draw";

/// How long the launcher waits for the page to draw out of sight before it
/// goes on without: it is then shown as it comes, which a Mac where the page
/// cannot draw out of sight still does.
const DRAW_WAIT: Duration = Duration::from_secs(2);

/// Whether the launcher can be shown yet, and when Hako started, which the
/// record measures from.
pub struct State {
    readiness: Mutex<Readiness>,
    started: Instant,
}

impl State {
    pub fn new() -> State {
        State {
            readiness: Mutex::default(),
            started: Instant::now(),
        }
    }
}

/// How far the glass is tinted toward black in dark mode and toward white in
/// light mode on the major version of macOS, so that the names on it read over
/// a page of the other brightness too. On macOS 26 it is as dark as Spotlight;
/// macOS 27 draws the glass much darker on its own, and the same tint there
/// leaves it black.
fn glass_tint(macos: u64) -> f64 {
    if macos >= 27 { 0.3 } else { 0.85 }
}

/// Finishes the window to the material `tauri.conf.json` put behind the page,
/// and records which material that is. Once, before the launcher is first shown.
pub fn finish(app: &AppHandle) {
    let tint = glass_tint(platform::macos_version());
    match platform::finish(&window(app), corner_radius(app), tint) {
        Ok(Material::LiquidGlass) => {
            log::info!(
                "the launcher shows Liquid Glass, tinted {:.0}%",
                tint * 100.0
            );
        }
        Ok(Material::Hud) => log::info!("the launcher shows the HUD"),
        Ok(Material::None) => log::error!("the launcher has no material"),
        Err(error) => log::error!("failed to finish the launcher's material: {error}"),
    }
}

/// PROBE (not for merge): puts the window on the screen at the start.
pub fn probe_early(app: &AppHandle) {
    let probe = std::env::var("HAKO_PROBE").unwrap_or_default();
    if probe != "earlyclear" && probe != "earlyvisible" {
        return;
    }
    let window = window(app);
    if let Err(error) = place(app, &window) {
        log::error!("PROBE failed to place: {error}");
    }
    if let Err(error) = platform::show_unseen(&window, probe == "earlyclear") {
        log::error!("PROBE failed to show early: {error}");
    }
    log::info!("PROBE early {probe}");
}

/// Shows the launcher on the display under the cursor and gives it the keyboard.
/// The items are brought up to date meanwhile, so an app installed since the
/// last time is found. Until the page has drawn once, the launcher would show
/// an empty window, so it is shown once the page has.
pub fn show(app: &AppHandle) {
    // The lock is let go before the window is touched: macOS can tell of the
    // window's focus while it is shown, and the launcher reads the state then.
    let mainlike = std::env::var("HAKO_PROBE").is_ok_and(|p| p == "mainlike");
    let asked = if mainlike {
        Show::Now
    } else {
        readiness(app).show()
    };
    match asked {
        Show::Now => {
            if let Err(error) = try_show(app) {
                log::error!("failed to show the launcher: {error}");
            }
        }
        Show::Later => log::info!("the launcher shows once its page has drawn"),
    }
    items::refresh(app);
}

/// Hides the launcher and hands the keyboard back to the app that had it.
pub fn hide(app: &AppHandle) {
    readiness(app).hide();
    if let Err(error) = try_hide(app) {
        log::error!("failed to hide the launcher: {error}");
    }
}

/// Shows the launcher, or hides it when it is showing. Until it is ready,
/// nothing is on the screen to hide, so it is shown.
pub fn toggle(app: &AppHandle) {
    let mainlike = std::env::var("HAKO_PROBE").is_ok_and(|p| p == "mainlike");
    let ready = readiness(app).is_ready();
    if !ready && !mainlike {
        show(app);
        return;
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

/// The page has its first full list, sized the window to it and has the
/// icons of its rows: the launcher puts the window, unseen, where it shows,
/// so that the page draws once. A page that says so again changes nothing.
#[tauri::command]
pub fn launcher_ready(app: AppHandle) {
    let started = readiness(&app).page_ready();
    if !started {
        return;
    }
    let state = app.state::<State>();
    log::info!(
        "the launcher's page is ready, {} ms after the start",
        state.started.elapsed().as_millis()
    );
    let window = window(&app);
    if let Err(error) = place(&app, &window) {
        log::error!("failed to place the launcher: {error}");
    }
    let probe = std::env::var("HAKO_PROBE").unwrap_or_default();
    log::info!("PROBE variant {probe:?}");
    if probe == "mainlike" {
        return;
    }
    if probe == "noprewarm" {
        drawn(&app, true);
        return;
    }
    if !probe.starts_with("early")
        && let Err(error) = platform::show_unseen(&window, probe != "noalpha")
    {
        log::error!("failed to show the launcher out of sight: {error}");
    }
    if let Err(error) = app.emit(DRAW_EVENT, ()) {
        log::error!("failed to ask the webview to draw: {error}");
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(DRAW_WAIT);
        let waited = handle.clone();
        let asked = handle.run_on_main_thread(move || drawn(&waited, false));
        if let Err(error) = asked {
            log::error!("failed to stop waiting for the page to draw: {error}");
        }
    });
}

/// The page has drawn out of sight, which it says after two frames.
#[tauri::command]
pub fn launcher_drawn(app: AppHandle) {
    drawn(&app, true);
}

/// Hides the window the page drew in out of sight, and shows the launcher
/// when it was asked to show meanwhile. Once: after the page drew, or after
/// the wait for it ran out, whichever comes first.
fn drawn(app: &AppHandle, by_the_page: bool) {
    let Some(wanted) = readiness(app).drawn() else {
        return;
    };
    let state = app.state::<State>();
    let elapsed = state.started.elapsed().as_millis();
    if by_the_page {
        log::info!("the launcher's page has drawn, {elapsed} ms after the start");
    } else {
        log::error!(
            "the launcher's page did not draw within {} ms, so it is shown as it comes",
            DRAW_WAIT.as_millis()
        );
    }
    let probe = std::env::var("HAKO_PROBE").unwrap_or_default();
    if probe != "noprewarm"
        && let Err(error) = platform::hide_unseen(&window(app), probe != "noalpha")
    {
        log::error!("failed to put the launcher out of sight: {error}");
    }
    if probe == "refinish" {
        finish(app);
    }
    let mut full = None;
    if wanted && probe == "smallshow" {
        let w = window(app);
        if let (Ok(size), Ok(scale)) = (w.outer_size(), w.scale_factor()) {
            let logical = size.to_logical::<f64>(scale);
            full = Some(logical);
            let _ = w.set_size(tauri::LogicalSize::new(logical.width, 60.0));
        }
    }
    if wanted && let Err(error) = try_show(app) {
        log::error!("failed to show the launcher: {error}");
    }
    if let Some(logical) = full {
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1000));
            let inner = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                let _ =
                    window(&inner).set_size(tauri::LogicalSize::new(logical.width, logical.height));
                log::info!("PROBE grown");
            });
        });
    }
    if wanted && probe == "bump" {
        let w = window(app);
        if let (Ok(size), Ok(scale)) = (w.outer_size(), w.scale_factor()) {
            let logical = size.to_logical::<f64>(scale);
            let _ = w.set_size(tauri::LogicalSize::new(logical.width, 60.0));
            let handle = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let inner = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    let _ = window(&inner)
                        .set_size(tauri::LogicalSize::new(logical.width, logical.height));
                    log::info!("PROBE bumped");
                });
            });
        }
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
    place(app, &window)?;
    #[cfg(target_os = "macos")]
    app.show()?;
    window.show()?;
    redraw_shadow(&window);
    window.set_focus()?;
    app.emit(SHOWN_EVENT, ())
}

/// Puts the launcher where it shows: on the display under the cursor.
fn place(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    if let Some(position) = position(app, window)? {
        window.set_position(position)?;
    }
    Ok(())
}

fn readiness(app: &AppHandle) -> MutexGuard<'_, Readiness> {
    app.state::<State>()
        .inner()
        .readiness
        .lock()
        .expect("whether the launcher is ready is never poisoned")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glass_is_tinted_as_dark_as_spotlight_on_macos_26() {
        assert_eq!(glass_tint(26), 0.85);
    }

    #[test]
    fn the_glass_is_tinted_less_from_macos_27_which_draws_it_darker() {
        assert_eq!(glass_tint(27), 0.3);
        assert_eq!(glass_tint(28), 0.3);
    }
}
