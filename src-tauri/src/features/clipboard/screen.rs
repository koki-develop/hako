//! The clipboard history in Hako: starts it, and shows the page of the launcher, or of
//! the history over it (`over.rs`), what is in it, and deletes from it. What the page
//! takes out of it is in `take.rs`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, UriSchemeResponder};

use super::files;
use super::keeper::News;
use super::over::{self, Pressed, Way};
use super::period::{self, Period};
use super::pictures::{Asked, asked_at};
use super::platform;
use super::put::bookmarks_of;
use super::shown::{Answer, WholeOf};
use super::tidying::{Tidying, Use};
use super::view::View;
use super::{Clipboard, NEEDED};
use crate::base::launcher::{self, WINDOW_LABEL};
use crate::base::{copying, permissions};
use crate::support::icon::{Appearance, with_pool};
use crate::support::store::Failure;
use crate::support::{clipboard, usage};

/// Tells the webview that the history it shows has changed, so it searches
/// again with what is typed.
const CHANGED_EVENT: &str = "clips-changed";

/// How often Hako looks whether the history is to be tidied, and how long it is
/// left alone before that.
const TIDY_CLOCK: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct State {
    /// Nothing where what is copied cannot be followed.
    pub(super) clipboard: OnceLock<Clipboard>,
    pub(super) view: View,
    /// Counts the times the page used the history, to tell whether it was since.
    used: AtomicU64,
    /// Whether something was deleted since the history was tidied.
    deleted: AtomicBool,
}

/// Opens the history, and keeps in it what is copied from now on, while Hako has
/// the permissions: here that to read it, and the process that reads each copy asks
/// for the other, as Hako itself may not know yet that the user changed it. Called
/// on the main thread.
pub fn start(app: &AppHandle) {
    let told = app.clone();
    let followed = data_folder(app).and_then(|folder| {
        Clipboard::follow(
            move || super::open(&folder, period::kept_since()).map(Arc::new),
            || clipboard::access().lets_read(),
            move |news| hear(&told, news),
        )
        .map_err(|error| error.to_string())
    });
    match followed {
        Ok(clipboard) => {
            // Hako starts it once.
            let _ = app.state::<State>().clipboard.set(clipboard);
        }
        Err(error) => {
            log::error!("nothing is kept in the clipboard history: {error}");
            hear(app, News::Broke);
        }
    }
}

/// Hears of what Hako puts on the clipboard itself.
pub struct Follower;

impl copying::Follower for Follower {
    fn put(&self, app: &AppHandle, count: i64) {
        if let Some(clipboard) = app.state::<State>().clipboard.get() {
            clipboard.put(count);
        }
    }

    fn copied(&self, app: &AppHandle, text: &str) {
        if let Some(clipboard) = app.state::<State>().clipboard.get() {
            clipboard.keep(text, &app.config().identifier);
        }
    }

    #[cfg(feature = "claude-code")]
    fn rest(&self, app: &AppHandle, rests: bool) {
        if let Some(clipboard) = app.state::<State>().clipboard.get() {
            clipboard.rest(rests);
        }
    }

    fn look(&self, app: &AppHandle) -> Option<copying::Wait> {
        let unread = app.state::<State>().clipboard.get()?.look();
        Some(Box::new(move |limit| unread.wait(limit)))
    }
}

/// The screen of the launcher that shows the history.
pub struct InTheLauncher;

impl launcher::Part for InTheLauncher {
    /// The history is read for as long as the page is to show it, and no longer.
    fn turns(&self, app: &AppHandle, to: launcher::Screen, round: u64) {
        if to == launcher::Screen::Clipboard {
            turn_to(app, round);
        } else {
            turn_away(app);
        }
    }
}

fn data_folder(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|error| format!("could not find Hako's data folder: {error}"))
}

/// Has the page show what became of the history, if it shows it.
fn hear(app: &AppHandle, news: News) {
    let view = &app.state::<State>().view;
    let shows_another = match news {
        News::Opened(history) => {
            log::info!("opened the clipboard history");
            tidy_from_now_on(app);
            view.opened(history, period::kept_since())
        }
        News::Kept => view.read(period::kept_since()),
        News::Converted(id) => view.converted(id),
        News::Broke => view.broke(period::kept_since()),
    };
    if shows_another {
        changed(app);
    }
}

/// Whether something that was copied or deleted is yet to be written. What is
/// deleted would come back if Hako ended before that. An image that waits for its
/// smaller one does not count: it is made when Hako starts again.
pub fn is_writing(app: &AppHandle) -> bool {
    let state = app.state::<State>();
    state.view.is_deleting() || state.clipboard.get().is_some_and(Clipboard::is_keeping)
}

/// The user asks for the history: shows it, or hides it when it is showing. Over the
/// items of the launcher, and over an extension, it opens in a window of its own, and they
/// stay.
/// Without the permissions their window opens in its place, and it goes once they
/// are given: what they take would be pasted into it otherwise. Where it
/// goes is decided once the permissions are read, which takes a moment: pressed
/// twice at once, the second press takes back the first.
pub fn toggle(app: &AppHandle) {
    let screen = launcher::Screen::Clipboard;
    if launcher::shows(app, screen) {
        launcher::toggle(app, screen);
        return;
    }
    permissions::once_read(app, NEEDED, move |app| {
        let pressed = Pressed {
            permitted: permissions::are_given(app, &NEEDED),
            over: over::is_up(app),
            asking: permissions::is_open(app),
            at_an_input: launcher::rests_at_an_input(app),
        };
        match over::way(pressed) {
            Way::Ask => permissions::open(app, &NEEDED),
            Way::Close => {
                over::close(app);
            }
            Way::AfterPermissions => {
                permissions::close_and(app, move |app| launcher::show_after_a_window(app, screen));
            }
            Way::Over => over::open(app),
            Way::InTheLauncher => {
                if launcher::is_at(app, launcher::Screen::Emoji) == Some(true) {
                    launcher::show_in_place(app, screen);
                } else {
                    launcher::toggle(app, screen);
                }
            }
        }
    });
}

/// The user chose the history in the launcher, with the permissions given: the
/// launcher turns to it, and they go back from it to what they typed. Chosen twice
/// at once, it stays, and nothing shows when the user has left the launcher since.
pub fn open_from_launcher(app: &AppHandle) {
    let screen = launcher::Screen::Clipboard;
    if !launcher::shows(app, launcher::Screen::Items) {
        return;
    }
    if permissions::is_open(app) {
        permissions::close_and(app, move |app| {
            launcher::show_from_items_after_a_window(app, screen);
        });
    } else {
        launcher::show_from_items(app, screen);
    }
}

/// The user goes back from the history to the items they chose it in, which are as
/// they were.
#[tauri::command]
pub fn leave_clipboard(app: AppHandle) {
    if launcher::is_at(&app, launcher::Screen::Clipboard) == Some(true) {
        launcher::show(&app, launcher::Screen::Items);
    }
}

/// A page is to show the history, as the turn `round`, so it is read. What was
/// copied just before is looked for first, which the page selects once it is
/// kept.
pub(super) fn turn_to(app: &AppHandle, round: u64) {
    let state = app.state::<State>();
    if let Some(clipboard) = state.clipboard.get() {
        clipboard.look();
    }
    state.used.fetch_add(1, Ordering::Relaxed);
    let appearance = launcher::theme(app).map_or_else(
        |error| {
            log::error!("failed to read the appearance: {error}");
            Appearance::default()
        },
        Into::into,
    );
    state.view.shown.open(round, appearance);
    let app = app.clone();
    std::thread::spawn(move || {
        if app.state::<State>().view.read(period::kept_since()) {
            changed(&app);
        }
    });
}

/// The page that showed the history does not any more.
pub(super) fn turn_away(app: &AppHandle) {
    let state = app.state::<State>();
    state.used.fetch_add(1, Ordering::Relaxed);
    state.view.shown.close();
}

/// What the page shows of the history first, for the turn `round`.
#[tauri::command]
pub async fn first_clips(app: AppHandle, round: u64) -> Result<Answer, String> {
    in_the_background(move || {
        let answer = app.state::<State>().view.shown.first(round);
        log::info!("{}", answer.in_the_record());
        answer
    })
    .await
}

/// What was copied that has every word of the query.
#[tauri::command]
pub async fn search_clips(app: AppHandle, query: String) -> Result<Answer, String> {
    in_the_background(move || {
        let answer = app.state::<State>().view.shown.search(&query);
        // The page asks for all of them again once the history has changed.
        if query.is_empty() {
            log::info!("{}", answer.in_the_record());
        }
        answer
    })
    .await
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
        let whole = state.view.shown.whole(id, &query, home.as_deref())?;
        Some(Clip {
            styled: state.view.history().is_some_and(|history| {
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
        let history = app.state::<State>().view.history();
        let history = history.ok_or("the history is not open")?;
        let contents = history.contents(id).map_err(Failure::into_message)?;
        let places = files::find(bookmarks_of(contents)).map_err(|error| error.to_string())?;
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
    app.state::<State>()
        .view
        .history()?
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
    delete(app, move |view| view.delete(id)).await
}

/// Deletes everything that was copied.
#[tauri::command]
pub async fn delete_all_clips(app: AppHandle) -> Result<(), String> {
    delete(app, View::delete_all).await
}

async fn delete(
    app: AppHandle,
    delete: impl FnOnce(&View) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    in_the_background(move || {
        let state = app.state::<State>();
        delete(&state.view).inspect_err(|error| {
            log::error!("failed to delete from the clipboard history: {error}");
        })?;
        state.deleted.store(true, Ordering::Relaxed);
        Ok(())
    })
    .await?
}

/// Has the history keep what is copied for `period` from now on, and deletes what
/// is older. When the user could see any of that, `may_delete` has to say that they
/// want it gone: otherwise nothing is changed, and this gives how many clips it is.
#[tauri::command]
pub async fn keep_clips_for(
    app: AppHandle,
    period: Period,
    may_delete: bool,
) -> Result<usize, String> {
    in_the_background(move || {
        let state = app.state::<State>();
        let now = usage::now();
        let going = state
            .view
            .change_since(
                period::read().since(now),
                period.since(now),
                may_delete,
                || period::write(period),
            )
            .inspect_err(|error| {
                log::error!("failed to change how long the clipboard history is kept: {error}");
            })?;
        if going == 0 {
            log::info!("the clipboard history is kept for {period:?} from now on");
            state.deleted.store(true, Ordering::Relaxed);
            if state.view.read(period::kept_since()) {
                changed(&app);
            }
        }
        Ok(going)
    })
    .await?
}

/// Takes what is too old and what was deleted out of the file of the history while
/// nobody uses it.
fn tidy_from_now_on(app: &AppHandle) {
    let app = app.clone();
    let mut tidying = Tidying::new(usage::now());
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(TIDY_CLOCK);
            let state = app.state::<State>();
            let page = Use {
                open: state.view.shown.is_open(),
                used: state.used.load(Ordering::Relaxed),
                deleted: state.deleted.load(Ordering::Relaxed),
            };
            if !tidying.is_due(page, usage::now()) {
                continue;
            }
            // It is no longer there once it broke.
            let Some(history) = state.view.history() else {
                return;
            };
            state.deleted.store(false, Ordering::Relaxed);
            if let Err(error) = state.view.tidy(&history, period::kept_since()) {
                let error = error.into_message();
                // Tried again in a day: the disk may be full until then.
                log::error!("failed to tidy the clipboard history: {error}");
            }
        }
    });
}

/// Tells the webview that shows the history that it has changed: the one over the
/// launcher from when it is asked for, so that it misses nothing while it opens.
fn changed(app: &AppHandle) {
    let (label, event) = if over::is_up(app) {
        (over::WINDOW_LABEL, over::CHANGED_EVENT)
    } else {
        (WINDOW_LABEL, CHANGED_EVENT)
    };
    match app.emit_to(label, event, ()) {
        Ok(()) => log::info!("told the page that the history has changed"),
        Err(error) => {
            log::error!("failed to tell the webview the clipboard history changed: {error}");
        }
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
