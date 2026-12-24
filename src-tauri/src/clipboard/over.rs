//! The clipboard history over the launcher, in a panel of its own: for the user who asks
//! for it with its hotkey while they see the launcher's items, or an extension. The launcher stays under it
//! with what is typed there, and what they take is pasted into its input. It closes alone,
//! or with the launcher when the user leaves both.

mod showing;

use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::{AppHandle, Emitter, Manager, Webview, WebviewWindow, WebviewWindowBuilder};

use super::{screen, take};
use crate::panel::{Left, Panel};
use crate::{launcher, placement, windows};
use showing::Showing;
pub use showing::{Pressed, Was, Way, way};

/// The label `tauri.conf.json` gives the window.
pub const WINDOW_LABEL: &str = "over";

/// Over the launcher. No other window of Hako is on its level.
const PANEL: Panel = Panel {
    label: WINDOW_LABEL,
    above_floating: 4,
    takes_keyboard: true,
};

/// Asks the page to read what the history shows first, with the number it says back
/// with `over_opened` once it has that, though not drawn yet.
const OPEN_EVENT: &str = "over-open";

/// Tells the page that the history shows, so it lets assistive technology read it.
const SHOWN_EVENT: &str = "over-shown";

/// Tells the page that the history closed, so that none of it is left in the page.
const CLOSED_EVENT: &str = "over-closed";

/// Tells the page that the history has changed, as `clips-changed` tells the
/// launcher's.
pub const CHANGED_EVENT: &str = "over-clips-changed";

#[derive(Default)]
pub struct State {
    showing: Mutex<Showing>,
}

/// Makes the window of the history, out of sight, and its panel. Once, after the
/// launcher's page has drawn, so that this page does not load beside it. The window is
/// made without focus, as Tauri would bring Hako to the front otherwise, so the page is
/// given its keyboard here: the panel takes it over with the page.
fn make(app: &AppHandle) {
    let made = WebviewWindowBuilder::from_config(app, windows::config(app, WINDOW_LABEL))
        .and_then(WebviewWindowBuilder::build)
        .and_then(|window| AsRef::<Webview>::as_ref(&window).set_focus());
    if let Err(error) = made {
        log::error!("failed to make the window of the history over the launcher: {error}");
        return;
    }
    let handle = app.clone();
    PANEL.make(app, move |how| left(&handle, how));
}

/// Makes it once the launcher, which may show in this turn, is on the screen.
pub fn make_later(app: &AppHandle) {
    a_turn_later(app, make);
}

/// Off the main thread and back, which is after what the main thread does now.
fn a_turn_later(app: &AppHandle, what: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let app = handle.clone();
        if let Err(error) = handle.run_on_main_thread(move || what(&app)) {
            log::error!("failed to go on with the history over the launcher: {error}");
        }
    });
}

/// The page listens.
#[tauri::command]
pub fn over_ready(app: AppHandle) {
    let asked = showing(&app).page_ready();
    #[cfg(target_os = "macos")]
    let _ = window(&app).with_webview(|webview| {
        // SAFETY: PROBE. Tauri hands out its WKWebView, on the main thread, and the method
        // returns a pid.
        let pid: i32 = unsafe {
            let webview: &objc2::runtime::NSObject = &*webview.inner().cast();
            objc2::msg_send![webview, _webProcessIdentifier]
        };
        log::info!("PROBE the history's page is in process {pid}");
    });
    log::info!("the page of the history over the launcher is ready");
    if let Some(round) = asked {
        ask_the_page(&app, round);
    }
}

/// Whether the history is over the launcher, or about to be.
pub fn is_up(app: &AppHandle) -> bool {
    showing(app).is_up()
}

/// The time the history is over the launcher for, if it is.
pub fn covers(app: &AppHandle) -> Option<u64> {
    showing(app).covers()
}

/// Opens the history over the launcher, which shows an input. It shows once its page
/// has drawn it, and until then the launcher is as it always is. A page that never
/// answers shows nothing. On the main thread.
pub fn open(app: &AppHandle) {
    take::stop(app);
    let round = launcher::round_beside(app);
    let listens = showing(app).open(round);
    launcher::end_composition();
    screen::turn_to(app, round);
    if listens {
        ask_the_page(app, round);
    }
}

fn ask_the_page(app: &AppHandle, round: u64) {
    if let Err(error) = app.emit_to(WINDOW_LABEL, OPEN_EVENT, round) {
        log::error!("failed to ask the page for the history over the launcher: {error}");
    }
}

/// The page has what the history shows first. Its panel goes where it shows, unseen, so
/// that the page draws, and shows once it has: any sooner it could show what it drew the
/// last time.
#[tauri::command]
pub fn over_opened(app: AppHandle, round: u64) {
    if !showing(&app).is_opening(round) {
        return;
    }
    let handle = app.clone();
    let asked = place().and_then(|()| PANEL.show_unseen()).and_then(|()| {
        windows::once_drawn(&window(&app), move || drawn(&handle, round))
            .map_err(|error| error.to_string())
    });
    if let Err(error) = asked {
        log::error!("failed to get the history over the launcher ready: {error}");
    }
}

/// Shows the history, unless it closed while its page drew. It covers the launcher
/// before it takes the keyboard: macOS tells the launcher of losing it while this is
/// shown.
fn drawn(app: &AppHandle, round: u64) {
    if !showing(app).is_opening(round) {
        return;
    }
    launcher::cover(app);
    log::info!("PROBE the history shows over the launcher");
    if !showing(app).show(round) {
        return;
    }
    // A click on the launcher closes the history after it lost the keyboard, when
    // an input method can no longer be told to drop what it composes there, and
    // it would go on from that the next time: it is told now.
    let shown = PANEL
        .show()
        .and_then(|()| PANEL.end_composition())
        .and_then(|()| PANEL.redraw_shadow());
    if let Err(error) = shown {
        log::error!("failed to show the history over the launcher: {error}");
    }
    if let Err(error) = app.emit_to(WINDOW_LABEL, SHOWN_EVENT, ()) {
        log::error!("failed to tell the page that the history shows: {error}");
    }
}

/// Closes the history alone, or does not open it any more. The launcher under it has
/// the keyboard again. Says where the history was. On the main thread.
pub fn close(app: &AppHandle) -> Was {
    let was = end(app);
    if was == Was::Open {
        launcher::uncover(app);
    }
    was
}

/// Closes the history for a launcher that hides.
pub fn close_with_the_launcher(app: &AppHandle) {
    end(app);
}

/// The page asks to close the history, which it does on Escape.
#[tauri::command]
pub fn close_over(app: AppHandle) {
    close(&app);
}

/// What an input method composes in the page is taken as typed while the panel still
/// has the keyboard: left alone, the input method could type it into the launcher.
fn end(app: &AppHandle) -> Was {
    let was = showing(app).close();
    if was == Was::Closed {
        return was;
    }
    take::stop(app);
    let hidden = match PANEL.has_keyboard() {
        Ok(true) => PANEL.end_composition(),
        Ok(false) => Ok(()),
        Err(error) => Err(error),
    }
    .and_then(|()| PANEL.hide());
    if let Err(error) = hidden {
        log::error!("failed to hide the history over the launcher: {error}");
    }
    screen::turn_away(app);
    if let Err(error) = app.emit_to(WINDOW_LABEL, CLOSED_EVENT, ()) {
        log::error!("failed to tell the page that the history closed: {error}");
    }
    was
}

/// The user left the history. A click on the Dock or the wallpaper leaves the launcher
/// too. What took the keyboard is known a moment later: the launcher, for a click on
/// it, which stays, or something else, which both hide for.
fn left(app: &AppHandle, how: Left) {
    let Some(round) = covers(app) else {
        return;
    };
    match how {
        Left::ForNoApp => launcher::hide(app),
        // macOS is still giving the keyboard.
        Left::ForAnApp => a_turn_later(app, move |app| left_for_a_window(app, round)),
    }
}

fn left_for_a_window(app: &AppHandle, round: u64) {
    if covers(app) != Some(round) {
        return;
    }
    if launcher::has_keyboard() {
        close(app);
    } else {
        launcher::hide_window(app);
    }
}

/// Puts the history over the launcher, which is where it shows.
fn place() -> Result<(), String> {
    let at = placement::over(launcher::frame()?);
    PANEL.place(at.x, at.y)
}

/// The window Tauri made for the history, which is there once its page listens. It
/// never shows: the history is in its panel.
fn window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window(WINDOW_LABEL)
        .expect("the page of the history over the launcher listens, so its window is there")
}

fn showing(app: &AppHandle) -> MutexGuard<'_, Showing> {
    app.state::<State>()
        .inner()
        .showing
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}
