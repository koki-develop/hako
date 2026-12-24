//! The notice at the bottom of the screen that something was copied, which the launcher
//! leaves behind as it closes. It takes neither the keyboard nor clicks: those go on to
//! the app the user came from.

mod showing;

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow};

use crate::panel::Panel;
use crate::placement::{self, Screen};
use crate::{displays, launcher, windows};
pub use showing::Ended;
use showing::{Do, Showing};

/// The label `tauri.conf.json` gives the window.
pub const WINDOW_LABEL: &str = "toast";

/// Over the windows other apps keep in front of the rest, and under the launcher. No other
/// window of Hako is on its level.
const PANEL: Panel = Panel {
    label: WINDOW_LABEL,
    above_floating: 1,
    takes_keyboard: false,
};

/// What macOS announces through assistive technology, as the page says it.
const SAYS: &str = "コピーしました";

/// How long the notice shows, from when it starts to until it starts to fade away.
const SHOWS_FOR: Duration = Duration::from_millis(1500);

/// How long it takes to appear, and to fade away.
const FADES_FOR: Duration = Duration::from_millis(150);

/// How long the notice waits for its page to draw. Any later, the user has gone on.
const DRAW_WAIT: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct State {
    showing: Mutex<Showing>,
}

/// Moves the notice into its panel. Once, before it is first shown.
pub fn finish(app: &AppHandle) {
    // It never has the keyboard to lose, and does not hear of clicks.
    PANEL.make(app, |_| {});
}

/// The page has what to show.
#[tauri::command]
pub fn toast_ready(app: AppHandle) {
    showing(&app).page_ready();
}

/// Says that something was copied. Once the launcher has hidden: macOS looks for another
/// window of Hako to give the keyboard to as it does. On the main thread.
pub fn copied(app: &AppHandle) {
    let Some(notice) = showing(app).begin() else {
        log::info!("the page of the notice is not ready, and nothing says that it was copied");
        return;
    };
    if let Err(error) = place() {
        log::error!("failed to place the notice: {error}");
    }
    let drawn = app.clone();
    // Out of sight until the page has drawn: it may still hold what it drew in the light or
    // the dark of the last time.
    let asked = PANEL
        .fade(0.0, Duration::ZERO)
        .and_then(|()| PANEL.show_unseen())
        .and_then(|()| {
            windows::once_drawn(&window(app), move || ended(&drawn, Ended::Drawing, notice))
                .map_err(|error| error.to_string())
        });
    if let Err(error) = asked {
        log::error!("failed to get the notice ready: {error}");
    }
    after(app, DRAW_WAIT, Ended::Patience, notice);
}

/// Takes the notice away at once, for the launcher that shows. On the main thread.
pub fn stop(app: &AppHandle) {
    let was_there = showing(app).stop();
    if was_there && let Err(error) = PANEL.hide() {
        log::error!("failed to hide the notice: {error}");
    }
}

fn ended(app: &AppHandle, what: Ended, notice: u64) {
    let act = showing(app).ended(what, notice);
    let done = match act {
        None => return,
        Some(Do::FadeIn) => {
            after(app, SHOWS_FOR, Ended::Time, notice);
            probe(app, Ended::Drawing);
            PANEL
                .redraw_shadow()
                .and_then(|()| PANEL.fade(1.0, FADES_FOR))
        }
        Some(Do::FadeOut) => {
            after(app, FADES_FOR, Ended::Fading, notice);
            PANEL.fade(0.0, FADES_FOR)
        }
        Some(Do::GiveUp) => {
            log::error!(
                "the page of the notice did not draw within {} ms, so it does not show",
                DRAW_WAIT.as_millis()
            );
            PANEL.hide()
        }
        Some(Do::Hide) => PANEL.hide(),
    };
    if let Err(error) = done {
        log::error!("failed to go on with the notice: {error}");
    }
}

/// PROBE, not for merge: how macOS is told, by the way asked for.
pub fn probe(app: &AppHandle, at: Ended) {
    let way: u8 = std::env::args()
        .find_map(|one| one.strip_prefix("--probe-way=")?.parse().ok())
        .unwrap_or(4);
    #[cfg(target_os = "macos")]
    match (at, way) {
        // Before the launcher hides, and right after.
        (Ended::Patience, 1 | 9 | 11) | (Ended::Time, 2 | 3 | 10) => {
            launcher::probe_announce(way, None)
        }
        (Ended::Drawing, 4 | 8) => launcher::probe_announce(way, None),
        (Ended::Drawing, 7) => {
            let panel = PANEL.probe_element().expect("the panel");
            launcher::probe_announce(way, Some(&panel));
        }
        (Ended::Drawing, 5 | 6) => {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                let _ = app.run_on_main_thread(move || launcher::probe_announce(way, None));
            });
        }
        _ => {}
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, at, way);
    let _ = SAYS;
}

fn after(app: &AppHandle, wait: Duration, what: Ended, notice: u64) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        let handle = app.clone();
        if let Err(error) = app.run_on_main_thread(move || ended(&handle, what, notice)) {
            log::error!("failed to go on with the notice on the main thread: {error}");
        }
    });
}

/// Puts the notice at the bottom of the display the launcher was on.
fn place() -> Result<(), String> {
    let screen = Screen::of(launcher::frame()?, &displays::screens());
    let screen = screen.ok_or("no display is connected")?;
    let size = PANEL.frame()?;
    let at = placement::at_the_bottom(screen, size.width, size.height);
    PANEL.place(at.x, at.y)
}

/// The window Tauri made for the notice. It never shows: the notice is in its panel.
fn window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window(WINDOW_LABEL)
        .expect("tauri.conf.json declares the window of the notice")
}

fn showing(app: &AppHandle) -> MutexGuard<'_, Showing> {
    app.state::<State>()
        .inner()
        .showing
        .lock()
        .expect("where the notice is never gets poisoned")
}
