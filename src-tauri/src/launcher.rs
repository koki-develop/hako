//! The launcher window: showing it, hiding it, and where it appears.

mod platform;
mod progress;
mod readiness;
mod turns;

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{AppHandle, Emitter, Manager, Theme, Webview, WebviewWindow, Window, WindowEvent};

use crate::apps::uninstall;
use crate::clipboard::over::Was;
use crate::panel::{Left, Panel};
use crate::placement::{self, Frame, Point};
use crate::{clipboard, displays, extensions, hotkey, items, system, toast, windows};
use progress::{Progress, Step};
use readiness::{Readiness, Show};
pub use turns::Screen;
use turns::{Do, Turn, Turns, Way};

/// The label `tauri.conf.json` gives the window.
pub const WINDOW_LABEL: &str = "launcher";

/// Over the windows other apps keep in front of the rest, and under the Dock. No
/// other window of Hako is on its level.
const PANEL: Panel = Panel {
    label: WINDOW_LABEL,
    above_floating: 2,
    takes_keyboard: true,
};

/// Tells the webview the launcher has just been shown, so it focuses the input,
/// empties it of anything that reached it after the launcher was hidden, and lets
/// assistive technology read the list.
const SHOWN_EVENT: &str = "launcher-shown";

/// Tells the webview the launcher has just been hidden, so it empties itself
/// while nobody sees it: macOS shows the window again with what it drew last,
/// before the webview can draw anything new. It keeps the list from assistive
/// technology until the launcher shows again.
const HIDDEN_EVENT: &str = "launcher-hidden";

/// Tells the webview that the clipboard history shows over the launcher, which has lost
/// the keyboard to it: the page closes what can be done with an item, and draws what is
/// under the input fainter.
const COVERED_EVENT: &str = "launcher-covered";

/// Tells the webview that the history over the launcher closed alone.
const UNCOVERED_EVENT: &str = "launcher-uncovered";

/// Tells the webview to draw once while the launcher is out of sight, and to
/// say when it has, with `launcher_drawn`.
const DRAW_EVENT: &str = "launcher-draw";

/// Tells the webview to turn to another screen, with the number it says back
/// with `launcher_turned` once what it shows is there, though not drawn yet.
const TURN_EVENT: &str = "launcher-turn";

/// How long after the start the page can be ready before the record says how far it
/// has come. The launcher goes on waiting for it.
const SLOW_START: Duration = Duration::from_secs(10);

/// How long the launcher waits for the page to draw out of sight before it
/// goes on without: it is then shown as it comes, which a Mac where the page
/// cannot draw out of sight still does.
const DRAW_WAIT: Duration = Duration::from_secs(2);

/// How long after the launcher hid an app can get what was meant for it. It takes a
/// few milliseconds.
const LEAVE_WAIT: Duration = Duration::from_secs(1);

/// Whether the launcher can be shown yet and how far its page has come, which screen
/// the page shows, and when Hako started, which the record measures from.
pub struct State {
    readiness: Mutex<Readiness>,
    progress: Mutex<Progress>,
    turns: Mutex<Turns>,
    started: Instant,
}

impl State {
    pub fn new() -> State {
        State {
            readiness: Mutex::default(),
            progress: Mutex::default(),
            turns: Mutex::default(),
            started: Instant::now(),
        }
    }
}

/// Moves the launcher into its panel. Once, before the launcher is first shown. While
/// the clipboard history is over it, the launcher has lost the keyboard to that, and
/// the history says when the user left both.
pub fn finish(app: &AppHandle) {
    let handle = app.clone();
    PANEL.make(app, move |left| {
        if clipboard::over::covers(&handle).is_some() {
            return;
        }
        match left {
            Left::ForAnApp => hide_window(&handle),
            Left::ForNoApp => hide(&handle),
        }
    });
    // PROBE: on the screen from the start, out of sight.
    if std::env::var("HAKO_PROBE_THROTTLE").is_ok_and(|way| way == "unseen") {
        let shown = place(app).and_then(|()| PANEL.show_unseen());
        log::info!("PROBE on the screen out of sight: {shown:?}");
    }
}

/// Records how far the page has come when it is not ready for long, as the launcher
/// does not show until it is. Not on the main thread, which may be what holds the
/// page up. Called once, as soon as Hako can record.
pub fn record_a_slow_start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let started = app.state::<State>().started;
        std::thread::sleep(SLOW_START.saturating_sub(started.elapsed()));
        if readiness(&app).is_loading() {
            // The page comes to its steps on the main thread, which is not to wait for
            // the record to be written.
            let so_far = progress(&app).to_string();
            log::info!(
                "the launcher's page is not ready {} ms after the start: {so_far}",
                started.elapsed().as_millis()
            );
        }
    });
}

pub fn on_page_load(webview: &Webview, payload: &PageLoadPayload) {
    if webview.label() != WINDOW_LABEL {
        return;
    }
    let step = match payload.event() {
        PageLoadEvent::Started => Step::Loading,
        PageLoadEvent::Finished => Step::Loaded,
    };
    reached(webview.app_handle(), step);
    if step == Step::Loaded
        && let Some(wait) = std::env::var("HAKO_PROBE_SHOW")
            .ok()
            .and_then(|wait| wait.parse().ok())
    {
        let app = webview.app_handle().clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(wait));
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || show(&handle, Screen::Items));
        });
    }
    #[cfg(target_os = "macos")]
    if step == Step::Loading {
        let _ = webview.with_webview(|webview| {
            // SAFETY: PROBE. Tauri hands out its WKWebView, on the main thread, and the method
            // gives a pid_t.
            let pid: i32 = unsafe {
                let webview: &objc2::runtime::NSObject = &*webview.inner().cast();
                objc2::msg_send![webview, _webProcessIdentifier]
            };
            log::info!("PROBE the launcher's page is in process {pid}");
        });
    }
    #[cfg(target_os = "macos")]
    if step == Step::Loading && std::env::var("HAKO_PROBE_THROTTLE").is_ok_and(|way| way == "hold")
    {
        let app = webview.app_handle().clone();
        let _ = webview.with_webview(move |webview| hold(&app, webview.inner()));
    }
}

/// PROBE: WebKit keeps the page running until a script it was given has answered, which
/// this one does once the page is ready.
#[cfg(target_os = "macos")]
fn hold(app: &AppHandle, webview: *mut std::ffi::c_void) {
    use objc2::runtime::{AnyClass, AnyObject, NSObject};
    let script = objc2_foundation::NSString::from_str(
        "if (!window.probeReady) await new Promise((r) => addEventListener('probe-ready', r, { once: true }));",
    );
    let app = app.clone();
    let done = block2::RcBlock::new(move |_: *mut AnyObject, error: *mut AnyObject| {
        let at = app.state::<State>().started.elapsed().as_millis();
        log::info!(
            "PROBE let the page go at {at} ms, error: {}",
            !error.is_null()
        );
    });
    // SAFETY: PROBE. Tauri hands out its WKWebView, on the main thread.
    unsafe {
        let webview: &NSObject = &*webview.cast();
        let world: *mut AnyObject =
            objc2::msg_send![AnyClass::get(c"WKContentWorld").unwrap(), pageWorld];
        let none: *mut AnyObject = std::ptr::null_mut();
        let () = objc2::msg_send![
            webview,
            callAsyncJavaScript: &*script,
            arguments: none,
            inFrame: none,
            inContentWorld: world,
            completionHandler: &*done
        ];
    }
    log::info!("PROBE holds the page");
}

/// The page asked for the items.
pub fn asked_for_items(app: &AppHandle) {
    reached(app, Step::Asked);
}

/// The page is given the items, with every kind of item listed.
pub fn given_every_item(app: &AppHandle) {
    reached(app, Step::Listed);
}

/// A page asked for an icon: the launcher's, or another.
pub fn asked_for_icon(app: &AppHandle, label: &str) {
    if label == WINDOW_LABEL {
        progress(app).asked_for_icon();
    }
}

/// A page is given an icon it asked for, or told there is none.
pub fn given_icon(app: &AppHandle, label: &str) {
    if label == WINDOW_LABEL {
        progress(app).given_icon();
    }
}

fn reached(app: &AppHandle, step: Step) {
    let at = app.state::<State>().started.elapsed();
    progress(app).reached(step, at);
}

/// Shows the launcher with the screen, on the display under the cursor, and
/// gives it the keyboard. Until the page has drawn once, the launcher would show
/// an empty window, so it is shown once the page has.
pub fn show(app: &AppHandle, screen: Screen) {
    // The locks are let go before the panel is touched: macOS can tell of the
    // keyboard while it is shown, and the launcher reads the state then.
    let asked = readiness(app).show(screen);
    match asked {
        Show::Now => {
            if let Some(visible) = is_visible() {
                let asked = turns(app).show(screen, visible);
                act(app, asked);
            }
        }
        Show::Later => log::info!("the launcher shows once its page has drawn"),
    }
    refresh(app, screen);
}

/// Shows the launcher with a screen the user chose in the items, which they go back
/// to from it. It has shown them, so its page has drawn.
pub fn show_from_items(app: &AppHandle, screen: Screen) {
    if let Some(visible) = is_visible() {
        let asked = turns(app).show_from_items(screen, visible);
        act(app, asked);
    }
}

fn act(app: &AppHandle, asked: Do) {
    match asked {
        Do::Show => {
            if let Err(error) = try_show(app) {
                log::error!("failed to show the launcher: {error}");
            }
        }
        Do::Hide => hide(app),
        Do::Turn(turn) => ask_to_turn(app, turn),
        Do::Wait => {}
    }
}

/// The items are brought up to date each time they are asked for, so an app
/// installed since the last time is found. The history is read anew by itself.
fn refresh(app: &AppHandle, screen: Screen) {
    if screen == Screen::Items {
        items::refresh(app);
    }
}

/// Asks the page to turn to a screen. The history is read for as long as the
/// page is to show it, and no longer: one over the launcher closes first.
fn ask_to_turn(app: &AppHandle, turn: Turn) {
    clipboard::over::close(app);
    clipboard::take::stop(app);
    match turn.to {
        Screen::Items => clipboard::screen::turn_away(app),
        Screen::Clipboard => clipboard::screen::turn_to(app, turn.round),
        Screen::Uninstall | Screen::Extension => clipboard::screen::turn_away(app),
    }
    extensions::turned(app, turn.to, turn.round);
    if turn.to != Screen::Uninstall {
        uninstall::turn_away(app);
    }
    if let Err(error) = app.emit_to(WINDOW_LABEL, TURN_EVENT, turn) {
        log::error!("failed to ask the webview to turn: {error}");
    }
}

/// The page has what the screen shows, `height` points tall and `below` points
/// under that, and the window takes that size. The page has turned once it has
/// drawn that too: shown any sooner, the window could have the screen before in
/// its first frame.
#[tauri::command]
pub fn launcher_turned(app: AppHandle, round: u64, height: f64, below: f64) {
    if !turns(&app).is_turning(round) {
        return;
    }
    resize(&app, height, below);
    let handle = app.clone();
    let asked = windows::once_drawn(&window(&app), move || turned(&handle, round));
    if let Err(error) = asked {
        log::error!("failed to wait for the page to draw: {error}");
    }
}

/// In a window that shows already the screen changes in place: showing it again
/// would move it to the display under the cursor, and have the page take what was
/// typed since for text of the last time.
fn turned(app: &AppHandle, round: u64) {
    let wanted = turns(app).turned(round);
    if wanted == Some(true)
        && is_visible() == Some(false)
        && let Err(error) = try_show(app)
    {
        log::error!("failed to show the launcher: {error}");
    }
}

/// Whether a window of Hako is in front under the launcher, and has the keyboard
/// once the launcher hides.
pub fn is_over_a_window(app: &AppHandle) -> bool {
    platform::is_frontmost() && windows::is_any_open(app)
}

/// Shows the launcher with the screen once a window of Hako that is closing is gone. When it is
/// the last, macOS gives the front and the keyboard to another app then, and the
/// launcher would lose the keyboard to it and hide.
pub fn show_after_a_window(app: &AppHandle, screen: Screen) {
    after_a_window(app, move |app| show(app, screen));
}

/// The same, with a screen the user chose in the items.
pub fn show_from_items_after_a_window(app: &AppHandle, screen: Screen) {
    after_a_window(app, move |app| show_from_items(app, screen));
}

fn after_a_window(app: &AppHandle, show: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    // Off the main thread and back, as macOS is still closing the window.
    std::thread::spawn(move || {
        let app = handle.clone();
        let asked = handle.run_on_main_thread(move || {
            if windows::is_any_open(&app) {
                show(&app);
            } else {
                platform::once_not_in_front(move || show(&app));
            }
        });
        if let Err(error) = asked {
            log::error!("failed to show the launcher: {error}");
        }
    });
}

/// Waits until macOS has brought Hako to the front for something the user pressed outside
/// it. The launcher makes room at once. Not on the main thread.
#[cfg(feature = "bots")]
pub fn wait_forward(app: &AppHandle) {
    // It takes some milliseconds.
    const WAIT: Duration = Duration::from_secs(1);
    let (tell, came) = std::sync::mpsc::channel();
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        give_way(&handle);
        // Nobody waits any more when it took too long.
        platform::once_brought_forward(move || {
            let _ = tell.send(());
        });
    });
    if let Err(error) = asked {
        log::error!("failed to wait for Hako to come to the front: {error}");
        return;
    }
    if came.recv_timeout(WAIT).is_err() {
        log::info!("macOS did not bring Hako to the front in time");
    }
}

/// Hides the launcher and hands the keyboard back to the app that had it.
/// Until the launcher is ready its panel is left alone: nothing of it is seen,
/// and its page, which waits for frames of the screen, has none off it.
pub fn hide(app: &AppHandle) {
    let ready = readiness(app).hide();
    let hidden = if ready {
        try_hide(app)
    } else {
        leave_the_front(app)
    };
    if let Err(error) = hidden {
        log::error!("failed to hide the launcher: {error}");
    }
}

/// Hides the launcher, and calls `then` once the app the user came from has the
/// keyboard. It never does when that takes long, as the user has gone on by then.
pub fn leave(app: &AppHandle, then: impl FnOnce() + 'static) {
    hide(app);
    let wait = match platform::once_left(then) {
        Ok(wait) => wait,
        Err(error) => {
            log::error!("failed to wait for the launcher to hide: {error}");
            return;
        }
    };
    let asked = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(LEAVE_WAIT);
        let asked = asked.run_on_main_thread(move || {
            if platform::stop_leaving(wait) {
                log::error!(
                    "no app had the keyboard within {} ms after the launcher",
                    LEAVE_WAIT.as_millis()
                );
            }
        });
        if let Err(error) = asked {
            log::error!("failed to stop waiting for the launcher to hide: {error}");
        }
    });
}

/// Whether the launcher is showing the screen, or is about to.
pub fn shows(app: &AppHandle, screen: Screen) -> bool {
    is_visible().is_some_and(|visible| turns(app).shows(screen, visible))
}

/// Shows the launcher with the screen, or hides it when it is showing that
/// screen. Until it is ready, nothing is on the screen to hide, so it is shown. With the
/// clipboard history over it, that closes alone.
pub fn toggle(app: &AppHandle, screen: Screen) {
    let ready = readiness(app).is_ready();
    if !ready {
        show(app, screen);
        return;
    }
    if clipboard::over::close(app) == Was::Open {
        return;
    }
    if let Some(visible) = is_visible() {
        let asked = turns(app).toggle(screen, visible);
        act(app, asked);
        if asked != Do::Hide {
            refresh(app, screen);
        }
    }
}

/// Whether the launcher is showing the screen, or `None` when it is hidden. Called on
/// the main thread.
pub fn is_at(app: &AppHandle, screen: Screen) -> Option<bool> {
    (is_visible() == Some(true)).then(|| turns(app).is_at(screen))
}

/// Whether the launcher is showing, or `None` when that cannot be told, which is
/// recorded. Called on the main thread.
pub fn is_visible() -> Option<bool> {
    PANEL
        .is_visible()
        .inspect_err(|error| {
            log::error!("failed to read whether the launcher is showing: {error}");
        })
        .ok()
}

/// Whether the user sees the launcher with an input that what they copied can go into: that
/// of the items or of an extension, which the page is not turning from or to. Called on the
/// main thread.
pub fn rests_at_an_input(app: &AppHandle) -> bool {
    let ready = readiness(app).is_ready();
    let has_input = [Screen::Items, Screen::Extension];
    let rests = || has_input.iter().any(|screen| turns(app).rests_at(*screen));
    ready && is_visible() == Some(true) && rests()
}

/// A number for what the history is read for while the page stays where it is.
pub fn round_beside(app: &AppHandle) -> u64 {
    turns(app).round_beside()
}

/// The clipboard history shows over the launcher from now on. What an input method was
/// composing in the launcher is taken as typed, and a hotkey that was being chosen in it
/// is not any more: the launcher hears no more keys. Called on the main thread.
pub fn cover(app: &AppHandle) {
    hotkey::on_launcher_hidden(app);
    if let Err(error) = app.emit_to(WINDOW_LABEL, COVERED_EVENT, ()) {
        log::error!("failed to tell the webview the launcher is covered: {error}");
    }
    end_composition();
}

/// The clipboard history over the launcher closed alone: the launcher has the keyboard
/// again. macOS gives it to the launcher by itself as the history hides, but says nowhere
/// that it does while Hako is not in front. Called on the main thread.
pub fn uncover(app: &AppHandle) {
    if let Err(error) = PANEL.take_keyboard() {
        log::error!("failed to give the keyboard back to the launcher: {error}");
    }
    if let Err(error) = app.emit_to(WINDOW_LABEL, UNCOVERED_EVENT, ()) {
        log::error!("failed to tell the webview the launcher is not covered: {error}");
    }
}

/// Has the page take what an input method is composing in it as typed, while the
/// launcher has the keyboard. Called on the main thread.
pub fn end_composition() {
    if let Err(error) = PANEL.end_composition() {
        log::error!("failed to end what was being composed in the launcher: {error}");
    }
}

/// Pastes what is on the clipboard into the input of the launcher, as ⌘V does there.
/// WebKit reads the clipboard in Hako for it, as for ⌘V: it holds what Hako put there
/// just before, so no other app is asked for it. Called on the main thread.
pub fn paste() -> Result<(), String> {
    PANEL.paste()
}

/// Where the launcher is, or was when it hid. Called on the main thread.
pub fn frame() -> Result<Frame, String> {
    PANEL.frame()
}

/// Whether the user sees the launcher, or it cannot be told: while its page draws
/// out of sight, its panel is on the screen as well. Called on the main thread.
pub fn is_seen(app: &AppHandle) -> bool {
    readiness(app).is_ready() && is_visible().unwrap_or(true)
}

/// Whether the launcher is showing, or cannot be told. It waits for the main
/// thread, so it is called on another one (`system::on_main_thread`).
pub fn is_shown(app: &AppHandle) -> bool {
    system::on_main_thread(app, || PANEL.is_visible().unwrap_or(true)).unwrap_or(true)
}

/// Whether the keys pressed go to the launcher. Tauri's window for it never has the
/// keyboard, so it cannot be asked. Called on the main thread.
pub fn has_keyboard() -> bool {
    PANEL
        .has_keyboard()
        .inspect_err(|error| {
            log::error!("failed to read whether the launcher has the keyboard: {error}");
        })
        .unwrap_or(false)
}

/// Hides the launcher alone, for when another app is about to take the
/// keyboard, or has it.
pub fn hide_window(app: &AppHandle) {
    if let Err(error) = try_hide_window(app) {
        log::error!("failed to hide the launcher: {error}");
    }
}

/// Another app, or a window of Hako, was asked to the front, though not from the
/// launcher. It hides alone when it shows, and does not show any more when it was about
/// to, over that. One that is out of sight is left as it is.
pub fn give_way(app: &AppHandle) {
    let ready = readiness(app).hide();
    if !ready {
        return;
    }
    let way = turns(app).give_way(is_visible() != Some(false));
    match way {
        Way::Clear => {}
        Way::Hide => hide_window(app),
        Way::TurnBack(turn) => ask_to_turn(app, turn),
    }
}

/// Hands the keyboard back to the app that had it before the launcher was
/// shown, unless the launcher is showing again: for when the launcher was
/// hidden for an app that then did not take the keyboard, or for the switcher.
pub fn return_keyboard(app: &AppHandle) {
    let handle = app.clone();
    // On the main thread, which also shows the launcher, so that it cannot be
    // shown again between the look and the hiding.
    let asked = app.run_on_main_thread(move || {
        if is_visible() == Some(false)
            && let Err(error) = leave_the_front(&handle)
        {
            log::error!("failed to give the keyboard back: {error}");
        }
    });
    if let Err(error) = asked {
        log::error!("failed to give the keyboard back: {error}");
    }
}

/// The page has its first full list, sized the window to it and has the
/// icons of its rows: the launcher puts its panel, unseen, where it shows,
/// so that the page draws once. A page that says so again changes nothing.
/// `gave_up_after` is how many milliseconds the page waited for the icons, when
/// it stopped before each had loaded or failed.
#[tauri::command]
pub fn launcher_ready(app: AppHandle, gave_up_after: Option<u32>) {
    let started = readiness(&app).page_ready();
    if !started {
        return;
    }
    if let Some(waited) = gave_up_after {
        log::info!("the launcher's page stopped waiting for its icons after {waited} ms");
    }
    let state = app.state::<State>();
    log::info!(
        "the launcher's page is ready, {} ms after the start",
        state.started.elapsed().as_millis()
    );
    if let Err(error) = place(&app) {
        log::error!("failed to place the launcher: {error}");
    }
    if let Err(error) = PANEL.show_unseen() {
        log::error!("failed to show the launcher out of sight: {error}");
    }
    if let Err(error) = app.emit_to(WINDOW_LABEL, DRAW_EVENT, ()) {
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
    // PROBE: whether it shows, and the history over it for the first time.
    {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(1));
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                log::info!("PROBE the launcher shows: {:?}", is_visible());
                let _ = &handle;
            });
            let Some(wait) = std::env::var("HAKO_PROBE_OVER")
                .ok()
                .and_then(|wait| wait.parse().ok())
            else {
                return;
            };
            std::thread::sleep(Duration::from_secs(wait));
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                log::info!("PROBE asks for the history over the launcher");
                clipboard::over::open(&handle);
            });
        });
    }
    // PROBE: out of sight as it is nearly all the time.
    if std::env::var("HAKO_PROBE_HIDE").is_ok() {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                hide(&handle);
                log::info!("PROBE hid the launcher, seen: {:?}", is_visible());
            });
        });
    }
}

/// Hides the panel the page drew in out of sight, and shows the launcher
/// when it was asked to show meanwhile. Then the notice is made, which would have
/// kept the launcher waiting. Once: after the page drew, or after the wait for it
/// ran out, whichever comes first.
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
    if let Err(error) = PANEL.hide() {
        log::error!("failed to put the launcher out of sight: {error}");
    }
    if let Some(screen) = wanted {
        let asked = turns(app).show(screen, false);
        act(app, asked);
    }
    toast::make(app);
    clipboard::over::make_later(app);
}

/// Hides the launcher when the webview asks, which it does on Escape.
#[tauri::command]
pub fn hide_launcher(app: AppHandle) {
    hide(&app);
}

/// Makes the launcher `height` points tall, which the webview asks for when
/// the candidates under the input change, also while it is hidden. The top
/// edge stays where it is. The window is `below` points taller than that, and
/// clear there, for the actions that the page shows under the launcher.
#[tauri::command]
pub fn resize_launcher(app: AppHandle, height: f64, below: f64) {
    resize(&app, height, below);
    reached(&app, Step::Sized);
}

fn resize(app: &AppHandle, height: f64, below: f64) {
    if let Err(error) = PANEL.set_height(height, below) {
        log::error!("failed to resize the launcher: {error}");
        return;
    }
    redraw_shadow();
    if below > 0.0 {
        // The actions are part of the shape once the page has drawn them there.
        if let Err(error) = windows::once_drawn(&window(app), redraw_shadow) {
            log::error!("failed to wait for the page to draw: {error}");
        }
    }
}

/// Has macOS announce a text through assistive technology.
#[tauri::command]
pub fn announce(text: String) {
    if let Err(error) = platform::announce(&text) {
        log::error!("failed to announce a text: {error}");
    }
}

/// Whether the launcher is drawn in light or in dark: the appearance of the
/// Mac, which the launcher follows.
pub fn theme(app: &AppHandle) -> tauri::Result<Theme> {
    window(app).theme()
}

/// When the Mac changes between light and dark, the items are brought up to
/// date, as some icons are drawn otherwise in each.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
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

/// For a panel that shows, whose app macOS would tell assistive technology nothing of.
/// Taking Hako out of hiding would bring its other windows back too, which the user hid.
pub fn unhide(app: &AppHandle) {
    if !windows::is_any_open(app) {
        platform::unhide();
    }
}

fn try_show(app: &AppHandle) -> Result<(), String> {
    platform::stay();
    toast::stop(app);
    clipboard::over::close(app);
    // It comes back as tall as the page last made it: the page gets what it
    // shows ready, and sizes the window to it, while the launcher is hidden.
    place(app)?;
    unhide(app);
    PANEL.show()?;
    redraw_shadow();
    app.emit_to(WINDOW_LABEL, SHOWN_EVENT, ())
        .map_err(|error| error.to_string())
}

/// Puts the launcher where it shows: on the display under the cursor.
fn place(app: &AppHandle) -> Result<(), String> {
    let width = PANEL.width()?;
    let position = position(app, width).map_err(|error| error.to_string())?;
    match position {
        Some(point) => PANEL.place(point.x, point.y),
        None => Ok(()),
    }
}

fn readiness(app: &AppHandle) -> MutexGuard<'_, Readiness> {
    app.state::<State>()
        .inner()
        .readiness
        .lock()
        .expect("whether the launcher is ready is never poisoned")
}

fn progress(app: &AppHandle) -> MutexGuard<'_, Progress> {
    app.state::<State>()
        .inner()
        .progress
        .lock()
        .expect("how far the page has come is never poisoned")
}

fn turns(app: &AppHandle) -> MutexGuard<'_, Turns> {
    app.state::<State>()
        .inner()
        .turns
        .lock()
        .expect("the screen of the launcher is never poisoned")
}

fn try_hide(app: &AppHandle) -> Result<(), String> {
    try_hide_window(app)?;
    leave_the_front(app)
}

/// The launcher takes the keyboard without bringing Hako to the front, so
/// hiding it gives the keyboard back. But macOS brings Hako to the front when
/// the user opens it, from the Finder for one, and Hako would stay there with
/// nothing to show and the keyboard: hiding it makes macOS give both back to
/// the app that had them. With another window open, Hako stays in front, as
/// any app the user opened does. Hako stays hidden until the launcher shows
/// again.
fn leave_the_front(app: &AppHandle) -> Result<(), String> {
    if !platform::is_in_front() || windows::is_any_open(app) {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    app.hide().map_err(|error| error.to_string())?;
    Ok(())
}

/// Every way the launcher is hidden comes here, so the webview hears of each.
/// Hiding it takes its keyboard, which macOS tells of as when the user leaves
/// the launcher, so it can come here again: the webview then empties itself
/// twice, which changes nothing. The page turns back to the items, so that none
/// of the history is left in it, and the history over the launcher closes with it.
fn try_hide_window(app: &AppHandle) -> Result<(), String> {
    clipboard::over::close_with_the_launcher(app);
    PANEL.hide()?;
    hotkey::on_launcher_hidden(app);
    clipboard::take::stop(app);
    let back = turns(app).hide();
    if let Err(error) = app.emit_to(WINDOW_LABEL, HIDDEN_EVENT, ()) {
        log::error!("failed to tell the webview the launcher was hidden: {error}");
    }
    if let Some(turn) = back {
        ask_to_turn(app, turn);
    }
    uninstall::launcher_hidden(app);
    Ok(())
}

/// macOS keeps the shadow of the window's shape when it was last drawn, which
/// the glass leaves square at the corners, so it is drawn again whenever the
/// window shows or changes size.
fn redraw_shadow() {
    if let Err(error) = PANEL.redraw_shadow() {
        log::error!("failed to redraw the launcher's shadow: {error}");
    }
}

/// The window Tauri made for the launcher. It never shows: the launcher is in
/// its panel.
fn window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window(WINDOW_LABEL)
        .expect("tauri.conf.json declares the launcher window")
}

/// Where to put the launcher, `width` points wide, or `None` when no display is
/// connected.
fn position(app: &AppHandle, width: f64) -> tauri::Result<Option<Point>> {
    displays::place(app, |cursor, primary, displays| {
        placement::launcher_position(cursor, primary, displays, width)
    })
}
