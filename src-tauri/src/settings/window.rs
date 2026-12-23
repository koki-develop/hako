//! The window of the settings: an ordinary window of Hako (`windows.rs`), made
//! when the user asks for it and gone when it closes.

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use tauri::utils::config::WindowConfig;
use tauri::{AppHandle, Manager, Webview, WebviewWindowBuilder, Window, WindowEvent};

use super::opening::{Ask, Opening};
use crate::{displays, launcher, placement, windows};

/// The label `tauri.conf.json` gives the window.
const LABEL: &str = "settings";

/// How long the window waits for its page before it shows as it is. A window
/// left out of sight would count as open: opening Hako again would bring that
/// forward and not show the launcher.
const PAGE_WAIT: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct State {
    opening: Mutex<Opening>,
}

/// Opens the settings, or brings them forward when they are open. The launcher
/// is hidden for them, and gives up the front when Hako has it without a
/// window, for Hako to come forward with this one (`windows::make`). This is
/// the one way in, whatever the user pressed.
pub fn open(app: &AppHandle) {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        launcher::hide(&handle);
        // The lock is let go before a window is touched, which can come back
        // here.
        let ask = opening(&handle).ask();
        match ask {
            Ask::Make(window) => make(&handle, window),
            Ask::Wait => {}
            Ask::BringForward => show(&handle),
        }
    });
    if let Err(error) = asked {
        log::error!("failed to open the settings: {error}");
    }
}

/// The page has what to show, or knows that it cannot have it.
#[tauri::command]
pub fn settings_ready(app: AppHandle) {
    let mode = std::env::args()
        .find_map(|argument| argument.strip_prefix("--try=").map(str::to_owned))
        .unwrap_or_default();
    log::info!("TRY {mode}: ready at {} ms", elapsed());
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    if mode == "now" {
        shown(&app, &window);
        return;
    }
    if mode == "clear" {
        launcher::platform::clear(&window, true);
    }
    let waited = window.clone();
    let asked = launcher::platform::once_drawn(&window, move || {
        log::info!("TRY: drawn at {} ms", elapsed());
        shown(&app, &waited);
    });
    if let Err(error) = asked {
        log::error!("TRY: {error}");
    }
}

fn shown(app: &AppHandle, window: &tauri::WebviewWindow) {
    launcher::platform::clear(window, false);
    let first = opening(app).page_ready();
    if first {
        show(app);
        log::info!("TRY: shown at {} ms", elapsed());
        launcher::platform::layers(window);
    }
}

static MADE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn elapsed() -> u128 {
    MADE.lock()
        .ok()
        .and_then(|made| *made)
        .map_or(0, |made| made.elapsed().as_millis())
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == LABEL && matches!(event, WindowEvent::Destroyed) {
        opening(window.app_handle()).closed();
        log::info!("the settings closed");
    }
}

/// Makes the window out of sight, and shows it as it is when its page is not
/// ready in time.
fn make(app: &AppHandle, window: u64) {
    if let Ok(mut made) = MADE.lock() {
        *made = Some(std::time::Instant::now());
    }
    if let Err(error) = windows::make(app, || try_make(app)) {
        log::error!("failed to make the window of the settings: {error}");
        opening(app).closed();
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(PAGE_WAIT);
        let waited = handle.clone();
        let asked = handle.run_on_main_thread(move || {
            let late = opening(&waited).ran_out(window);
            if late {
                log::error!(
                    "the page of the settings was not ready within {} ms, so the window shows as it is",
                    PAGE_WAIT.as_millis()
                );
                show(&waited);
            }
        });
        if let Err(error) = asked {
            log::error!("failed to stop waiting for the page of the settings: {error}");
        }
    });
}

/// The window is made without focus (`focus` in `tauri.conf.json`), as Tauri
/// would bring Hako to the front then, long before there is a window to see. So
/// the page is given the keyboard of the window here, and it is before the
/// window shows: macOS would otherwise pick what has the keyboard, the first
/// button of the page.
fn try_make(app: &AppHandle) -> tauri::Result<()> {
    let config = config(app);
    let mut builder = WebviewWindowBuilder::from_config(app, config)?;
    let place = displays::place(app, |cursor, primary, displays| {
        placement::centre(cursor, primary, displays, config.width, config.height)
    })?;
    if let Some(place) = place {
        builder = builder.position(place.x, place.y);
    }
    let window = builder.build()?;
    AsRef::<Webview>::as_ref(&window).set_focus()
}

/// Shows the window in front with the keyboard, also when Hako was hidden:
/// macOS shows no window of a hidden app, and Tauri gives none the keyboard.
fn show(app: &AppHandle) {
    if let Err(error) = try_show(app) {
        log::error!("failed to show the settings: {error}");
    }
}

fn try_show(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    #[cfg(target_os = "macos")]
    app.show()?;
    window.show()?;
    window.set_focus()?;
    log::info!("showed the settings");
    Ok(())
}

fn config(app: &AppHandle) -> &WindowConfig {
    app.config()
        .app
        .windows
        .iter()
        .find(|window| window.label == LABEL)
        .expect("tauri.conf.json declares the window of the settings")
}

fn opening(app: &AppHandle) -> MutexGuard<'_, Opening> {
    app.state::<State>()
        .inner()
        .opening
        .lock()
        .expect("where the window of the settings is never gets poisoned")
}
