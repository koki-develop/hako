//! The window to translate in: opens it, and has its page show what comes of what the user
//! wrote (`pad.rs`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Window, WindowEvent};

use super::languages::{Language, Targets};
use super::model;
use super::pad::{Begun, Pad, Sight};
use super::run::{self, News};
use crate::base::ai::AtWork;
use crate::base::windows::{Frame, Stood};
use crate::base::{ai, copying, windows};
use crate::support::{handover, preferences, system};

/// The label `tauri.conf.json` gives the window.
const LABEL: &str = "translation";

/// What it is called in what the next Hako is given ([`ai::Feature::name`]).
const NAME: &str = "translation";

/// The names of what is kept of the user: what they translate into in the window, and where
/// that was last.
const TARGETS: &str = "translationWindowTargets";
const FRAME: &str = "translationWindowFrame";

#[derive(Default)]
pub struct State {
    pad: Mutex<Pad>,
    page: Mutex<Option<Channel<Told>>>,
    /// Where the window of the Hako before stood, until it is there again.
    reopens: Mutex<Option<Stood>>,
    /// Counts the times that the user went to sign in: the last one alone goes on.
    sign_ins: AtomicU64,
    /// How many threads are at a translation or wait for the user to sign in.
    at_work: Mutex<usize>,
    done: Condvar,
}

/// What the page hears after what it began with.
#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Told {
    Sight(Sight),
    /// More of the translation that is shown.
    More(String),
}

/// What the page begins with.
#[derive(Serialize)]
pub struct Begin {
    text: String,
    sight: Sight,
}

/// What the next Hako gets. Every later one has to read it, so it is only added to, with a
/// default for each new field.
#[derive(Deserialize, Serialize)]
struct Given {
    text: String,
    /// The window, while it is open.
    window: Option<Stood>,
}

impl State {
    /// With what the Hako before gave, of which this takes what is of the translation.
    pub fn new(taken: Option<&mut handover::Taken>) -> State {
        let given = taken.and_then(|taken| taken.features.remove(NAME));
        let given = given.and_then(|given| {
            serde_json::from_value::<Given>(given)
                .inspect_err(|error| log::error!("cannot take over the translation: {error}"))
                .ok()
        });
        let (text, window) = given.map_or_else(Default::default, |is| (is.text, is.window));
        let targets = preferences::read::<Targets>(TARGETS).unwrap_or_default();
        State {
            pad: Mutex::new(Pad::new(targets, text)),
            reopens: Mutex::new(window),
            ..State::default()
        }
    }
}

/// The translation, as one of the AI features.
pub struct Feature;

impl ai::Feature for Feature {
    fn name(&self) -> &'static str {
        NAME
    }

    /// It is over within seconds, so nobody is asked.
    fn at_work(&self, _app: &AppHandle) -> Option<&'static str> {
        None
    }

    fn who_is_at_work(&self, _app: &AppHandle) -> Vec<AtWork> {
        Vec::new()
    }

    fn is_busy(&self, app: &AppHandle) -> bool {
        *lock(&app.state::<State>().at_work) > 0
    }

    fn hand_on(&self, app: &AppHandle, give: ai::Give) -> ai::Handed {
        let handle = app.clone();
        let window = system::on_main_thread(app, move || windows::stands(&handle, LABEL));
        let state = app.state::<State>();
        let given = Given {
            text: lock(&state.pad).text().into(),
            window: window.flatten(),
        };
        let given = serde_json::to_value(given).map_err(|error| error.to_string())?;
        give(given, None)?;
        // The next Hako has the text, and the user translates it there.
        lock(&state.pad).stop();
        Ok(())
    }

    fn stop(&self, app: &AppHandle) {
        if let Some(window) = app.get_webview_window(LABEL)
            && let Err(error) = window.close()
        {
            log::error!("failed to close the window to translate in: {error}");
        }
        let state = app.state::<State>();
        state.sign_ins.fetch_add(1, Ordering::Relaxed);
        lock(&state.pad).stop();
        let at_work = lock(&state.at_work);
        let waited = state.done.wait_while(at_work, |at_work| *at_work > 0);
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }
}

/// Opens the window where it was last, or brings it forward. It opens once the user turned
/// the AI features on.
pub fn open(app: &AppHandle) {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        if ai::is_on(&handle) {
            windows::open_at(&handle, LABEL, preferences::read::<Frame>(FRAME));
        } else {
            ai::ask(&handle, open);
        }
    });
    if let Err(error) = asked {
        log::error!("failed to open the window to translate in: {error}");
    }
}

/// Hako started. Opens the window again that was open in the Hako before. On the main thread.
pub fn start(app: &AppHandle) {
    let stood = lock(&app.state::<State>().reopens).take();
    if let Some(stood) = stood.filter(|_| ai::is_on(app)) {
        windows::reopen(app, LABEL, &stood);
    }
}

/// Hako quits.
pub fn end(app: &AppHandle) {
    keep_frame(app);
    lock(&app.state::<State>().pad).stop();
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != LABEL {
        return;
    }
    let app = window.app_handle();
    match event {
        WindowEvent::CloseRequested { .. } => keep_frame(app),
        WindowEvent::Destroyed => {
            let state = app.state::<State>();
            *lock(&state.page) = None;
            lock(&state.pad).close();
        }
        _ => {}
    }
}

fn keep_frame(app: &AppHandle) {
    let stood = windows::stands(app, LABEL);
    if let Some(frame) = stood.and_then(|stood| stood.frame)
        && let Err(error) = preferences::write(FRAME, &frame)
    {
        log::error!("failed to keep where the window to translate in was: {error}");
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Has the page show what there is now. With the pad still held, so that it hears of each
/// change in turn.
fn show(state: &State, pad: &Pad) {
    tell(state, Told::Sight(pad.sight()));
}

fn tell(state: &State, told: Told) {
    if let Some(page) = &*lock(&state.page) {
        // The page is gone when it fails.
        let _ = page.send(told);
    }
}

/// Does something that [`Feature::stop`] waits for, in a thread of its own.
fn work(app: &AppHandle, work: impl FnOnce(&AppHandle) + Send + 'static) {
    *lock(&app.state::<State>().at_work) += 1;
    let app = app.clone();
    thread::spawn(move || {
        work(&app);
        let state = app.state::<State>();
        *lock(&state.at_work) -= 1;
        state.done.notify_all();
    });
}

fn translate(app: &AppHandle, begun: Begun) {
    log::info!("translating a text");
    work(app, move |app| {
        let state = app.state::<State>();
        let asked = app.clone();
        let get = move |got: &dyn Fn(u64, u64)| ai::claude_code(&asked, got);
        let hear = |news: News| {
            let mut pad = lock(&state.pad);
            let was_empty = pad.sight().shown.is_none();
            if !pad.hear(&begun, &news) {
                return;
            }
            match news {
                News::More(more) if !was_empty => tell(&state, Told::More(more)),
                _ => show(&state, &pad),
            }
        };
        let what = (begun.text.as_str(), begun.into, model::read());
        let ended = run::translate(&get, &begun.asking, what, &hear);
        let is_done = ended.is_ok();
        let mut pad = lock(&state.pad);
        if pad.end(&begun, ended) {
            log::info!("translated a text: {is_done}");
            show(&state, &pad);
        }
    });
}

/// The page is there, and hears of what it shows from now on.
#[tauri::command]
pub fn follow_translation(app: AppHandle, told: Channel<Told>) -> Begin {
    let state = app.state::<State>();
    let pad = lock(&state.pad);
    *lock(&state.page) = Some(told);
    Begin {
        text: pad.text().into(),
        sight: pad.sight(),
    }
}

/// The user changed the text. Answers with what it is translated into.
#[tauri::command]
pub fn write_to_translate(app: AppHandle, text: String) -> Language {
    let state = app.state::<State>();
    let mut pad = lock(&state.pad);
    pad.write(text);
    pad.target()
}

/// The user wants the text translated.
#[tauri::command]
pub fn translate_text(app: AppHandle) {
    let state = app.state::<State>();
    let mut pad = lock(&state.pad);
    let begun = pad.begin();
    show(&state, &pad);
    drop(pad);
    if let Some(begun) = begun {
        translate(&app, begun);
    }
}

/// The user stops it. What came of it stays.
#[tauri::command]
pub fn stop_translating(app: AppHandle) {
    let state = app.state::<State>();
    let mut pad = lock(&state.pad);
    pad.stop();
    show(&state, &pad);
}

/// The user chose what to translate into.
#[tauri::command]
pub fn translate_into(app: AppHandle, language: Language) {
    let state = app.state::<State>();
    let mut pad = lock(&state.pad);
    let begun = pad.choose(language);
    if let Err(error) = preferences::write(TARGETS, &pad.targets()) {
        log::error!("failed to keep what is translated into: {error}");
    }
    show(&state, &pad);
    drop(pad);
    if let Some(begun) = begun {
        translate(&app, begun);
    }
}

/// The user pressed the button by what kept the text from being translated.
#[tauri::command]
pub fn go_on_translating(app: AppHandle) {
    if lock(&app.state::<State>().pad).is_signed_out() {
        sign_in(&app);
    } else {
        translate_text(app);
    }
}

/// Opens the page to sign in to Claude in the browser, and translates once the user did.
fn sign_in(app: &AppHandle) {
    let sign_ins = &app.state::<State>().sign_ins;
    let this = sign_ins.fetch_add(1, Ordering::Relaxed) + 1;
    work(app, move |app| {
        let state = app.state::<State>();
        let asked = app.clone();
        let get = move |got: &dyn Fn(u64, u64)| ai::claude_code(&asked, got);
        let is_over = || state.sign_ins.load(Ordering::Relaxed) != this;
        let is_signed_in = run::sign_in(&get, &is_over);
        log::info!("the user signed in to Claude to translate: {is_signed_in}");
        let mut pad = lock(&state.pad);
        if !is_signed_in || !pad.is_signed_out() {
            return;
        }
        let begun = pad.begin();
        show(&state, &pad);
        drop(pad);
        if let Some(begun) = begun {
            translate(app, begun);
        }
    });
}

/// Copies the translation, once all of it is there. Says whether it did.
#[tauri::command]
pub fn copy_translation(app: AppHandle) -> bool {
    let Some(text) = lock(&app.state::<State>().pad).whole() else {
        return false;
    };
    let copied = copying::copy(&app, &text);
    if !copied {
        log::error!("macOS did not take the translation that was copied");
    }
    copied
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// What a Hako that was released gives stays readable, so a change here is only to add.
    #[test]
    fn reads_what_every_hako_before_gives() {
        let frame = json!({ "x": 1.0, "y": 2.0, "width": 820.0, "height": 400.0 });
        for window in [json!({ "frame": frame, "among": "inFront" }), json!(null)] {
            let given = json!({ "text": "あ", "window": window });
            let read: Given = serde_json::from_value(given.clone()).unwrap();
            assert_eq!(serde_json::to_value(read).unwrap(), given);
        }
    }
}
