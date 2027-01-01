//! The notice at the bottom of the screen that something was copied, which the launcher
//! leaves behind as it closes. It takes neither the keyboard nor clicks: those go on to
//! the app the user came from.

mod showing;

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder};

use crate::base::{launcher, windows};
use crate::support::displays;
use crate::support::motion;
use crate::support::panel::Panel;
use crate::support::placement::{self, Screen};
use showing::{Do, Ended, Showing};

/// The label `tauri.conf.json` gives the window.
pub const WINDOW_LABEL: &str = "toast";

/// Over the windows other apps keep in front of the rest, and under the launcher. No other
/// window of Hako is on its level.
const PANEL: Panel = Panel {
    label: WINDOW_LABEL,
    above_floating: 1,
    takes_keyboard: false,
};

/// How long the notice shows, from when it starts to until it starts to fade away.
const SHOWS_FOR: Duration = Duration::from_millis(1500);

/// How long it takes to appear, and to fade away: `--comes` and `--goes` of the pages
/// (`src/shared/style/values.css`).
const COMES_IN: Duration = Duration::from_millis(200);
const GOES_IN: Duration = Duration::from_millis(120);

/// How long the notice waits for its page to draw. Any later, the user has gone on.
const DRAW_WAIT: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct State {
    showing: Mutex<Showing>,
}

/// Makes the notice, out of sight. Once, after the launcher's page has drawn: with this page
/// loading beside it, Hako hears that it has about 0.8 s later on macOS 26, and the launcher
/// waits for that to show.
pub fn make(app: &AppHandle) {
    let made = WebviewWindowBuilder::from_config(app, windows::config(app, WINDOW_LABEL))
        .and_then(WebviewWindowBuilder::build);
    if let Err(error) = made {
        log::error!("failed to make the window of the notice: {error}");
        return;
    }
    // It never has the keyboard to lose, and does not hear of clicks.
    PANEL.make(app, |_| {});
}

/// The page has what to show.
#[tauri::command]
pub fn toast_ready(app: AppHandle) {
    showing(&app).page_ready();
    log::info!("the page of the notice is ready");
    crate::probe::let_go(&app, WINDOW_LABEL);
}

/// Says that something was copied. Once the launcher has hidden, when it hides: macOS
/// looks for another window of Hako to give the keyboard to as it does. On the main thread.
pub fn copied(app: &AppHandle) {
    let Some(notice) = showing(app).begin() else {
        crate::probe::say("copied", "toast NOT-READY");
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
            crate::probe::say("copied", "toast SHOWN");
            crate::probe::let_go(app, WINDOW_LABEL);
            after(app, SHOWS_FOR, Ended::Time, notice);
            PANEL
                .redraw_shadow()
                .and_then(|()| PANEL.fade(1.0, time(COMES_IN, motion::is_reduced())))
        }
        Some(Do::FadeOut) => {
            let goes_in = time(GOES_IN, motion::is_reduced());
            after(app, goes_in, Ended::Fading, notice);
            PANEL.fade(0.0, goes_in)
        }
        Some(Do::GiveUp) => {
            crate::probe::say("copied", "toast GAVE-UP");
            crate::probe::let_go(app, WINDOW_LABEL);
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

/// How long something takes that moves: nothing when this Mac is set to reduce motion.
fn time(time: Duration, is_reduced: bool) -> Duration {
    if is_reduced { Duration::ZERO } else { time }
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

/// The window Tauri made for the notice, which is there once its page is ready. It never
/// shows: the notice is in its panel.
fn window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window(WINDOW_LABEL)
        .expect("the page of the notice is ready, so its window is there")
}

fn showing(app: &AppHandle) -> MutexGuard<'_, Showing> {
    app.state::<State>()
        .inner()
        .showing
        .lock()
        .expect("where the notice is never gets poisoned")
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALUES: &str = include_str!("../../../src/shared/style/values.css");

    #[test]
    fn the_notice_comes_and_goes_as_fast_as_what_is_in_a_page() {
        for (name, time) in [("--comes", COMES_IN), ("--goes", GOES_IN)] {
            assert!(
                VALUES.contains(&format!("{name}: {}ms;", time.as_millis())),
                "{name}"
            );
        }
    }

    #[test]
    fn the_notice_comes_and_goes_at_once_with_reduced_motion() {
        assert_eq!(time(COMES_IN, true), Duration::ZERO);
        assert_eq!(time(COMES_IN, false), COMES_IN);
    }
}
