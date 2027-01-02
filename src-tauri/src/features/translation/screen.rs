//! The translation as Hako has it: one of its AI features, with the window to write in, which
//! this opens, and the card (`card.rs`). What their pages ask is in `desk.rs`.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Window, WindowEvent};

use super::card;
use super::desk::{AtWork, Desk, Which};
use crate::base::windows::{Frame, Stood};
use crate::base::{ai, windows};
use crate::support::{handover, preferences, system};

/// The label `tauri.conf.json` gives the window.
const LABEL: &str = "translation";

/// What it is called in what the next Hako is given ([`ai::Feature::name`]).
const NAME: &str = "translation";

/// The names of what is kept of the user: what they translate into in the window, and where
/// that was last.
const TARGETS: &str = "translationWindowTargets";
const FRAME: &str = "translationWindowFrame";

pub struct State {
    pub window: Desk,
    pub card: Desk,
    pub cards: card::State,
    pub at_work: AtWork,
    /// Where the window of the Hako before stood, until it is there again.
    reopens: Mutex<Option<Stood>>,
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
        State {
            window: Desk::new(Which::Window, TARGETS, text),
            card: Desk::new(Which::Card, card::TARGETS, String::new()),
            cards: card::State::default(),
            at_work: AtWork::default(),
            reopens: Mutex::new(window),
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

    fn who_is_at_work(&self, _app: &AppHandle) -> Vec<ai::AtWork> {
        Vec::new()
    }

    fn is_busy(&self, app: &AppHandle) -> bool {
        app.state::<State>().at_work.is_any() || card::is_up(app)
    }

    fn hand_on(&self, app: &AppHandle, give: ai::Give) -> ai::Handed {
        let handle = app.clone();
        let window = system::on_main_thread(app, move || windows::stands(&handle, LABEL));
        let state = app.state::<State>();
        let given = Given {
            text: state.window.pad().text().into(),
            window: window.flatten(),
        };
        let given = serde_json::to_value(given).map_err(|error| error.to_string())?;
        give(given, None)?;
        // The next Hako has the text, and the user translates it there.
        state.window.pad().stop();
        state.card.pad().stop();
        Ok(())
    }

    fn stop(&self, app: &AppHandle) {
        if let Some(window) = app.get_webview_window(LABEL)
            && let Err(error) = window.close()
        {
            log::error!("failed to close the window to translate in: {error}");
        }
        let handle = app.clone();
        system::on_main_thread(app, move || card::turn_off(&handle));
        let state = app.state::<State>();
        state.window.stop();
        state.card.stop();
        state.at_work.wait();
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
    let stood = app
        .state::<State>()
        .reopens
        .lock()
        .ok()
        .and_then(|mut stood| stood.take());
    if let Some(stood) = stood.filter(|_| ai::is_on(app)) {
        windows::reopen(app, LABEL, &stood);
    }
}

/// Hako quits.
pub fn end(app: &AppHandle) {
    keep_frame(app);
    let state = app.state::<State>();
    state.window.pad().stop();
    state.card.pad().stop();
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != LABEL {
        return;
    }
    let app = window.app_handle();
    match event {
        WindowEvent::CloseRequested { .. } => keep_frame(app),
        WindowEvent::Destroyed => app.state::<State>().window.leave(),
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
