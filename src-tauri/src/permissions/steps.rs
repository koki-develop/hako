//! The small window beside System Settings with the steps to give a permission,
//! where macOS leaves the user to find them. It never takes the keyboard or the
//! front, which System Settings needs, and is not one of Hako's ordinary windows
//! (`windows.rs`): Hako is in the Dock for the window that asked.

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewWindow, WebviewWindowBuilder};

use super::waiting::{Do, Seen, Waiting};
use super::{Here, Permission, control, platform, steps_for};
use crate::placement::{self, Frame};
use crate::{displays, system, windows};

/// The label `tauri.conf.json` gives the window.
pub const WINDOW_LABEL: &str = "steps";

/// How often Hako looks whether the permission is given. macOS does not say.
const EVERY: Duration = Duration::from_millis(500);

/// Tells the page that the steps are others now.
const CHANGED_EVENT: &str = "steps-changed";

/// Tells the page that the permission is given, which it shows before it says
/// so with `steps_finished`.
const GIVEN_EVENT: &str = "steps-given";

/// Which steps the user is to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Steps {
    /// Add Hako to the list, for all apps.
    Add,
    /// Take Hako off the list, where it is for some apps alone, and add it.
    AddAgain,
    /// Allow all apps, on a macOS whose steps are not known.
    AllowAllApps,
    /// Allow reading what other apps copied.
    AllowReading,
}

/// Waiting for the user to give a permission, one at a time: the last one they
/// asked for.
#[derive(Default)]
pub struct State(Mutex<Now>);

#[derive(Default)]
struct Now {
    /// Which wait this is, to tell it from those before.
    wait: u64,
    /// The label of the window the user asked from.
    asker: String,
    steps: Option<Steps>,
    /// How tall the page is, once it has drawn.
    height: Option<f64>,
    /// What the window goes beside, once it is to show.
    beside: Option<Option<Frame>>,
    /// Whether the page is showing that the permission is given.
    given: bool,
}

/// Waits until the user gives the permission, with the steps to it beside System
/// Settings where there are any, and brings the window they asked from forward
/// then. On the main thread.
pub fn wait_for(app: &AppHandle, permission: Permission, asker: &str) {
    let steps = steps_for(&Here::new(app, asker), permission);
    let wait = {
        let mut now = now(app);
        *now = Now {
            wait: now.wait + 1,
            asker: asker.to_owned(),
            steps,
            // The page of a window that is there already draws anew.
            ..Now::default()
        };
        now.wait
    };
    match (steps, window(app)) {
        (Some(_), Some(window)) => tell(&window, CHANGED_EVENT),
        (Some(_), None) => make(app),
        (None, _) => close(app),
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let mut waiting = Waiting::default();
        loop {
            std::thread::sleep(EVERY);
            if permission != Permission::ReadClipboard {
                control::look();
            }
            let looked = app.clone();
            let going_on = system::on_main_thread(&app, move || {
                let over = look(&looked, permission, wait, &mut waiting);
                (!over).then_some(waiting)
            });
            match going_on.flatten() {
                Some(going_on) => waiting = going_on,
                None => return,
            }
        }
    });
}

/// Which wait there was last. It is another one once the user asks for a
/// permission again, and once they leave the switches.
pub fn turn(app: &AppHandle) -> u64 {
    now(app).wait
}

/// Waits for no permission any more.
pub fn stop_waiting(app: &AppHandle) {
    {
        let mut now = now(app);
        *now = Now {
            wait: now.wait + 1,
            ..Now::default()
        };
    }
    close(app);
}

/// Looks once, and says whether the wait is over.
fn look(app: &AppHandle, permission: Permission, wait: u64, waiting: &mut Waiting) -> bool {
    let (is_last, asker) = {
        let now = now(app);
        (now.wait == wait, now.asker.clone())
    };
    if !is_last {
        return true;
    }
    let mac = Here::new(app, &asker);
    let seen = Seen {
        given: super::Mac::is_given(&mac, permission),
        asker_open: app.get_webview_window(&asker).is_some(),
        settings: platform::settings(),
    };
    match waiting.look(seen, EVERY) {
        Do::Wait => change(app, steps_for(&mac, permission)),
        Do::ShowSteps(beside) => {
            now(app).beside = Some(beside);
            arrange(app);
        }
        Do::CloseSteps => close(app),
        Do::Finish => {
            log::info!("{permission:?} is given");
            finish(app, &asker);
            return true;
        }
        Do::Stop => {
            close(app);
            return true;
        }
    }
    false
}

/// The permission is given: the page says so for a moment where it shows, and
/// the window the user asked from comes forward.
fn finish(app: &AppHandle, asker: &str) {
    match window(app) {
        Some(window) if window.is_visible().unwrap_or(false) => {
            now(app).given = true;
            tell(&window, GIVEN_EVENT);
        }
        _ => {
            close(app);
            windows::bring_forward(app, asker);
        }
    }
}

/// Shows other steps when what the user did asks for others.
fn change(app: &AppHandle, steps: Option<Steps>) {
    {
        let mut now = now(app);
        if now.steps == steps {
            return;
        }
        now.steps = steps;
    }
    if let Some(window) = window(app) {
        tell(&window, CHANGED_EVENT);
    }
}

/// The steps the page is to show.
#[tauri::command]
pub fn read_steps(app: AppHandle) -> Option<Steps> {
    now(&app).steps
}

/// The page shows the steps, `height` points tall.
#[tauri::command]
pub fn steps_drawn(app: AppHandle, height: f64) {
    now(&app).height = Some(height);
    arrange(&app);
}

/// The page has shown that the permission is given. It may say so a moment after
/// the user went on to another one, whose steps stay.
#[tauri::command]
pub fn steps_finished(app: AppHandle) {
    let asker = {
        let now = now(&app);
        if !now.given {
            return;
        }
        now.asker.clone()
    };
    close(&app);
    windows::bring_forward(&app, &asker);
}

/// Shows the window as tall as its page, once both the page and System Settings
/// are there.
fn arrange(app: &AppHandle) {
    let (height, beside) = {
        let now = now(app);
        (now.height, now.beside)
    };
    if let (Some(height), Some(beside), Some(window)) = (height, beside, window(app))
        && let Err(error) = try_arrange(app, &window, height, beside)
    {
        log::error!("failed to show the steps to a permission: {error}");
    }
}

fn try_arrange(
    app: &AppHandle,
    window: &WebviewWindow,
    height: f64,
    beside: Option<Frame>,
) -> tauri::Result<()> {
    let width = windows::config(app, WINDOW_LABEL).width;
    window.set_size(LogicalSize::new(width, height))?;
    let place = displays::place(app, |cursor, primary, displays| {
        placement::beside(beside, cursor, primary, displays, width, height)
    })?;
    if let Some(place) = place {
        window.set_position(tauri::LogicalPosition::new(place.x, place.y))?;
    }
    window.show()
}

/// Makes the window out of sight: it shows once its page has drawn.
fn make(app: &AppHandle) {
    let made = WebviewWindowBuilder::from_config(app, windows::config(app, WINDOW_LABEL))
        .and_then(WebviewWindowBuilder::build)
        .map_err(|error| error.to_string());
    match made.map(|window| platform::keep_behind_on_click(&window)) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => log::error!("a click on the window of {WINDOW_LABEL} is taken: {error}"),
        Err(error) => log::error!("failed to make the window of {WINDOW_LABEL}: {error}"),
    }
}

fn close(app: &AppHandle) {
    if let Some(window) = window(app)
        && let Err(error) = window.close()
    {
        log::error!("failed to close the window of {WINDOW_LABEL}: {error}");
    }
}

fn tell(window: &WebviewWindow, event: &str) {
    if let Err(error) = window.emit_to(WINDOW_LABEL, event, ()) {
        log::error!("failed to tell the page of the steps: {error}");
    }
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(WINDOW_LABEL)
}

fn now(app: &AppHandle) -> MutexGuard<'_, Now> {
    app.state::<State>()
        .inner()
        .0
        .lock()
        .expect("which permission Hako waits for is never poisoned")
}
