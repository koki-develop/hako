//! The clipboard history: the place that keeps it (`history.rs`), and what the
//! launcher's page shows of it and deletes from it. Nothing records what is
//! copied yet, so nothing opens it.

mod history;
mod platform;
mod search;
mod shown;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::launcher::WINDOW_LABEL;
use crate::store::Failure;
use crate::usage;
use history::{History, TeamKeychain};
use search::Mark;
use shown::{Answer, Shown};

/// The name of the folder of the history in Hako's data folder.
const FOLDER: &str = "clipboard";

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

/// Opens the history in Hako's data folder. It reads the whole file, which
/// takes a second or two when much was copied, so not on the main thread.
pub fn open(data_folder: &Path, now: i64) -> Result<History, String> {
    History::open(&data_folder.join(FOLDER), &TeamKeychain::HISTORY, now)
}

/// The page turns to the history, as the turn `round`, so it is read.
pub fn turn_to(app: &AppHandle, round: u64) {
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
    let started = std::time::Instant::now();
    let read = history.list(usage::now());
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
        "line" => (0..50)
            .map(|n| (format!("{n} 番目 {}", "0123456789 abcdefghij いろは ".repeat(29_000)), "com.apple.TextEdit"))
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
    let folder = std::env::temp_dir().join("hako-trial");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("trial");
    let history = History::trial(&folder.join("trial.db"), now);
    let clips = texts.into_iter().zip(1..).map(|((text, from), id)| Copied {
        kind: Kind::Text,
        copied_at: now - (id - 1) * 5 * HOUR / 2,
        source_app: Some(from.to_owned()),
        text,
    });
    let mut clips: Vec<Copied> = clips.collect();
    clips.reverse();
    history.trial_add(&clips);
    let _ = app.state::<State>().history.set(Arc::new(history));
    log::info!("TRIAL history: {what}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    // The tests are not signed with Hako's profile, and nor is a build made by
    // hand. It is also all that can be seen of the real keychain here.
    #[test]
    fn makes_nothing_in_a_build_that_may_not_keep_a_key() {
        let folder = Folder::new();

        let error = open(folder.path(), 0).err().expect("it is not opened");

        assert!(error.contains("keychain"), "{error}");
        // `errSecMissingEntitlement`: not the older keychain, which would have
        // taken the key.
        #[cfg(target_os = "macos")]
        assert!(error.contains("-34018"), "{error}");
        assert!(!folder.join(FOLDER).exists());
    }
}
