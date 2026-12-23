//! What the launcher's page shows of the clipboard history, and deletes from it.
//! What it takes out of it is in `take.rs`.
//! Nothing gives it the history yet, as nothing keeps one.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, UriSchemeResponder};

use super::NEEDED;
use super::files::{self, BOOKMARK};
use super::history::{History, Kind};
use super::pictures::{Asked, asked_at};
use super::platform;
use super::shown::{Answer, Read, Shown, What, WholeOf};
use super::take;
use crate::icon::{Appearance, with_pool};
use crate::launcher::{self, WINDOW_LABEL};
use crate::permissions;
use crate::store::Failure;
use crate::usage;

/// Tells the webview that the history it shows has changed, so it searches
/// again with what is typed.
const CHANGED_EVENT: &str = "clips-changed";

/// How long the history is left alone before what was deleted is taken out of
/// its file, which keeps everyone else from it for about a second.
const TIDY_AFTER: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct State {
    /// The history, once it is open.
    pub(super) history: OnceLock<Arc<History>>,
    shown: Shown,
    /// Counts the times the history was used, to tell whether it was since.
    used: AtomicU64,
}

/// The user asks for the history: shows it, or hides it when it is showing.
/// Without the permissions their window opens in its place, and it goes once they
/// are given: Hako would be the app that what they take is pasted into.
pub fn toggle(app: &AppHandle) {
    let screen = launcher::Screen::Clipboard;
    if launcher::shows(app, screen) {
        launcher::toggle(app, screen);
        return;
    }
    permissions::once_read(app, move |app| {
        if !permissions::are_given(app, &NEEDED) {
            permissions::open(app, &NEEDED);
        } else if permissions::is_open(app) {
            permissions::close_and(app, move |app| launcher::show_after_a_window(app, screen));
        } else {
            launcher::toggle(app, screen);
        }
    });
}

/// For a try on CI alone: keeps a history with a key that anyone can read here.
pub fn start_for_the_checks(app: &AppHandle) {
    struct Known;
    impl super::history::key::Keychain for Known {
        fn read(&self) -> Result<Option<super::history::key::Key>, String> {
            super::history::key::Key::from_bytes(&[7; 32]).map(Some)
        }
        fn add(&self, _: &super::history::key::Key) -> Result<super::history::key::Added, String> {
            Err("there is one".to_owned())
        }
    }
    let (opens, tells) = (app.clone(), app.clone());
    let followed = super::Clipboard::follow(
        move || {
            let folder = opens.path().app_data_dir().map_err(|e| e.to_string())?;
            let history = History::open(&folder.join("clipboard"), &Known, usage::now())?;
            let history = Arc::new(history);
            let _ = opens.state::<State>().history.set(Arc::clone(&history));
            log::info!("the history is open");
            Ok(history)
        },
        move |id| converted(&tells, id),
    );
    match followed {
        Ok(followed) => drop(app.state::<take::State>().followed.set(followed)),
        Err(error) => log::error!("failed to follow the clipboard: {error}"),
    }
}

/// The page turns to the history, as the turn `round`, so it is read.
pub fn turn_to(app: &AppHandle, round: u64) {
    let state = app.state::<State>();
    state.used.fetch_add(1, Ordering::Relaxed);
    let appearance = launcher::theme(app).map_or_else(
        |error| {
            log::error!("failed to read the appearance: {error}");
            Appearance::default()
        },
        Into::into,
    );
    state.shown.open(round, appearance);
    let Some(history) = state.history.get().cloned() else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || read(&app, round, &history));
}

fn read(app: &AppHandle, round: u64, history: &History) {
    let read = match read_all(history, usage::now()) {
        Ok(read) => Some(read),
        Err(error) => {
            let error = error.into_message();
            log::error!("failed to read the clipboard history: {error}");
            None
        }
    };
    let shown = &app.state::<State>().shown;
    if shown.put(round, read) {
        changed(app);
    }
    shown.prepare();
}

fn read_all(history: &History, now: i64) -> Result<Vec<Read>, Failure> {
    let clips = history.list(now)?;
    let mut images = history.list_images(now)?;
    let mut places = history.list_places(now)?;
    let read = clips.into_iter().filter_map(|(id, clip)| {
        let what = match clip.kind {
            Kind::Text => What::Text,
            // It has none when it was deleted meanwhile.
            Kind::Image => What::Images(images.remove(&id)?),
            Kind::Files => What::Files(places.remove(&id)?),
        };
        Some(Read { id, clip, what })
    });
    Ok(read.collect())
}

/// A clip has a new smaller image, which the page shows if it shows the clip.
pub fn converted(app: &AppHandle, id: i64) {
    let state = app.state::<State>();
    let Some(history) = state.history.get() else {
        return;
    };
    match history.images(id) {
        Ok(images) => {
            if state.shown.put_images(id, images) {
                changed(app);
            }
        }
        Err(error) => {
            let error = error.into_message();
            log::error!("failed to read the images of a clip: {error}");
        }
    }
}

/// The page turns away from the history.
pub fn turn_away(app: &AppHandle) {
    take::stop(app);
    let state = app.state::<State>();
    state.used.fetch_add(1, Ordering::Relaxed);
    state.shown.close();
    tidy_later(app);
}

/// What the page shows of the history first, for the turn `round`.
#[tauri::command]
pub async fn first_clips(app: AppHandle, round: u64) -> Result<Answer, String> {
    in_the_background(move || app.state::<State>().shown.first(round)).await
}

/// What was copied that has every word of the query.
#[tauri::command]
pub async fn search_clips(app: AppHandle, query: String) -> Result<Answer, String> {
    in_the_background(move || app.state::<State>().shown.search(&query)).await
}

/// The whole of what was copied, as the page gets it.
#[derive(Debug, Serialize)]
pub struct Clip {
    #[serde(flatten)]
    shows: WholeOf,
    /// The name of the app it was copied from, unless macOS does not know it any
    /// more.
    app: Option<String>,
    /// Whether it is a text that can be pasted without its styles.
    styled: bool,
}

/// The whole of what was copied, with where the words of the query are in it, or
/// nothing when it is not there any more.
#[tauri::command]
pub async fn read_clip(app: AppHandle, id: i64, query: String) -> Result<Option<Clip>, String> {
    in_the_background(move || {
        let home = home(&app);
        let state = app.state::<State>();
        let whole = state.shown.whole(id, &query, home.as_deref())?;
        Some(Clip {
            styled: state.history.get().is_some_and(|history| {
                history.has_styles(id).unwrap_or_else(|error| {
                    let error = error.into_message();
                    log::error!("failed to read whether a text has styles: {error}");
                    false
                })
            }),
            shows: whole.shows,
            app: whole.source_app.as_deref().and_then(platform::app_name),
        })
    })
    .await
}

/// Where a file that was copied is now.
#[derive(Debug, Serialize)]
pub struct Found {
    name: String,
    folder: String,
}

/// Where each file of a clip is now, or nothing for one that is gone. It asks the
/// disks the files are on, which can take a few seconds.
#[tauri::command]
pub async fn find_files(app: AppHandle, id: i64) -> Result<Vec<Option<Found>>, String> {
    in_the_background(move || {
        let state = app.state::<State>();
        let history = state.history.get().ok_or("the history is not open")?;
        let mut contents = history.contents(id).map_err(Failure::into_message)?;
        contents.retain(|content| content.form == BOOKMARK);
        contents.sort_by_key(|content| content.item);
        let bookmarks = contents.into_iter().map(|content| content.data).collect();
        let places = files::find(bookmarks).map_err(|error| error.to_string())?;
        let home = home(&app);
        Ok(places
            .into_iter()
            .map(|place| {
                place.map(|place| Found {
                    name: files::name(&place),
                    folder: files::folder(&place, home.as_deref()),
                })
            })
            .collect())
    })
    .await?
    .inspect_err(|error| log::error!("failed to look for copied files: {error}"))
}

fn home(app: &AppHandle) -> Option<String> {
    let home = app.path().home_dir().ok()?;
    Some(home.to_string_lossy().into_owned())
}

/// Answers the page asking for a picture of the history. What is in it stays out of
/// every cache on the disk.
pub fn serve_picture(app: &AppHandle, request: &Request<Vec<u8>>, responder: UriSchemeResponder) {
    let asked = asked_at(request.uri().path());
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        with_pool(|| {
            let png = match asked {
                Some(Asked::Image(id)) => small_image(&app, id),
                Some(Asked::Icon(icon)) => platform::icon_png(&icon),
                None => None,
            };
            responder.respond(picture_response(png));
        });
    });
}

fn small_image(app: &AppHandle, id: i64) -> Option<Vec<u8>> {
    let state = app.state::<State>();
    state
        .history
        .get()?
        .small_image(id)
        .unwrap_or_else(|error| {
            let error = error.into_message();
            log::error!("failed to read an image of the clipboard history: {error}");
            None
        })
}

/// The PNG, or "not found" without one.
fn picture_response(png: Option<Vec<u8>>) -> Response<Vec<u8>> {
    let response = match png {
        Some(png) => Response::builder()
            .header(CONTENT_TYPE, "image/png")
            .header(CACHE_CONTROL, "no-store")
            .body(png),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new()),
    };
    response.expect("a status and headers that are constants make a response")
}

/// Deletes one thing that was copied.
#[tauri::command]
pub async fn delete_clip(app: AppHandle, id: i64) -> Result<(), String> {
    delete(app, move |history, shown| {
        history.delete(id)?;
        shown.deleted(id);
        Ok(())
    })
    .await
}

/// Deletes everything that was copied.
#[tauri::command]
pub async fn delete_all_clips(app: AppHandle) -> Result<(), String> {
    delete(app, |history, shown| {
        history.delete_all()?;
        shown.deleted_all();
        Ok(())
    })
    .await
}

async fn delete(
    app: AppHandle,
    delete: impl FnOnce(&History, &Shown) -> Result<(), Failure> + Send + 'static,
) -> Result<(), String> {
    in_the_background(move || {
        let state = app.state::<State>();
        let history = state.history.get().ok_or("the history is not open")?;
        delete(history, &state.shown).map_err(|error| {
            let error = error.into_message();
            log::error!("failed to delete from the clipboard history: {error}");
            error
        })?;
        // The page can have turned away before it was deleted.
        tidy_later(&app);
        Ok(())
    })
    .await?
}

/// Takes what was deleted out of the file of the history once nobody has used it
/// for a while.
fn tidy_later(app: &AppHandle) {
    let state = app.state::<State>();
    if !state
        .history
        .get()
        .is_some_and(|history| history.has_left_over())
    {
        return;
    }
    let used = state.used.load(Ordering::Relaxed);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(TIDY_AFTER);
        let state = app.state::<State>();
        if state.shown.is_open() || state.used.load(Ordering::Relaxed) != used {
            return;
        }
        let Some(history) = state.history.get() else {
            return;
        };
        if let Err(error) = history.tidy(usage::now()) {
            let error = error.into_message();
            log::error!("failed to tidy the clipboard history: {error}");
        }
    });
}

/// Tells the webview the history has changed.
fn changed(app: &AppHandle) {
    if let Err(error) = app.emit_to(WINDOW_LABEL, CHANGED_EVENT, ()) {
        log::error!("failed to tell the webview the clipboard history changed: {error}");
    }
}

/// Off the main thread, and off the threads of the async runtime: it can wait
/// for the history.
async fn in_the_background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| format!("the clipboard history could not be asked: {error}"))
}
