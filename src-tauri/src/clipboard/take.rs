//! Taking something out of the history: it goes on the clipboard, and into the
//! app the user came from.

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::put::{self, Nothing, Put, Wanted};
use super::taking::{Taking, Ticket};
use super::{Clipboard, NEEDED, files, platform, screen};
use crate::system::on_main_thread;
use crate::{keyboard, launcher, permissions, usage};

/// How long a copy that was just made is waited for, before what Hako puts on the
/// clipboard takes its place.
const COPY_WAIT: Duration = Duration::from_secs(1);

/// How often Hako looks whether Enter is still down.
const KEY_WAIT: Duration = Duration::from_millis(5);

#[derive(Default)]
pub struct State {
    /// What follows the clipboard, once it does.
    pub(super) followed: OnceLock<Clipboard>,
    taking: Mutex<Taking>,
}

/// What the user does with something of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    Paste,
    PasteTextAlone,
    /// Leaves it on the clipboard alone.
    Copy,
}

impl How {
    fn pastes(self) -> bool {
        self != How::Copy
    }

    fn wanted(self) -> Wanted {
        match self {
            How::Paste | How::Copy => Wanted::All,
            How::PasteTextAlone => Wanted::TextAlone,
        }
    }
}

/// Why nothing is taken. The launcher stays as it is.
enum Stop {
    /// The user did something else meanwhile.
    Left,
    /// Hako may not press keys in other apps, which the user is asked for.
    NotAllowed,
    /// A window of Hako has the front, and keeps it once the launcher hides.
    NoApp,
    Nothing(Nothing),
    NotPut,
    Quitting,
}

impl From<Nothing> for Stop {
    fn from(nothing: Nothing) -> Stop {
        Stop::Nothing(nothing)
    }
}

/// The user takes a clip. It answers once that is done, or once nothing comes of
/// it.
#[tauri::command]
pub async fn take_clip(app: AppHandle, id: i64, how: How) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || take(&app, id, how))
        .await
        .map_err(|error| format!("nothing could be taken out of the history: {error}"))
}

/// The user did something else in the page.
#[tauri::command]
pub fn stop_taking(app: AppHandle) {
    stop(&app);
}

pub fn stop(app: &AppHandle) {
    taking(app).stop();
}

fn take(app: &AppHandle, id: i64, how: How) {
    let Some(ticket) = taking(app).begin() else {
        return;
    };
    let taken = try_take(app, id, how, ticket);
    // It is over, unless it was already.
    taking(app).claim(ticket);
    match taken {
        Ok(()) | Err(Stop::Left | Stop::Quitting) => {}
        Err(Stop::Nothing(Nothing::HasNoStyles)) => {}
        Err(Stop::NotAllowed) => log::info!("nothing is pasted without the permission"),
        Err(Stop::NoApp) => log::info!("nothing is pasted, as a window of Hako is in front"),
        Err(Stop::Nothing(Nothing::Gone)) => log::info!("what was to be taken is gone"),
        Err(Stop::Nothing(Nothing::FileGone)) => {
            log::info!("nothing is taken, as a file of it is gone or its disk does not answer");
        }
        Err(Stop::Nothing(Nothing::Failed(error))) => {
            log::error!("failed to read what was to be taken: {error}");
        }
        Err(Stop::NotPut) => log::error!("macOS did not take what goes on the clipboard"),
    }
}

/// Everything that can take long is done while the launcher still shows, so that
/// the user can leave it.
fn try_take(app: &AppHandle, id: i64, how: How, ticket: Ticket) -> Result<(), Stop> {
    if how.pastes() {
        let handle = app.clone();
        on_main_thread(app, move || check_paste(&handle)).ok_or(Stop::Quitting)??;
    }

    let state = app.state::<screen::State>();
    let history = state.history.get().ok_or(Stop::Nothing(Nothing::Gone))?;
    let put = put::read(history, id, how.wanted(), files::find)?;
    // The app that gets the keyboard would take the rest of a long press for its
    // own.
    while keyboard::is_enter_down() {
        if !taking(app).is_wanted(ticket) {
            return Err(Stop::Left);
        }
        thread::sleep(KEY_WAIT);
    }
    // Last, as what was copied until here is lost once something takes its place.
    let handle = app.clone();
    let unread = on_main_thread(app, move || {
        let state = handle.state::<State>();
        state.followed.get().map(Clipboard::look)
    });
    if let Some(unread) = unread.ok_or(Stop::Quitting)? {
        unread.wait(COPY_WAIT);
    }

    let handle = app.clone();
    on_main_thread(app, move || put_and_leave(&handle, &put, how, ticket))
        .ok_or(Stop::Quitting)??;
    if let Err(error) = history.used(id, usage::now()) {
        let error = error.into_message();
        log::error!("failed to move what was taken to the top of the history: {error}");
    }
    Ok(())
}

fn put_and_leave(app: &AppHandle, put: &Put, how: How, ticket: Ticket) -> Result<(), Stop> {
    if !taking(app).claim(ticket) {
        return Err(Stop::Left);
    }
    // Again, as it may have taken seconds until here.
    if how.pastes() {
        check_paste(app)?;
    }
    let is_put = platform::put(put, |count| {
        if let Some(followed) = app.state::<State>().followed.get() {
            followed.put(count);
        }
    });
    if !is_put {
        return Err(Stop::NotPut);
    }
    if how.pastes() {
        launcher::leave(app, || match keyboard::press_paste() {
            Ok(()) => log::info!("pasted from the clipboard history"),
            Err(error) => log::error!("failed to paste: {error}"),
        });
    } else {
        launcher::hide(app);
        log::info!("copied from the clipboard history");
    }
    Ok(())
}

/// Whether what is pasted now reaches another app. Without the permission, its
/// window opens in the place of the launcher.
fn check_paste(app: &AppHandle) -> Result<(), Stop> {
    if !permissions::are_given(app, &NEEDED) {
        permissions::open(app, &NEEDED);
        return Err(Stop::NotAllowed);
    }
    if launcher::is_over_a_window(app) {
        return Err(Stop::NoApp);
    }
    Ok(())
}

fn taking(app: &AppHandle) -> MutexGuard<'_, Taking> {
    app.state::<State>()
        .inner()
        .taking
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}
