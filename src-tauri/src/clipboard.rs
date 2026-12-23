//! The clipboard history: the place that keeps it (`history.rs`), and what the
//! launcher's page shows of it and deletes from it.

mod history;
mod platform;
mod search;
mod shown;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::launcher::WINDOW_LABEL;
use crate::usage;
use history::History;
use search::Mark;
use shown::{Answer, Shown};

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
    /// Whether something was deleted that may still be in the file.
    left_over: AtomicBool,
    /// Counts the times the history was used, to tell whether it was since.
    used: AtomicU64,
}

/// The page turns to the history, as the turn `round`, so it is read.
pub fn open(app: &AppHandle, round: u64) {
    let state = app.state::<State>();
    state.used.fetch_add(1, Ordering::Relaxed);
    state.shown.open(round);
    let Some(history) = state.history.get().cloned() else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || read(&app, round, &history));
}

fn read(app: &AppHandle, round: u64, history: &History) {
    let read = history.list(usage::now()).inspect_err(|error| {
        log::error!("failed to read the clipboard history: {error}");
    });
    let shown = &app.state::<State>().shown;
    if shown.put(round, read.ok()) {
        changed(app);
    }
    shown.prepare();
}

/// The page turns away from the history.
pub fn close(app: &AppHandle) {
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
    text: String,
    marks: Vec<Mark>,
    /// The name of the app it was copied from, unless macOS does not know it any
    /// more.
    app: Option<String>,
}

/// The whole of what was copied, with where the words of the query are in it, or
/// nothing when it is not there any more.
#[tauri::command]
pub async fn read_clip(app: AppHandle, id: i64, query: String) -> Result<Option<Clip>, String> {
    in_the_background(move || {
        let whole = app.state::<State>().shown.whole(id, &query)?;
        Some(Clip {
            text: whole.text,
            marks: whole.marks,
            app: whole.source_app.as_deref().and_then(platform::app_name),
        })
    })
    .await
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
    delete: impl FnOnce(&History, &Shown) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    in_the_background(move || {
        let state = app.state::<State>();
        let history = state.history.get().ok_or("the history is not open")?;
        delete(history, &state.shown).inspect_err(|error| {
            log::error!("failed to delete from the clipboard history: {error}");
        })?;
        state.left_over.store(true, Ordering::Relaxed);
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
    if !state.left_over.load(Ordering::Relaxed) {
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
        // First, so that what is deleted meanwhile counts.
        state.left_over.store(false, Ordering::Relaxed);
        if let Err(error) = history.tidy(usage::now()) {
            state.left_over.store(true, Ordering::Relaxed);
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
    use history::{Clip as Copied, Kind};

    const HOUR: i64 = 3_600_000;
    let now = usage::now();
    let what = std::env::var("HAKO_TRIAL").unwrap_or_default();
    let texts: Vec<(String, &str)> = match what.as_str() {
        "many" => (0..5000)
            .map(|n| (format!("{n} 番目にコピーした文字。{}", "The quick brown fox と いろはにほへと。".repeat(9)), "com.apple.TextEdit"))
            .collect(),
        "large" => (0..50)
            .map(|n| (format!("{n} 番目\n{}", "0123456789 abcdefghij いろは\n".repeat(29_000)), "com.apple.TextEdit"))
            .collect(),
        "photo" => [
            ("金曜の定例は 15 時からに変わりました。\n\n場所は前と同じ会議室です。資料は木曜の昼までに共有フォルダへ入れてください。", "com.apple.Safari"),
            ("git fetch origin main && git merge --no-edit FETCH_HEAD", "com.apple.Terminal"),
            ("https://example.com/docs/window-effects", "com.apple.Safari"),
            ("お世話になっております。\n\n先ほどお送りした見積の件ですが、数量を 20 から 24 に直したものを改めてお送りします。金額は次のとおりです。\n\n小計 96,000 円\n消費税 9,600 円\n合計 105,600 円", "com.apple.mail"),
            ("const height = Math.ceil(root.getBoundingClientRect().height);\nif (height === windowHeight.current) return;", "com.apple.dt.Xcode"),
            ("牛乳 卵 バター 薄力粉", "com.apple.Notes"),
            ("origin", "me.koki.hako.gone"),
            ("旅行の持ち物\n\n充電器、着替え、歯ブラシ", "com.apple.Notes"),
            ("0123-456-789", "com.apple.Safari"),
        ]
        .into_iter()
        .map(|(text, from)| (text.to_owned(), from))
        .collect(),
        _ => std::iter::once("█".repeat(2000))
            .chain((1..30).map(|n| format!("row {n}")))
            .map(|text| (text, "com.apple.TextEdit"))
            .collect(),
    };
    let clips = texts.into_iter().zip(1..).map(|((text, from), id)| {
        let clip = Copied {
            kind: Kind::Text,
            copied_at: now - (id - 1) * 5 * HOUR / 2,
            source_app: Some(from.to_owned()),
            text,
        };
        (id, clip)
    });
    let history = Arc::new(History::new(clips.collect()));
    let _ = app.state::<State>().history.set(history);
    log::info!("TRIAL history: {what}");
}
