//! Hako's windows besides the launcher: ordinary windows of a Mac app. They
//! stay when the user goes to another app or uses the launcher, and close with
//! ⌘W (`menu.rs`). While one is open, Hako is an app with a Dock icon, found
//! with ⌘Tab too; when the last one closes, Hako goes back to the menu bar
//! alone.
//!
//! `tauri.conf.json` declares each, and only the one of the Bots has a button that
//! puts it away in the Dock. One is made when it is asked for, out of sight, shows once its page
//! has drawn what it has to show, and is gone when it closes.

mod opening;
mod platform;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::utils::config::WindowConfig;
use tauri::{
    AppHandle, Manager, Webview, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};

use crate::permissions::steps;
use crate::{displays, launcher, placement, switcher, toast};
use opening::{Ask, Opening, Openings};
pub use platform::once_drawn;

/// How long a window waits for its page to draw what it has to show, before it
/// shows as it is. The first page of a Hako just installed is the slowest there
/// is: it took 3.4 s on a Mac of CI, and up to 2.1 s on the next starts.
const PAGE_WAIT: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct State {
    /// Whether Hako is in the Dock.
    in_the_dock: AtomicBool,
    openings: Mutex<Openings>,
}

/// Opens the window with the label, or brings it forward when it is open, and
/// says whether there is one. The launcher is hidden for it, and gives up the
/// front when Hako has it without a window, for Hako to come forward with this
/// one ([`make`]). On the main thread.
///
/// It does not wait for its page forever ([`PAGE_WAIT`]). A window left out of
/// sight would count as open: opening Hako again would bring that forward and
/// not show the launcher.
pub fn open(app: &AppHandle, label: &str) -> bool {
    launcher::hide(app);
    // The lock is let go before a window is touched, which can come back here.
    let ask = with_opening(app, label, Opening::ask);
    match ask {
        Ask::Make(window) => return make_and_wait(app, label, window),
        Ask::Wait => {}
        Ask::BringForward => show(app, label),
    }
    true
}

/// The page of the window has what to show, or knows that it cannot have it. It
/// has not drawn it yet: shown now, the window could show what the page drew
/// before.
#[tauri::command]
pub fn window_ready(window: WebviewWindow) {
    let app = window.app_handle();
    let label = window.label().to_owned();
    let (number, waited) = with_opening(app, &label, |opening| {
        (opening.window(), opening.since_asked())
    });
    if let Some(waited) = waited {
        log::info!("the page of {label} is ready, {waited} ms after the window was asked for");
    }
    let handle = app.clone();
    let drawn = move || {
        if with_opening(&handle, &label, |opening| opening.page_drawn(number)) {
            show(&handle, &label);
        }
    };
    if let Err(error) = once_drawn(&window, drawn) {
        log::error!("failed to wait for a page to draw: {error}");
    }
}

/// Makes the window out of sight, and shows it as it is when its page has not
/// drawn in time.
fn make_and_wait(app: &AppHandle, label: &str, window: u64) -> bool {
    if let Err(error) = make(app, || try_make(app, label)) {
        log::error!("failed to make the window of {label}: {error}");
        with_opening(app, label, Opening::closed);
        return false;
    }
    let handle = app.clone();
    let label = label.to_owned();
    std::thread::spawn(move || {
        std::thread::sleep(PAGE_WAIT);
        let waited = handle.clone();
        let asked = handle.run_on_main_thread(move || {
            let late = with_opening(&waited, &label, |opening| opening.ran_out(window));
            if late {
                log::error!(
                    "the page of {label} did not draw within {} ms, so its window shows as it is",
                    PAGE_WAIT.as_millis()
                );
                show(&waited, &label);
            }
        });
        if let Err(error) = asked {
            log::error!("failed to stop waiting for the page of a window: {error}");
        }
    });
    true
}

/// The window is made without focus (`focus` in `tauri.conf.json`), as Tauri
/// would bring Hako to the front then, long before there is a window to see. So
/// the page is given the keyboard of the window here, and it is before the
/// window shows: macOS would otherwise pick what has the keyboard, the first
/// button of the page.
fn try_make(app: &AppHandle, label: &str) -> tauri::Result<()> {
    let config = config(app, label);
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

/// Brings the window forward when it is open.
pub fn bring_forward(app: &AppHandle, label: &str) {
    if app.get_webview_window(label).is_some() {
        show(app, label);
    }
}

/// Shows the window in front with the keyboard, also when Hako was hidden:
/// macOS shows no window of a hidden app, and Tauri gives none the keyboard.
fn show(app: &AppHandle, label: &str) {
    match try_show(app, label) {
        Ok(()) => log::info!("showed the window of {label}"),
        Err(error) => log::error!("failed to show the window of {label}: {error}"),
    }
}

fn try_show(app: &AppHandle, label: &str) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(label) else {
        return Ok(());
    };
    try_front(app, "before it shows");
    #[cfg(target_os = "macos")]
    app.show()?;
    if window.is_minimized()? {
        window.unminimize()?;
    }
    window.show()?;
    window.set_focus()
}

/// What `tauri.conf.json` says of the window.
pub fn config<'a>(app: &'a AppHandle, label: &str) -> &'a WindowConfig {
    app.config()
        .app
        .windows
        .iter()
        .find(|window| window.label == label)
        .expect("tauri.conf.json declares every window")
}

fn with_opening<T>(app: &AppHandle, label: &str, with: impl FnOnce(&mut Opening) -> T) -> T {
    let state = app.state::<State>();
    let mut openings = state
        .openings
        .lock()
        .expect("where the windows are never gets poisoned");
    with(openings.of(label))
}

/// Puts Hako in the Dock and makes a window, out of sight and with Hako not in
/// front. macOS decides as a window is made and as an app comes forward whether
/// the app is one with a Dock icon. For a Hako that gets its icon later, the
/// window belongs in the space of an app in full screen, which macOS then
/// leaves without it, and the app before Hako stays the one in front, which
/// leaves the keyboard nowhere when Hako is hidden.
fn make<T>(app: &AppHandle, make: impl FnOnce() -> tauri::Result<T>) -> tauri::Result<T> {
    set_in_the_dock(app, true);
    let made = make();
    if made.is_err() {
        follow(app);
    }
    made
}

/// Takes Hako out of the Dock when its last window closes. A window that
/// closes is gone from Tauri's windows by the time it is said to be destroyed.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed) {
        with_opening(window.app_handle(), window.label(), Opening::closed);
        log::info!("the window of {} closed", window.label());
        follow(window.app_handle());
    }
}

/// Whether an ordinary window is open: on the screen, behind other
/// apps or hidden with Hako.
pub fn is_any_open(app: &AppHandle) -> bool {
    any_ordinary(app.webview_windows().keys())
}

/// Has Hako in the Dock while a window is open. When the last one closes,
/// leaving the Dock also makes macOS give the keyboard to the app that had it
/// before.
fn follow(app: &AppHandle) {
    set_in_the_dock(app, is_any_open(app));
}

/// TRY: says who is in front, and gives up the front in one of the ways.
fn try_front(app: &AppHandle, when: &'static str) {
    #[cfg(target_os = "macos")]
    if let Err(error) = app.run_on_main_thread(move || {
        use objc2_app_kit::{
            NSApplication, NSApplicationActivationOptions, NSRunningApplication, NSWorkspace,
        };
        use objc2_foundation::{MainThreadMarker, NSString};
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        let ours = NSApplication::sharedApplication(main);
        let way = std::fs::read_to_string("/tmp/hako-try").unwrap_or_default();
        let say = |what: &str| {
            let workspace = NSWorkspace::sharedWorkspace();
            let name = |app: Option<objc2::rc::Retained<NSRunningApplication>>| {
                app.and_then(|app| app.localizedName())
                    .map(|name| name.to_string())
            };
            log::info!(
                "TRY {when} {what} ({}): active {}, in front {:?}, menu bar {:?}",
                way.trim(),
                ours.isActive(),
                name(workspace.frontmostApplication()),
                name(workspace.menuBarOwningApplication()),
            );
        };
        say("was");
        if !ours.isActive() {
            return;
        }
        match (way.trim(), when) {
            ("hide", "before the Dock") | ("late hide", "before it shows") => ours.hide(None),
            ("deactivate", "before the Dock") => ours.deactivate(),
            ("dock", "before the Dock") => {
                let id = NSString::from_str("com.apple.dock");
                let docks = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id);
                if let Some(dock) = docks.firstObject() {
                    dock.activateWithOptions(NSApplicationActivationOptions::empty());
                }
            }
            _ => return,
        }
        say("is");
    }) {
        log::error!("TRY {error}");
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, when);
}

fn set_in_the_dock(app: &AppHandle, in_the_dock: bool) {
    let before = app
        .state::<State>()
        .in_the_dock
        .swap(in_the_dock, Ordering::Relaxed);
    if before == in_the_dock {
        return;
    }
    if in_the_dock {
        try_front(app, "before the Dock");
    }
    #[cfg(target_os = "macos")]
    {
        use tauri::ActivationPolicy;
        let policy = if in_the_dock {
            ActivationPolicy::Regular
        } else {
            ActivationPolicy::Accessory
        };
        if let Err(error) = app.set_activation_policy(policy) {
            log::error!("failed to bring Hako in or out of the Dock: {error}");
            return;
        }
    }
    log::info!("Hako is in the Dock: {in_the_dock}");
}

fn any_ordinary<'a>(labels: impl IntoIterator<Item = &'a String>) -> bool {
    labels.into_iter().any(|label| is_ordinary(label))
}

/// Neither the launcher, the list to switch between windows, the notice that something was
/// copied nor the steps beside System Settings are.
fn is_ordinary(label: &str) -> bool {
    ![
        launcher::WINDOW_LABEL,
        switcher::WINDOW_LABEL,
        steps::WINDOW_LABEL,
        toast::WINDOW_LABEL,
    ]
    .contains(&label)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(labels: &[&str]) -> bool {
        any_ordinary(&labels.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn the_launcher_alone_is_no_open_window() {
        assert!(!open(&["launcher"]));
        assert!(!open(&["launcher", "switcher", "steps", "toast"]));
    }

    #[test]
    fn a_window_is_open_until_the_last_one_closes() {
        assert!(open(&["launcher", "settings", "welcome"]));
        assert!(open(&["launcher", "welcome"]));
        assert!(open(&["launcher", "permissions", "steps"]));
        assert!(!open(&["launcher"]));
    }
}
