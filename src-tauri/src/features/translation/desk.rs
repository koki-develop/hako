//! A text with its translation, and the page that shows them: one for the window to write in
//! and one for the card beside a selection. Here is what both do, and what their pages ask.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::languages::{Language, Targets};
use super::model;
use super::pad::{Begun, Pad, Sight};
use super::run::{self, News, Trouble};
use super::{card, screen};
use crate::base::{ai, copying, launcher};
use crate::support::{preferences, system};

pub struct Desk {
    pad: Mutex<Pad>,
    page: Mutex<Option<Channel<Told>>>,
    which: Which,
    /// The name that what the user translates into is kept under.
    targets: &'static str,
    /// Counts the times that the user went to sign in: the last one alone goes on.
    sign_ins: AtomicU64,
    /// Whether the page to sign in is open in the browser, as far as Hako knows.
    signs_in: AtomicBool,
}

/// How many threads are at a translation or wait for the user to sign in.
#[derive(Default)]
pub struct AtWork {
    threads: Mutex<usize>,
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

/// Which of them it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Window,
    Card,
}

impl Which {
    /// The one whose page asks.
    fn of(window: &WebviewWindow) -> Which {
        if card::is_its(window.label()) {
            Which::Card
        } else {
            Which::Window
        }
    }

    pub fn desk(self, app: &AppHandle) -> &Desk {
        let state = app.state::<screen::State>().inner();
        match self {
            Which::Window => &state.window,
            Which::Card => &state.card,
        }
    }
}

impl AtWork {
    pub fn is_any(&self) -> bool {
        *lock(&self.threads) > 0
    }

    /// Waits until nothing is at work any more.
    pub fn wait(&self) {
        let threads = lock(&self.threads);
        let waited = self.done.wait_while(threads, |threads| *threads > 0);
        drop(waited.unwrap_or_else(PoisonError::into_inner));
    }
}

impl Desk {
    pub fn new(which: Which, targets: &'static str, text: String) -> Desk {
        let kept = preferences::read::<Targets>(targets).unwrap_or_default();
        Desk {
            which,
            pad: Mutex::new(Pad::new(kept, text)),
            page: Mutex::default(),
            targets,
            sign_ins: AtomicU64::default(),
            signs_in: AtomicBool::default(),
        }
    }

    pub fn pad(&self) -> MutexGuard<'_, Pad> {
        lock(&self.pad)
    }

    /// The page is gone.
    pub fn leave(&self) {
        *lock(&self.page) = None;
        self.pad().close();
    }

    /// Whether it waits for a download, or for the user to sign in.
    fn waits_for_the_user(&self) -> bool {
        self.signs_in.load(Ordering::Relaxed) || self.pad().is_held_up()
    }

    /// Ends what is on its way.
    pub fn stop(&self) {
        self.sign_ins.fetch_add(1, Ordering::Relaxed);
        self.signs_in.store(false, Ordering::Relaxed);
        self.pad().stop();
    }

    /// Has the page show what there is now. With the pad still held, so that it hears of each
    /// change in turn.
    fn show(&self, pad: &Pad) {
        self.tell(Told::Sight(self.sight(pad)));
    }

    /// The window has ⌘Return, and the card has nothing but a button.
    fn sight(&self, pad: &Pad) -> Sight {
        let sight = pad.sight();
        let trouble = match self.which {
            Which::Window => sight.trouble,
            Which::Card => sight.trouble.map(Trouble::with_a_button),
        };
        Sight { trouble, ..sight }
    }

    fn tell(&self, told: Told) {
        if let Some(page) = &*lock(&self.page) {
            // The page is gone when it fails.
            let _ = page.send(told);
        }
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Does something that [`AtWork::wait`] waits for, in a thread of its own.
fn work(app: &AppHandle, work: impl FnOnce(&AppHandle) + Send + 'static) {
    *lock(&app.state::<screen::State>().at_work.threads) += 1;
    let app = app.clone();
    thread::spawn(move || {
        work(&app);
        let at_work = &app.state::<screen::State>().inner().at_work;
        *lock(&at_work.threads) -= 1;
        at_work.done.notify_all();
    });
}

/// Translates the text, in the place of what is on its way.
pub fn begin(app: &AppHandle, which: Which) {
    begin_if(app, which, Pad::begin);
}

/// Translates a text in the place of the one before.
pub fn translate_this(app: &AppHandle, which: Which, text: String) {
    begin_if(app, which, |pad| {
        pad.take(text);
        pad.begin()
    });
}

/// Whether what it does next takes the user elsewhere, or a while.
pub fn waits_for_the_user(app: &AppHandle, which: Which) -> bool {
    which.desk(app).waits_for_the_user()
}

/// Translates what `begun` gives, which changes the pad for it.
fn begin_if(app: &AppHandle, which: Which, begun: impl FnOnce(&mut Pad) -> Option<Begun>) {
    let desk = which.desk(app);
    let mut pad = desk.pad();
    let begun = begun(&mut pad);
    desk.show(&pad);
    drop(pad);
    changed(app, which);
    if let Some(begun) = begun {
        translate(app, which, begun);
    }
}

/// It translates now, or does not any more.
fn changed(app: &AppHandle, which: Which) {
    if which == Which::Card {
        card::translation_changed(app);
    }
}

fn translate(app: &AppHandle, which: Which, begun: Begun) {
    log::info!("translating a text");
    work(app, move |app| {
        let desk = which.desk(app);
        let asked = app.clone();
        let get = move |got: &dyn Fn(u64, u64)| ai::claude_code(&asked, got);
        let hear = |news: News| {
            let mut pad = desk.pad();
            let was_empty = pad.sight().shown.is_none();
            if !pad.hear(&begun, &news) {
                return;
            }
            match news {
                News::More(more) if !was_empty => desk.tell(Told::More(more)),
                _ => desk.show(&pad),
            }
        };
        let what = (begun.text.as_str(), begun.into, model::read());
        let ended = run::translate(&get, &begun.asking, what, &hear);
        let is_done = ended.is_ok();
        let mut pad = desk.pad();
        if pad.end(&begun, ended) {
            log::info!("translated a text: {is_done}");
            desk.show(&pad);
            let trouble = || {
                desk.sight(&pad)
                    .trouble
                    .map(|trouble| trouble.says.to_owned())
            };
            let told = pad
                .whole()
                .or_else(trouble)
                .filter(|_| which == Which::Card);
            drop(pad);
            changed(app, which);
            if which == Which::Card {
                card::waited(app);
            }
            if let Some(told) = told {
                // The card has no keyboard, and a screen reader goes by that.
                system::on_main_thread(app, move || launcher::announce(told));
            }
        }
    });
}

/// Opens the page to sign in to Claude in the browser, and translates once the user did.
fn sign_in(app: &AppHandle, which: Which) {
    let desk = which.desk(app);
    let this = desk.sign_ins.fetch_add(1, Ordering::Relaxed) + 1;
    desk.signs_in.store(true, Ordering::Relaxed);
    work(app, move |app| {
        let desk = which.desk(app);
        let asked = app.clone();
        let get = move |got: &dyn Fn(u64, u64)| ai::claude_code(&asked, got);
        let is_over = || desk.sign_ins.load(Ordering::Relaxed) != this;
        let is_signed_in = run::sign_in(&get, &is_over);
        log::info!("the user signed in to Claude to translate: {is_signed_in}");
        if !is_over() {
            desk.signs_in.store(false, Ordering::Relaxed);
        }
        if is_signed_in && desk.pad().is_signed_out() {
            if which == Which::Card {
                card::waited(app);
            }
            begin(app, which);
        }
    });
}

/// The page is there, and hears of what it shows from now on.
#[tauri::command]
pub fn follow_translation(app: AppHandle, window: WebviewWindow, told: Channel<Told>) -> Begin {
    let desk = Which::of(&window).desk(&app);
    let pad = desk.pad();
    *lock(&desk.page) = Some(told);
    Begin {
        text: pad.text().into(),
        sight: desk.sight(&pad),
    }
}

/// The user changed the text. Answers with what it is translated into.
#[tauri::command]
pub fn write_to_translate(app: AppHandle, text: String) -> Language {
    let mut pad = Which::Window.desk(&app).pad();
    pad.write(text);
    pad.target()
}

/// The user wants the text translated.
#[tauri::command]
pub fn translate_text(app: AppHandle, window: WebviewWindow) {
    begin(&app, Which::of(&window));
}

/// The user stops it. What came of it stays.
#[tauri::command]
pub fn stop_translating(app: AppHandle, window: WebviewWindow) {
    let desk = Which::of(&window).desk(&app);
    let mut pad = desk.pad();
    pad.stop();
    desk.show(&pad);
    drop(pad);
    changed(&app, Which::of(&window));
}

/// The user chose what to translate into.
#[tauri::command]
pub fn translate_into(app: AppHandle, window: WebviewWindow, language: Language) {
    let which = Which::of(&window);
    let targets = which.desk(&app).targets;
    begin_if(&app, which, |pad| {
        let begun = pad.choose(language);
        if let Err(error) = preferences::write(targets, &pad.targets()) {
            log::error!("failed to keep what is translated into: {error}");
        }
        begun
    });
}

/// The user pressed the button by what kept the text from being translated.
#[tauri::command]
pub fn go_on_translating(app: AppHandle, window: WebviewWindow) {
    let which = Which::of(&window);
    if which.desk(&app).pad().is_signed_out() {
        sign_in(&app, which);
    } else {
        begin(&app, which);
    }
}

/// Copies the translation, once all of it is there. Says whether it did.
#[tauri::command]
pub fn copy_translation(app: AppHandle, window: WebviewWindow) -> bool {
    let Some(text) = Which::of(&window).desk(&app).pad().whole() else {
        return false;
    };
    let copied = copying::copy(&app, &text);
    if !copied {
        log::error!("macOS did not take the translation that was copied");
    }
    copied
}
