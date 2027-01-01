//! The emoji in Hako: shows their screen in the launcher, finds them for its page, and
//! takes the one the user wants.

use std::sync::OnceLock;
use std::time::Instant;

use tauri::{AppHandle, Manager};

use super::data::{self, Emoji, Newer};
use super::listed::{Section, listed};
use super::platform::Drawing;
use super::tone::{self, Tone};
use super::uses::Uses;
use crate::base::launcher::{self, Screen};
use crate::base::permissions::{self, Permission};
use crate::base::taking::{self, How, Taken};
use crate::support::clipboard::{Put, message::Content};
use crate::support::{bundle, usage};

#[derive(Default)]
pub struct State {
    /// Those this macOS can draw, from when they were first needed.
    emoji: OnceLock<Vec<Emoji>>,
    pub uses: Uses,
}

static PRE: std::sync::Mutex<Option<Vec<Emoji>>> = std::sync::Mutex::new(None);
static ASKED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

pub fn said(what: &str) {
    let asked = *ASKED.lock().unwrap();
    log::info!("STEP {what} {:?}", asked.map(|at| at.elapsed().as_millis()));
}

pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        match std::fs::read_to_string("/tmp/hako-preload")
            .unwrap_or_default()
            .trim()
        {
            "all" => drop(app.state::<State>().emoji().len()),
            "read" => *PRE.lock().unwrap() = Some(parsed().unwrap()),
            _ => {}
        }
    });
}

fn parsed() -> Result<Vec<Emoji>, String> {
    let place = bundle::resource(data::FILE).ok_or("Hako has no folder for them")?;
    let json = std::fs::read(place).map_err(|error| error.to_string())?;
    data::read(&json)
}

impl State {
    /// The first time it reads them, in some 50 ms. Not before the user asks for them: they
    /// and the font to look with take 4 MB. Not on the main thread.
    fn emoji(&self) -> &[Emoji] {
        self.emoji.get_or_init(|| {
            let started = Instant::now();
            let emoji = read().unwrap_or_else(|error| {
                log::error!("failed to read the emoji: {error}");
                Vec::new()
            });
            log::info!(
                "read {} emoji in {} ms",
                emoji.len(),
                started.elapsed().as_millis()
            );
            emoji
        })
    }
}

fn read() -> Result<Vec<Emoji>, String> {
    let pre = PRE.lock().unwrap().take();
    let mut emoji = match pre {
        Some(emoji) => emoji,
        None => parsed()?,
    };
    said("read");
    let drawing = Drawing::new();
    // Only those that came later than the oldest macOS Hako runs on, as the user waits for it.
    emoji.retain(|emoji| emoji.newer != Some(Newer::Itself) || drawing.draws(&emoji.text));
    for emoji in emoji.iter_mut().filter(|emoji| emoji.newer.is_some()) {
        if !drawing.draws(emoji.with(Tone::Medium)) {
            emoji.lose_tones();
        }
    }
    Ok(emoji)
}

/// The user asks for the emoji: shows them in the place of what the launcher shows, or hides
/// them when they show. The window with the permissions closes first, as what is taken would
/// go into it.
pub fn toggle(app: &AppHandle) {
    *ASKED.lock().unwrap() = Some(Instant::now());
    if launcher::shows(app, Screen::Emoji) {
        launcher::toggle(app, Screen::Emoji);
    } else if permissions::is_open(app) {
        permissions::close_and(app, |app| {
            launcher::show_after_a_window(app, Screen::Emoji);
        });
    } else {
        launcher::show_in_place(app, Screen::Emoji);
    }
}

/// The user chose the emoji in the launcher, which turns to them, and the window with the
/// permissions closes as in [`toggle`]. Nothing shows when they have left the launcher since.
pub fn open_from_launcher(app: &AppHandle) {
    if !launcher::shows(app, Screen::Items) {
        return;
    }
    if permissions::is_open(app) {
        permissions::close_and(app, |app| {
            launcher::show_from_items_after_a_window(app, Screen::Emoji);
        });
    } else {
        launcher::show_from_items(app, Screen::Emoji);
    }
}

/// The user goes back from the emoji to the items, which are as they were.
#[tauri::command]
pub fn leave_emoji(app: AppHandle) {
    if launcher::is_at(&app, Screen::Emoji) == Some(true) {
        launcher::show(&app, Screen::Items);
    }
}

/// What the page lists for what is typed, which is never recorded.
#[tauri::command]
pub async fn search_emoji(app: AppHandle, query: String) -> Result<Vec<Section>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<State>();
        said("search");
        let weights = state.uses.weights(usage::now());
        let found = listed(state.emoji(), &query, &weights, tone::read());
        said("listed");
        found
    })
    .await
    .map_err(|error| format!("the emoji could not be searched: {error}"))
}

/// One that the user takes, as the page shows it.
struct One(String);

impl Taken for One {
    fn name(&self) -> &'static str {
        "an emoji"
    }

    fn needed(&self) -> &'static [Permission] {
        &[Permission::ControlApps]
    }

    fn read(&mut self, _app: &AppHandle) -> Option<Put> {
        Some(Put::Contents(vec![Content::text(&self.0)]))
    }

    /// It would fill the history, and is found here again.
    fn new_text(&self) -> Option<&str> {
        None
    }

    fn done(&self, app: &AppHandle) {
        let state = app.state::<State>();
        let Some(emoji) = state.emoji().iter().find(|emoji| emoji.goes_as(&self.0)) else {
            return;
        };
        if let Err(error) = state.uses.record(&emoji.text, usage::now()) {
            log::error!("{error}");
        }
    }
}

/// The user takes the one the page shows with `text`.
#[tauri::command]
pub async fn take_emoji(app: AppHandle, text: String, how: How) -> Result<(), String> {
    taking::take(app, One(text), how).await
}
