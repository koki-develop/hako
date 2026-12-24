//! Taking something from the launcher, out of the history or the answer to a
//! calculation: it goes on the clipboard, and into the app the user came from. What is
//! taken out of the history over the launcher goes into the input of the launcher.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::message::Content;
use super::put::{self, Nothing, Put, Wanted};
use super::taking::{Taking, Ticket};
use super::{Clipboard, NEEDED, files, over, platform, screen};
use crate::permissions::Permission;
use crate::system::on_main_thread;
use crate::{keyboard, launcher, permissions, toast, usage};

/// How long a copy that was just made is waited for, before what Hako puts on the
/// clipboard takes its place.
const COPY_WAIT: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct State {
    taking: Mutex<Taking>,
}

/// What the user takes.
enum What {
    /// Of the history, by its number.
    Clip(i64),
    /// To a calculation. What was typed or comes of it is never recorded.
    Answer(String),
}

impl What {
    /// What pasting it cannot do without. The history itself needs more.
    fn needed(&self) -> &'static [Permission] {
        match self {
            What::Clip(_) => &NEEDED,
            What::Answer(_) => &[Permission::ControlApps],
        }
    }

    fn name(&self) -> &'static str {
        match self {
            What::Clip(_) => "something of the clipboard history",
            What::Answer(_) => "an answer",
        }
    }
}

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

/// Where what is pasted goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Into {
    /// The app the user came from, which the launcher hides for.
    TheApp,
    /// The input of the launcher, under the history that was over it for `round`. Only
    /// the history closes.
    TheLauncher { round: u64 },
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
    let into = if window.label() == over::WINDOW_LABEL {
        match over::covers(&app) {
            Some(round) if how != How::PasteTextAlone => Into::TheLauncher { round },
            _ => return Ok(()),
        }
    } else {
        Into::TheApp
    };
    take_in_the_background(app, What::Clip(id), how, into).await
}

/// The user takes the answer the page shows: the text typed may have another by
/// now.
#[tauri::command]
pub async fn take_answer(app: AppHandle, answer: String, how: How) -> Result<(), String> {
    take_in_the_background(app, What::Answer(answer), how, Into::TheApp).await
}

async fn take_in_the_background(
    app: AppHandle,
    what: What,
    how: How,
    into: Into,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || take(&app, what, how, into))
        .await
        .map_err(|error| format!("nothing could be taken: {error}"))
}

/// The user did something else in the page.
#[tauri::command]
pub fn stop_taking(app: AppHandle) {
    stop(&app);
}

pub fn stop(app: &AppHandle) {
    taking(app).stop();
}

fn take(app: &AppHandle, what: What, how: How, into: Into) {
    let Some(ticket) = taking(app).begin() else {
        return;
    };
    let taken = try_take(app, what, how, into, ticket);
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
fn try_take(app: &AppHandle, what: What, how: How, into: Into, ticket: Ticket) -> Result<(), Stop> {
    let needed = how.pastes().then(|| what.needed());
    if let Some(needed) = needed {
        // The history asks as it opens (`screen::toggle`), and an answer comes
        // without it.
        if matches!(what, What::Answer(_)) {
            permissions::look(needed);
            if !taking(app).is_wanted(ticket) {
                return Err(Stop::Left);
            }
        }
        let handle = app.clone();
        on_main_thread(app, move || check_paste(&handle, needed, into)).ok_or(Stop::Quitting)??;
    }

    let name = what.name();
    let (put, clip, answer) = match what {
        What::Clip(id) => {
            let history = app.state::<screen::State>().view.history();
            let history = history.ok_or(Stop::Nothing(Nothing::Gone))?;
            let put = put::read(&history, id, how.wanted(), files::find)?;
            (put, Some((history, id)), None)
        }
        What::Answer(answer) => {
            let put = Put::Contents(vec![Content::text(&answer)]);
            (put, None, Some(answer))
        }
    };
    // What gets the keyboard would take the rest of a long press for its own, the
    // launcher as much as an app.
    if !keyboard::wait_for_enter_to_be_up(|| taking(app).is_wanted(ticket)) {
        return Err(Stop::Left);
    }
    // Last, as what was copied until here is lost once something takes its place.
    let handle = app.clone();
    let unread = on_main_thread(app, move || {
        let clipboard = &handle.state::<screen::State>().clipboard;
        clipboard.get().map(Clipboard::look)
    });
    if let Some(unread) = unread.ok_or(Stop::Quitting)? {
        unread.wait(COPY_WAIT);
    }

    let handle = app.clone();
    on_main_thread(app, move || {
        put_and_leave(&handle, &put, answer.as_deref(), needed, into, name, ticket)
    })
    .ok_or(Stop::Quitting)??;
    if let Some((history, id)) = clip
        && let Err(error) = history.used(id, usage::now())
    {
        let error = error.into_message();
        log::error!("failed to move what was taken to the top of the history: {error}");
    }
    Ok(())
}

/// Copies text of a window of Hako, and says whether it did. Called on the main
/// thread.
#[cfg(feature = "bots")]
pub fn copy(app: &AppHandle, text: &str) -> bool {
    let put = Put::Contents(vec![Content::text(text)]);
    put_and_keep(app, &put, Some(text))
}

/// Puts it on the clipboard, and says whether it is all there. What is `new` to the
/// history is kept there too.
fn put_and_keep(app: &AppHandle, put: &Put, new: Option<&str>) -> bool {
    let state = app.state::<screen::State>();
    let followed = state.clipboard.get();
    let is_put = platform::put(put, |count| {
        if let Some(followed) = followed {
            followed.put(count);
        }
    });
    if let (true, Some(followed), Some(new)) = (is_put, followed, new) {
        followed.keep(new, &app.config().identifier);
    }
    is_put
}

/// With what is `needed` to paste it, it is pasted too. An `answer` is new to the
/// history.
fn put_and_leave(
    app: &AppHandle,
    put: &Put,
    answer: Option<&str>,
    needed: Option<&'static [Permission]>,
    into: Into,
    name: &'static str,
    ticket: Ticket,
) -> Result<(), Stop> {
    if !taking(app).claim(ticket) {
        return Err(Stop::Left);
    }
    // Again, as it may have taken seconds until here.
    if let Some(needed) = needed {
        check_paste(app, needed, into)?;
    }
    // The history over the launcher closed, and what it was asked for goes nowhere.
    if let Into::TheLauncher { round } = into
        && over::covers(app) != Some(round)
    {
        return Err(Stop::Left);
    }
    if !put_and_keep(app, put, answer) {
        return Err(Stop::NotPut);
    }
    match (into, needed.is_some()) {
        (Into::TheApp, true) => {
            launcher::leave(app, move || match keyboard::press_paste() {
                Ok(()) => log::info!("pasted {name}"),
                Err(error) => log::error!("failed to paste {name}: {error}"),
            });
        }
        (Into::TheApp, false) => {
            // As the page of the notice says it, and before the launcher hides: VoiceOver
            // leaves out most of what an app says that is no longer in front.
            launcher::announce("コピーしました".to_owned());
            launcher::hide(app);
            toast::copied(app);
            log::info!("copied {name}");
        }
        (Into::TheLauncher { .. }, true) => {
            over::close(app);
            paste_into_the_launcher(put, name);
        }
        (Into::TheLauncher { .. }, false) => {
            over::close(app);
            launcher::announce("コピーしました".to_owned());
            toast::copied(app);
            log::info!("copied {name}");
        }
    }
    Ok(())
}

/// Pastes a text into the input of the launcher, which has the keyboard again. This once
/// Hako itself reads what is on the clipboard: the text it has just put there. It asks at
/// once, as WebKit lets a page read only what was on the clipboard when it was asked to
/// paste. Anything else stays on the clipboard alone.
fn paste_into_the_launcher(put: &Put, name: &'static str) {
    if !put.is_text() {
        log::info!("copied {name}, which the launcher's input takes nothing of");
        return;
    }
    match launcher::paste() {
        Ok(()) => log::info!("asked the launcher to paste {name}"),
        Err(error) => log::error!("failed to paste {name} into the launcher: {error}"),
    }
}

/// Whether what is pasted now reaches where it goes: the launcher takes it whatever is
/// in front. Without the permission, its window opens in the place of the launcher.
fn check_paste(app: &AppHandle, needed: &'static [Permission], into: Into) -> Result<(), Stop> {
    if !permissions::are_given(app, needed) {
        permissions::open(app, needed);
        return Err(Stop::NotAllowed);
    }
    if into == Into::TheApp && launcher::is_over_a_window(app) {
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
