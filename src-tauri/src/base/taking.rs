//! Taking something from the launcher, such as the answer to a calculation: it goes on
//! the clipboard, and into the app the user came from, which can be a window of Hako. A
//! feature says what goes there, and may take it somewhere else (`Taken`).

mod tickets;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::base::permissions::Permission;
use crate::base::{copying, launcher, permissions, toast};
use crate::support::clipboard::{Put, message::Content};
use crate::support::keyboard;
use crate::support::system::on_main_thread;
use tickets::{Ticket, Tickets};

/// Something the user takes.
pub trait Taken: Send + Sync + 'static {
    /// What the record calls it, which says nothing of what is in it.
    fn name(&self) -> &'static str;

    /// What pasting it cannot do without.
    fn needed(&self) -> &'static [Permission];

    /// Whether the user was asked for that before, as the screen it is on opened.
    fn was_asked_for(&self) -> bool {
        false
    }

    /// What goes on the clipboard, or nothing when it is not to be had, which this
    /// records. It can take seconds. Not on the main thread.
    fn read(&mut self, app: &AppHandle) -> Option<Put>;

    /// Whether it still has somewhere to go, just before it is put on the clipboard.
    /// Called on the main thread.
    fn has_a_place(&self, _app: &AppHandle) -> bool {
        true
    }

    /// Its text, when the clipboard history is to keep it as something new.
    fn new_text(&self) -> Option<&str>;

    /// It is on the clipboard, and is pasted from there when `pastes`. Called on the main
    /// thread.
    fn leave(&self, app: &AppHandle, _put: &Put, pastes: bool) {
        leave_for_the_app(app, self.name(), pastes);
    }

    /// It was taken. Not on the main thread.
    fn done(&self, _app: &AppHandle) {}
}

#[derive(Default)]
pub struct State {
    tickets: Mutex<Tickets>,
}

/// What the user does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    Paste,
    /// Leaves it on the clipboard alone.
    Copy,
}

/// Why nothing is taken. The launcher stays as it is.
enum Stop {
    /// The user did something else meanwhile.
    Left,
    /// Hako may not press keys in other apps, which the user is asked for.
    NotAllowed,
    Nothing,
    NotPut,
    Quitting,
}

/// The answer to a calculation, or the text of an extension. What was typed or comes of
/// it is never recorded.
struct Answer(String);

impl Taken for Answer {
    fn name(&self) -> &'static str {
        "an answer"
    }

    fn needed(&self) -> &'static [Permission] {
        &[Permission::ControlApps]
    }

    fn read(&mut self, _app: &AppHandle) -> Option<Put> {
        Some(Put::Contents(vec![Content::text(&self.0)]))
    }

    fn new_text(&self) -> Option<&str> {
        Some(&self.0)
    }
}

/// The user takes the answer the page shows: the text typed may have another by
/// now.
#[tauri::command]
pub async fn take_answer(app: AppHandle, answer: String, how: How) -> Result<(), String> {
    take(app, Answer(answer), how).await
}

/// Takes it. It answers once that is done, or once nothing comes of it.
pub async fn take(app: AppHandle, what: impl Taken, how: How) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || take_now(&app, what, how))
        .await
        .map_err(|error| format!("nothing could be taken: {error}"))
}

/// The user did something else in the page.
#[tauri::command]
pub fn stop_taking(app: AppHandle) {
    stop(&app);
}

/// The user did something else, or left where they took it.
pub fn stop(app: &AppHandle) {
    tickets(app).stop();
}

fn take_now(app: &AppHandle, what: impl Taken, how: How) {
    let Some(ticket) = tickets(app).begin() else {
        return;
    };
    let taken = try_take(app, what, how == How::Paste, ticket);
    // It is over, unless it was already.
    tickets(app).claim(ticket);
    match taken {
        Ok(()) | Err(Stop::Left | Stop::Nothing | Stop::Quitting) => {}
        Err(Stop::NotAllowed) => log::info!("nothing is pasted without the permission"),
        Err(Stop::NotPut) => log::error!("macOS did not take what goes on the clipboard"),
    }
}

/// Everything that can take long is done while the launcher still shows, so that
/// the user can leave it.
fn try_take(
    app: &AppHandle,
    mut what: impl Taken,
    pastes: bool,
    ticket: Ticket,
) -> Result<(), Stop> {
    let needed = pastes.then(|| what.needed());
    if let Some(needed) = needed {
        if !what.was_asked_for() {
            permissions::look(needed);
            if !tickets(app).is_wanted(ticket) {
                return Err(Stop::Left);
            }
        }
        let handle = app.clone();
        on_main_thread(app, move || check_paste(&handle, needed)).ok_or(Stop::Quitting)??;
    }

    let put = what.read(app).ok_or(Stop::Nothing)?;
    let what = Arc::new(what);
    // What gets the keyboard would take the rest of a long press for its own, the
    // launcher as much as an app.
    if !keyboard::wait_for_enter_to_be_up(|| tickets(app).is_wanted(ticket)) {
        return Err(Stop::Left);
    }
    // Last, as what was copied until here is lost once something takes its place.
    copying::wait_for_copies(app).ok_or(Stop::Quitting)?;

    let (handle, taken) = (app.clone(), Arc::clone(&what));
    on_main_thread(app, move || {
        put_and_leave(&handle, &*taken, &put, needed, ticket)
    })
    .ok_or(Stop::Quitting)??;
    what.done(app);
    Ok(())
}

/// With what is `needed` to paste it, it is pasted too.
fn put_and_leave(
    app: &AppHandle,
    what: &impl Taken,
    put: &Put,
    needed: Option<&'static [Permission]>,
    ticket: Ticket,
) -> Result<(), Stop> {
    if !tickets(app).claim(ticket) {
        return Err(Stop::Left);
    }
    // Again, as it may have taken seconds until here.
    if let Some(needed) = needed {
        check_paste(app, needed)?;
    }
    if !what.has_a_place(app) {
        return Err(Stop::Left);
    }
    if !copying::put(app, put, what.new_text()) {
        return Err(Stop::NotPut);
    }
    what.leave(app, put, needed.is_some());
    Ok(())
}

/// Hides the launcher for the app the user came from, or the window of Hako, and pastes
/// what is on the clipboard there, or says that it is copied.
pub fn leave_for_the_app(app: &AppHandle, name: &'static str, pastes: bool) {
    if pastes {
        launcher::leave(app, move || {
            match keyboard::press_with_command(keyboard::V) {
                Ok(()) => log::info!("pasted {name}"),
                Err(error) => log::error!("failed to paste {name}: {error}"),
            }
        });
    } else {
        // As the page of the notice says it, and before the launcher hides: VoiceOver
        // leaves out most of what an app says that is no longer in front.
        launcher::announce("コピーしました".to_owned());
        launcher::hide(app);
        toast::copied(app);
        log::info!("copied {name}");
    }
}

/// Whether Hako may paste. Without the permission, its window opens in the place of the
/// launcher.
fn check_paste(app: &AppHandle, needed: &'static [Permission]) -> Result<(), Stop> {
    if !permissions::are_given(app, needed) {
        permissions::open(app, needed);
        return Err(Stop::NotAllowed);
    }
    Ok(())
}

fn tickets(app: &AppHandle) -> MutexGuard<'_, Tickets> {
    app.state::<State>()
        .inner()
        .tickets
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}
