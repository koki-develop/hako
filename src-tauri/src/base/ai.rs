//! The features that work in Claude Code, on the Claude account of the user. All of them
//! are off until the user turns them on, once for all, in a window that says so. Nothing
//! in here knows of any of them. One more is added like this:
//!
//! - It is told of in `lib.rs`, with what it is at, how the next Hako has it go on and how it
//!   stops ([`Feature`]).
//! - It gets Claude Code from [`claude_code`] alone, right before it starts it. There is
//!   none while they are off.
//! - Its items in the launcher say that they are of one ([`crate::base::items::Item::of_ai`]),
//!   which has them lead to the window by themselves. What opens it otherwise looks whether
//!   they are on ([`is_on`]) and has the user asked ([`ask`]).

#[cfg(feature = "claude-code")]
pub mod ask;
#[cfg(feature = "claude-code")]
mod claude_code;
mod handing_on;
#[cfg(feature = "claude-code")]
mod sign_in;
mod switch;
#[cfg(feature = "claude-code")]
pub mod words;

use std::fs::File;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

use crate::base::{hotkey, items, windows};
use crate::support::{handover::Features, preferences};
use switch::Switch;
#[cfg(feature = "claude-code")]
pub use switch::{Got, No};

/// The label `tauri.conf.json` gives the window that asks.
const LABEL: &str = "ai";

/// Whether the user turned them on. Nothing while they never did.
const ON: &str = "aiFeatures";

/// A feature that works in Claude Code.
pub trait Feature: Send + Sync {
    /// What it is called in what the next Hako is given, which stays so for good.
    fn name(&self) -> &'static str;

    /// What the user is told before they turn it off while it is at work, in a sentence.
    /// Nothing while it is not.
    fn at_work(&self, app: &AppHandle) -> Option<&'static str>;

    /// Who of it is at work then, as the user is shown them before Hako quits.
    fn who_is_at_work(&self, app: &AppHandle) -> Vec<AtWork>;

    /// Whether it is at something that the next Hako could not go on with, which holds up an
    /// update.
    fn is_busy(&self, app: &AppHandle) -> bool;

    /// Has `give` give all that it has running to the next Hako, which takes the place of
    /// this one, and holds it until `give` is done. After that nothing of it is touched here.
    /// When it fails, all goes on here. `give` is called once, also with nothing to give, and
    /// what it says is the answer: without that, this Hako would end and the next one too.
    ///
    /// Only one feature can have pipes, which are the Bots.
    ///
    /// The features after this one hand on theirs in `give`, and may ask the main thread for
    /// something. So only the last one may hold what the main thread can wait for.
    fn hand_on(&self, app: &AppHandle, give: Give) -> Handed;

    /// They are off: ends all that it has running, and comes back once nothing of it
    /// does. What the user made with it stays, and none of it counts as gone wrong. Not
    /// called on the main thread.
    fn stop(&self, app: &AppHandle);
}

/// One that is at work, as the user knows it.
#[derive(Clone, Serialize)]
pub struct AtWork {
    pub name: String,
    /// The number of its picture.
    pub mark: usize,
}

/// The input and the output of what a feature has running.
pub type Pipes<'a> = Option<[&'a File; 2]>;

/// Whether the next Hako has all of it, or why not.
pub type Handed = Result<(), String>;

/// Gives the next Hako what a feature knows, and the pipes.
pub type Give<'a> = &'a mut dyn FnMut(Value, Pipes) -> Handed;

/// What is done later, such as what the user was about to do as they were asked, which is not
/// on the main thread.
type Next = Box<dyn FnOnce(&AppHandle) + Send>;

pub struct State {
    features: Vec<Box<dyn Feature>>,
    switch: Arc<Switch>,
    /// Held while they are turned on or off, and until all of them stopped.
    turning: Mutex<()>,
    next: Mutex<Option<Next>>,
    /// What waits for the window to close.
    after: Mutex<Option<Next>>,
}

impl State {
    /// With each feature there is.
    pub fn new(features: Vec<Box<dyn Feature>>) -> State {
        State {
            features,
            switch: Arc::new(Switch::new(|| {
                preferences::read::<bool>(ON).unwrap_or_default()
            })),
            turning: Mutex::default(),
            next: Mutex::default(),
            after: Mutex::default(),
        }
    }
}

/// Whether the user turned them on. None when this Hako has no such feature.
pub fn chosen(app: &AppHandle) -> Option<bool> {
    let state = app.state::<State>();
    (!state.features.is_empty()).then(|| state.switch.is_on())
}

pub fn is_on(app: &AppHandle) -> bool {
    chosen(app) == Some(true)
}

/// All that are at work.
pub fn who_is_at_work(app: &AppHandle) -> Vec<AtWork> {
    let state = app.state::<State>();
    let features = state.features.iter();
    features
        .flat_map(|feature| feature.who_is_at_work(app))
        .collect()
}

/// Hands on what works in them ([`Feature::hand_on`]), all at once: has `give` give the next
/// Hako what each of them has, by its name.
pub fn hand_on(app: &AppHandle, give: &mut dyn FnMut(Features, Pipes) -> Handed) -> Handed {
    let state = app.state::<State>();
    // They are not turned off while they change hands.
    let _turning = lock(&state.turning);
    let each = state.features.iter().map(|feature| -> handing_on::Each {
        let hand_on = |give: Give| feature.hand_on(app, give);
        (feature.name(), Box::new(hand_on))
    });
    handing_on::all(&each.collect::<Vec<_>>(), give)
}

/// Whether one of them is at something that the next Hako could not go on with.
pub fn is_any_busy(app: &AppHandle) -> bool {
    let state = app.state::<State>();
    state.features.iter().any(|feature| feature.is_busy(app))
}

/// The Claude Code to work in. The first time it is a download, of which `got` is told how
/// much is there, and how much there will be. So it is not for the main thread.
#[cfg(feature = "claude-code")]
pub fn claude_code(app: &AppHandle, got: &dyn Fn(u64, u64)) -> Result<Got, No> {
    app.state::<State>().switch.get(|goes_on| {
        let data = app.path().app_data_dir();
        let data = data.map_err(|error| format!("could not find Hako's data folder: {error}"))?;
        claude_code::executable(&data, got, goes_on)
    })
}

/// Asks the user whether to turn them on, and does `next` once they did. Only what they
/// were about to do last counts, and nothing when they do not. On the main thread.
pub fn ask(app: &AppHandle, next: impl FnOnce(&AppHandle) + Send + 'static) {
    *lock(&app.state::<State>().next) = Some(Box::new(next));
    if windows::open(app, LABEL) {
        windows::hide_buttons(app, LABEL);
    }
}

/// Does `then` once the window that asks is gone, which is now when there is none: for what
/// is about the app that the user came from. On the main thread.
#[cfg(feature = "claude-code")]
pub fn once_closed(app: &AppHandle, then: impl FnOnce(&AppHandle) + Send + 'static) {
    if app.get_webview_window(LABEL).is_some() {
        *lock(&app.state::<State>().after) = Some(Box::new(then));
    } else {
        then(app);
    }
}

/// The window closed, and with it what the user was about to do.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == LABEL && matches!(event, WindowEvent::Destroyed) {
        let state = window.state::<State>();
        *lock(&state.next) = None;
        let after = lock(&state.after).take();
        if let Some(after) = after {
            after(window.app_handle());
        }
    }
}

/// The user wants them on, and is to say so in the window.
#[tauri::command]
pub fn ask_for_ai(app: AppHandle) {
    ask(&app, |_| {});
}

/// The user agreed: they are on, what they were about to do goes on, and the window closes.
#[tauri::command]
pub async fn turn_ai_on(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<State>();
        {
            let _turning = lock(&state.turning);
            turn(&app, &state, true)?;
        }
        let next = lock(&state.next).take();
        // Before the window closes, so that there is one all the while and Hako stays in the
        // Dock.
        if let Some(next) = next {
            next(&app);
        }
        close(&window);
        Ok(())
    })
    .await
    .map_err(|error| format!("they could not be turned on: {error}"))?
}

/// The user does not want them.
#[tauri::command]
pub fn leave_ai(window: WebviewWindow) {
    close(&window);
}

fn close(window: &WebviewWindow) {
    if let Err(error) = window.close() {
        log::error!("failed to close the window of {LABEL}: {error}");
    }
}

/// Turns them off, and answers before all of them stopped. Where one is at work and
/// `may_stop` does not say that the user wants it stopped, they stay on, and this answers
/// with what the user is to be told.
#[tauri::command]
pub async fn turn_ai_off(app: AppHandle, may_stop: bool) -> Result<Option<&'static str>, String> {
    let (tell, told) = mpsc::channel();
    thread::spawn(move || {
        let state = app.state::<State>();
        let _turning = lock(&state.turning);
        let mut features = state.features.iter();
        if !may_stop && let Some(says) = features.find_map(|feature| feature.at_work(&app)) {
            let _ = tell.send(Ok(Some(says)));
            return;
        }
        let turned = turn(&app, &state, false);
        let is_off = turned.is_ok();
        let _ = tell.send(turned.map(|()| None));
        if is_off {
            for feature in &state.features {
                feature.stop(&app);
            }
            log::info!("nothing of the AI features runs any more");
        }
    });
    tauri::async_runtime::spawn_blocking(move || told.recv())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?
}

/// Has them be on or off from now on.
fn turn(app: &AppHandle, state: &State, on: bool) -> Result<(), String> {
    state
        .switch
        .turn(|| preferences::write(ON, &on))
        .inspect_err(|error| log::error!("failed to turn the AI features on or off: {error}"))?;
    log::info!("turned the AI features on: {on}");
    items::changed(app);
    hotkey::ai_turned(app);
    Ok(())
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}
