//! What the launcher's page shows of the clipboard history, and deletes from it.
//! Nothing gives it the history yet, as nothing keeps one.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, UriSchemeResponder};

use super::files::{self, BOOKMARK};
use super::history::{History, Kind};
use super::pictures::{Asked, asked_at};
use super::platform;
use super::shown::{Answer, Read, Shown, What, WholeOf};
use crate::icon::{Appearance, with_pool};
use crate::launcher::{self, WINDOW_LABEL};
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
    history: OnceLock<Arc<History>>,
    shown: Shown,
    /// Counts the times the history was used, to tell whether it was since.
    used: AtomicU64,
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
    let started = std::time::Instant::now();
    let read = read_all(history, usage::now());
    log::info!(
        "TRIAL read in {:.1} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
    let read = match read {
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
}

/// The whole of what was copied, with where the words of the query are in it, or
/// nothing when it is not there any more.
#[tauri::command]
pub async fn read_clip(app: AppHandle, id: i64, query: String) -> Result<Option<Clip>, String> {
    in_the_background(move || {
        let home = home(&app);
        let whole = app
            .state::<State>()
            .shown
            .whole(id, &query, home.as_deref())?;
        Some(Clip {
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
        let started = std::time::Instant::now();
        let state = app.state::<State>();
        let history = state.history.get().ok_or("the history is not open")?;
        let mut contents = history.contents(id).map_err(Failure::into_message)?;
        contents.retain(|content| content.form == BOOKMARK);
        contents.sort_by_key(|content| content.item);
        let bookmarks = contents.into_iter().map(|content| content.data).collect();
        let places = files::find(bookmarks).map_err(|error| error.to_string())?;
        log::info!(
            "TRIAL found files in {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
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
        let started = std::time::Instant::now();
        let tidied = history.tidy(usage::now());
        log::info!(
            "TRIAL tidied in {:.1} ms, left over: {}",
            started.elapsed().as_secs_f64() * 1000.0,
            history.has_left_over()
        );
        if let Err(error) = tidied {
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

/// TRIAL: a history made up, as `HAKO_TRIAL` says.
pub fn try_out(app: &AppHandle) {
    use super::convert::{self, Converted};
    use super::history::{Clip as Copied, Digest};
    use super::image::{About, Image, PNG};
    use super::message::Content;
    use super::read::FILE;

    const HOUR: i64 = 3_600_000;
    let now = usage::now();
    let what = std::env::var("HAKO_TRIAL").unwrap_or_default();
    let folder = std::env::temp_dir().join("hako-trial");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("trial");
    let history = Arc::new(History::trial(&folder.join("trial.db"), now));
    let at = std::cell::Cell::new(now);
    let clip = |kind, text: &str, from: &str| {
        at.set(at.get() - 5 * HOUR / 2);
        Copied {
            kind,
            copied_at: at.get(),
            source_app: Some(from.to_owned()),
            text: text.to_owned(),
        }
    };
    let text = |text: &str, from: &str| {
        let content = |form: &str, data: Vec<u8>| Content {
            item: 0,
            form: form.into(),
            data,
        };
        let styled =
            format!("<p style=\"margin: 0\">{text}</p>").repeat(4096 / (text.len() + 30) + 1);
        let contents = [
            content("public.utf8-plain-text", text.into()),
            content("public.html", styled.clone().into_bytes()),
            content("public.rtf", styled.into_bytes()),
        ];
        let digest = Digest::of(Kind::Text, &contents);
        history
            .keep(&clip(Kind::Text, text, from), &contents, digest, true)
            .unwrap_or_else(|_| unreachable!());
    };
    let picture = |data: &[u8], width, height, nth: usize| Image {
        about: About {
            form: PNG.to_owned(),
            width,
            height,
        },
        // Something behind the end of a PNG is not looked at.
        data: [data, &nth.to_le_bytes()].concat(),
    };
    let images = |from: &str, images: Vec<Image>| {
        history
            .keep_images(&clip(Kind::Image, "", from), images)
            .unwrap_or_else(|_| unreachable!())
    };
    let made = |id: i64, small: &[u8]| {
        for image in history.images(id).unwrap_or_else(|_| unreachable!()) {
            let converted = Converted {
                small: small.to_vec(),
                png: None,
            };
            let _ = history.converted(image.id, converted);
        }
    };
    let place = folder.join("files");
    std::fs::create_dir_all(place.join("moved")).expect("trial");
    let copied_files = |names: &[&str]| {
        let urls: Vec<String> = names
            .iter()
            .map(|name| {
                let path = place.join(name);
                if name.ends_with('/') {
                    std::fs::create_dir_all(&path).expect("trial");
                } else {
                    std::fs::write(&path, name).expect("trial");
                }
                format!("file://{}", path.display())
            })
            .collect();
        let Some(remembered) = files::remember(&files::Mac, urls.iter().map(String::as_str)) else {
            log::info!("TRIAL could not remember {names:?}");
            return;
        };
        let names: Vec<_> = remembered
            .iter()
            .map(|file| files::name(&file.place))
            .collect();
        let contents: Vec<_> = remembered
            .into_iter()
            .enumerate()
            .flat_map(|(item, file)| {
                [(FILE, file.place.into_bytes()), (BOOKMARK, file.bookmark)].map(|(form, data)| {
                    Content {
                        item,
                        form: form.to_owned(),
                        data,
                    }
                })
            })
            .collect();
        let digest = Digest::of(Kind::Files, &contents);
        let copied = clip(Kind::Files, &names.join("\n"), "com.apple.finder");
        history
            .keep(&copied, &contents, digest, true)
            .unwrap_or_else(|_| unreachable!());
    };
    let shot = include_bytes!("../../trial/shot.png");
    let photo = include_bytes!("../../trial/photo.png");
    let small = include_bytes!("../../trial/small.png");
    match what.as_str() {
        "many" => {
            for n in 0..5000 {
                if n % 10 == 0 {
                    made(
                        images("com.apple.Preview", vec![picture(shot, 1512, 982, n)]),
                        small,
                    );
                } else if n % 20 == 1 {
                    copied_files(&[&format!("{n}.pdf")]);
                } else {
                    text(
                        &format!(
                            "{n} 番目にコピーした文字。{}",
                            "The quick brown fox と いろはにほへと。".repeat(9)
                        ),
                        "com.apple.TextEdit",
                    );
                }
            }
        }
        "pictures" => {
            for n in 0..300 {
                made(
                    images("com.apple.Preview", vec![picture(shot, 1512, 982, n)]),
                    small,
                );
            }
        }
        "black" => {
            let black = include_bytes!("../../trial/black.png");
            made(
                images("com.apple.Preview", vec![picture(black, 1512, 982, 0)]),
                include_bytes!("../../trial/black-small.png"),
            );
            for n in 1..30 {
                made(
                    images("com.apple.Preview", vec![picture(shot, 1512, 982, n)]),
                    small,
                );
            }
        }
        _ => {
            images(
                "com.apple.screencaptureui",
                vec![picture(shot, 1512, 982, 0)],
            );
            text(
                "金曜の定例は 15 時からに変わりました。\n\n場所は前と同じ会議室です。",
                "com.apple.Safari",
            );
            images(
                "com.apple.Safari",
                vec![picture(
                    include_bytes!("../../trial/tall.png"),
                    1200,
                    9000,
                    0,
                )],
            );
            images(
                "com.apple.Terminal",
                vec![picture(include_bytes!("../../trial/wide.png"), 2400, 72, 0)],
            );
            images(
                "com.apple.Photos",
                vec![
                    picture(photo, 1200, 900, 0),
                    picture(include_bytes!("../../trial/phone.png"), 1179, 2556, 0),
                ],
            );
            copied_files(&["見積書.pdf"]);
            copied_files(&["IMG_0412.jpg", "請求.xlsx", "bills/", "Hako.app/", "memo"]);
            copied_files(&["議事録.pdf"]);
            copied_files(&["移した.key"]);
            copied_files(&["動画.mov", "なくなった.zip"]);
            copied_files(&["folder/"]);
            text("git fetch origin main", "com.apple.Terminal");
            std::fs::remove_file(place.join("議事録.pdf")).expect("trial");
            std::fs::remove_file(place.join("なくなった.zip")).expect("trial");
            std::fs::rename(
                place.join("移した.key"),
                place.join("moved/名前も変えた.key"),
            )
            .expect("trial");
        }
    }
    if what == "shown" {
        let handle = app.clone();
        let executable = std::env::current_exe().expect("trial");
        let convert = convert::convert_all(
            Arc::clone(&history),
            move || convert::this_executable(&executable),
            move |id| {
                log::info!("TRIAL converted {id}");
                converted(&handle, id);
            },
        );
        // It ends once this is dropped.
        std::mem::forget(convert);
    }
    let _ = app.state::<State>().history.set(history);
    log::info!("TRIAL history: {what}");
}
