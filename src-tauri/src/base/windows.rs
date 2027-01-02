//! Hako's windows besides the launcher: ordinary windows of a Mac app. They
//! stay when the user goes to another app or uses the launcher, and close with
//! ⌘W (`menu.rs`). While one is open, Hako is an app with a Dock icon, found
//! with ⌘Tab too; when the last one closes, Hako goes back to the menu bar
//! alone.
//!
//! `tauri.conf.json` declares each, and only the one of the Bots has a button that
//! puts it away in the Dock. One is made when it is asked for, out of sight, shows once its page
//! has drawn what it has to show, and is gone when it closes. One that was open in the Hako
//! before can open where it was ([`reopen`]).

mod opening;
mod platform;
#[cfg_attr(
    not(feature = "bots"),
    allow(dead_code, reason = "no other window opens again")
)]
mod stood;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use tauri::utils::config::WindowConfig;
use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Webview, WebviewWindow, WebviewWindowBuilder,
    Window, WindowEvent,
};

use crate::base::launcher;
use crate::support::{displays, placement};
use opening::{Ask, Opening, Openings};
pub use platform::{keep_running, let_go, once_drawn};
#[cfg(feature = "bots")]
pub use stood::Stood;
use stood::{Among, Frame};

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
    log::info!("the window of {label} is asked for");
    launcher::hide(app);
    // The lock is let go before a window is touched, which can come back here.
    let ask = with_opening(app, label, Opening::ask);
    match ask {
        Ask::Make(window) => return make_and_wait(app, label, window, None),
        Ask::Wait => {}
        Ask::BringForward => show(app, label),
    }
    true
}

/// Where the window stands, for the next Hako to open it there. None when it is not open. On
/// the main thread.
#[cfg(feature = "bots")]
pub fn stands(app: &AppHandle, label: &str) -> Option<Stood> {
    let window = app.get_webview_window(label)?;
    let about_to = with_opening(app, label, |opening| opening.about_to_show());
    stood::of(app, &window, about_to)
        .inspect_err(|error| log::error!("failed to find where a window is: {error}"))
        .ok()
}

/// Opens the window where it stood in the Hako before, unless the user opened it already. On
/// the main thread.
#[cfg(feature = "bots")]
pub fn reopen(app: &AppHandle, label: &str, stood: &Stood) {
    log::info!("the window of {label} was open before: {:?}", stood.among);
    let window = with_opening(app, label, |opening| opening.reopen(stood.among));
    if let Some(window) = window {
        make_and_wait(app, label, window, stood.frame);
    }
}

/// Keeps the page of a window running until the window shows. Nobody sees it before that, and
/// macOS would have it come after everything else that a busy Mac does.
pub fn on_page_load(webview: &Webview, payload: &PageLoadPayload) {
    let (app, label) = (webview.app_handle(), webview.label());
    if matches!(payload.event(), PageLoadEvent::Started)
        && with_opening(app, label, |opening| opening.is_preparing())
        && let Err(error) = keep_running(webview)
    {
        log::error!("failed to keep the page of {label} running: {error}");
    }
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
    #[cfg(target_os = "macos")]
    platform::probe::install(&window);
    let handle = app.clone();
    let drawn = move || {
        if let Some(among) = with_opening(&handle, &label, |opening| opening.page_drawn(number)) {
            show_first(&handle, &label, among);
        }
    };
    if let Err(error) = once_drawn(&window, drawn) {
        log::error!("failed to wait for a page to draw: {error}");
    }
}

/// Makes the window out of sight, and shows it as it is when its page has not
/// drawn in time.
fn make_and_wait(app: &AppHandle, label: &str, window: u64, frame: Option<Frame>) -> bool {
    if let Err(error) = make(app, || try_make(app, label, frame)) {
        log::error!("failed to make the window of {label}: {error}");
        with_opening(app, label, Opening::closed);
        return false;
    }
    log::info!("made the window of {label}");
    let handle = app.clone();
    let label = label.to_owned();
    std::thread::spawn(move || {
        std::thread::sleep(PAGE_WAIT);
        let waited = handle.clone();
        let asked = handle.run_on_main_thread(move || {
            let late = with_opening(&waited, &label, |opening| opening.ran_out(window));
            if let Some(among) = late {
                log::error!(
                    "the page of {label} did not draw within {} ms, so its window shows as it is",
                    PAGE_WAIT.as_millis()
                );
                show_first(&waited, &label, among);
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
fn try_make(app: &AppHandle, label: &str, frame: Option<Frame>) -> tauri::Result<()> {
    let config = config(app, label);
    let mut builder = WebviewWindowBuilder::from_config(app, config)?;
    if let Some(frame) = frame {
        builder = builder
            .position(frame.x, frame.y)
            .inner_size(frame.width, frame.height);
    } else {
        let place = displays::place(app, |cursor, primary, displays| {
            placement::centre(cursor, primary, displays, config.width, config.height)
        })?;
        if let Some(place) = place {
            builder = builder.position(place.x, place.y);
        }
    }
    let window = builder.build()?;
    AsRef::<Webview>::as_ref(&window).set_focus()
}

/// Hides the buttons macOS draws, of a window that has its own to close it. ⌘W still does.
pub fn hide_buttons(app: &AppHandle, label: &str) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    if let Err(error) = platform::hide_buttons(&window) {
        log::error!("failed to hide the buttons of a window: {error}");
    }
}

/// Makes the window this tall in points, with its middle where it was.
pub fn fit(window: &WebviewWindow, height: f64) -> tauri::Result<()> {
    let scale = window.scale_factor()?;
    let size = window.inner_size()?.to_logical::<f64>(scale);
    if size.height == height {
        return Ok(());
    }
    let place = window.outer_position()?.to_logical::<f64>(scale);
    window.set_size(LogicalSize::new(size.width, height))?;
    let y = place.y - ((height - size.height) / 2.0).round();
    window.set_position(LogicalPosition::new(place.x, y))
}

/// Brings the window forward when it is open.
pub fn bring_forward(app: &AppHandle, label: &str) {
    if app.get_webview_window(label).is_some() {
        show(app, label);
    }
}

fn show(app: &AppHandle, label: &str) {
    show_among(app, label, Among::InFront);
}

/// Shows a window that was out of sight until now. Its page needs no keeping any more.
fn show_first(app: &AppHandle, label: &str, among: Among) {
    #[cfg(target_os = "macos")]
    {
        platform::probe::watch(app, label);
        let way = platform::probe::way();
        if way >= 3 {
            if way == 3
                && let Some(window) = app.get_webview_window(label)
            {
                let _ = let_go(&window);
            }
            let (app, label) = (app.clone(), label.to_owned());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                let on = app.clone();
                let _ = app.run_on_main_thread(move || show_then(&on, &label, among));
            });
            return;
        }
    }
    show_then(app, label, among);
}

fn show_then(app: &AppHandle, label: &str, among: Among) {
    #[cfg(target_os = "macos")]
    log::info!("PROBE show {:.3}", platform::probe::now());
    show_among(app, label, among);
    #[cfg(target_os = "macos")]
    if platform::probe::way() == 1 || platform::probe::way() == 5 {
        if let Some(window) = app.get_webview_window(label) {
            let go = platform::let_go_script();
            let _ = window.eval(format!(
                "if (document.visibilityState === 'visible') {{ {go} }} else {{ document.addEventListener('visibilitychange', () => {{ {go} }}, {{ once: true }}) }}"
            ));
        }
        return;
    }
    if let Some(window) = app.get_webview_window(label)
        && let Err(error) = let_go(&window)
    {
        log::error!("failed to let the page of {label} go: {error}");
    }
}

fn show_among(app: &AppHandle, label: &str, among: Among) {
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let shown = match among {
        Among::InFront => show_in_front(app, &window),
        Among::OnTop => stood::put_on_top(&window),
        Among::Under(other) => stood::put_under(&window, other),
        Among::Last => stood::put_last(&window),
        Among::InTheDock => window.minimize(),
    };
    match shown {
        Ok(()) => log::info!("showed the window of {label}"),
        Err(error) => log::error!("failed to show the window of {label}: {error}"),
    }
}

/// Shows the window in front with the keyboard, also when Hako was hidden:
/// macOS shows no window of a hidden app, and Tauri gives none the keyboard.
#[cfg_attr(not(target_os = "macos"), expect(unused_variables))]
fn show_in_front(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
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
    with(openings(&state).of(label))
}

fn openings(state: &State) -> MutexGuard<'_, Openings> {
    state
        .openings
        .lock()
        .expect("where the windows are never gets poisoned")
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
/// apps or hidden with Hako. The launcher and the other panels are not, nor are the steps to a
/// permission: they are not opened here.
pub fn is_any_open(app: &AppHandle) -> bool {
    let windows = app.webview_windows();
    let state = app.state::<State>();
    let openings = openings(&state);
    windows.keys().any(|label| openings.has_made(label))
}

/// Has Hako in the Dock while a window is open. When the last one closes,
/// leaving the Dock also makes macOS give the keyboard to the app that had it
/// before.
fn follow(app: &AppHandle) {
    set_in_the_dock(app, is_any_open(app));
}

fn set_in_the_dock(app: &AppHandle, in_the_dock: bool) {
    let before = app
        .state::<State>()
        .in_the_dock
        .swap(in_the_dock, Ordering::Relaxed);
    if before == in_the_dock {
        return;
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
