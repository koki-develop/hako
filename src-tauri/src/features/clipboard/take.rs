//! Taking something out of the clipboard history, in the launcher or over it. What is
//! taken out of the history over the launcher goes into the input of the launcher.

use std::sync::Arc;

use serde::Deserialize;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::history::History;
use super::put::{self, Nothing, Wanted};
use super::{NEEDED, files, over, screen};
use crate::base::permissions::Permission;
use crate::base::taking::{self, Taken};
use crate::base::{launcher, toast};
use crate::support::clipboard::Put;
use crate::support::usage;

const NAME: &str = "something of the clipboard history";

/// What the user does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    Paste,
    PasteTextAlone,
    /// Leaves it on the clipboard alone.
    Copy,
}

impl How {
    fn wanted(self) -> Wanted {
        match self {
            How::Paste | How::Copy => Wanted::All,
            How::PasteTextAlone => Wanted::TextAlone,
        }
    }
}

impl From<How> for taking::How {
    fn from(how: How) -> taking::How {
        match how {
            How::Paste | How::PasteTextAlone => taking::How::Paste,
            How::Copy => taking::How::Copy,
        }
    }
}

/// One of the history, by its number.
struct Clip {
    id: i64,
    wanted: Wanted,
    /// The time the history is over the launcher for, when it was asked for there: it goes
    /// into the input of the launcher, and only the history closes.
    over: Option<u64>,
    /// There once it was read.
    history: Option<Arc<History>>,
}

impl Taken for Clip {
    fn name(&self) -> &'static str {
        NAME
    }

    fn needed(&self) -> &'static [Permission] {
        &NEEDED
    }

    /// The history asks as it opens (`screen::toggle`).
    fn was_asked_for(&self) -> bool {
        true
    }

    fn read(&mut self, app: &AppHandle) -> Option<Put> {
        self.history = app.state::<screen::State>().view.history();
        let history = self.history.as_ref().ok_or(Nothing::Gone);
        history
            .and_then(|history| put::read(history, self.id, self.wanted, files::find))
            .inspect_err(record)
            .ok()
    }

    /// The history over the launcher can have closed, and what it was asked for goes
    /// nowhere.
    fn has_a_place(&self, app: &AppHandle) -> bool {
        self.over.is_none() || over::covers(app) == self.over
    }

    fn new_text(&self) -> Option<&str> {
        None
    }

    fn leave(&self, app: &AppHandle, put: &Put, pastes: bool) {
        if self.over.is_none() {
            taking::leave_for_the_app(app, NAME, pastes);
            return;
        }
        over::close(app);
        if pastes {
            paste_into_the_launcher(put);
        } else {
            launcher::announce("コピーしました".to_owned());
            toast::copied(app);
            log::info!("copied {NAME}");
        }
    }

    /// It is the one used last.
    fn done(&self, _app: &AppHandle) {
        if let Some(history) = &self.history
            && let Err(error) = history.used(self.id, usage::now())
        {
            let error = error.into_message();
            log::error!("failed to move what was taken to the top of the history: {error}");
        }
    }
}

fn record(nothing: &Nothing) {
    match nothing {
        Nothing::HasNoStyles => {}
        Nothing::Gone => log::info!("what was to be taken is gone"),
        Nothing::FileGone => {
            log::info!("nothing is taken, as a file of it is gone or its disk does not answer");
        }
        Nothing::Failed(error) => log::error!("failed to read what was to be taken: {error}"),
    }
}

/// The user takes a clip, in the window of the page that asks. It answers once that is
/// done, or once nothing comes of it. Over the launcher, a text is not pasted without
/// its styles: the input takes none.
#[tauri::command]
pub async fn take_clip(
    app: AppHandle,
    window: WebviewWindow,
    id: i64,
    how: How,
) -> Result<(), String> {
    let over = (window.label() == over::WINDOW_LABEL).then(|| over::covers(&app));
    if over == Some(None) || over.is_some() && how == How::PasteTextAlone {
        return Ok(());
    }
    let clip = Clip {
        id,
        wanted: how.wanted(),
        over: over.flatten(),
        history: None,
    };
    taking::take(app, clip, how.into()).await
}

/// Pastes a text into the input of the launcher, which has the keyboard again. Hako
/// itself reads what is on the clipboard here: the text it has just put there. It asks at
/// once, as WebKit lets a page read only what was on the clipboard when it was asked to
/// paste. Anything else stays on the clipboard alone.
fn paste_into_the_launcher(put: &Put) {
    if !put.is_text() {
        log::info!("copied {NAME}, which the launcher's input takes nothing of");
        return;
    }
    match launcher::paste() {
        Ok(()) => log::info!("asked the launcher to paste {NAME}"),
        Err(error) => log::error!("failed to paste {NAME} into the launcher: {error}"),
    }
}
