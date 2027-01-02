//! The window of the Bots: opens it, and has its page show what goes on in
//! `talks.rs` and do what the user does in it.

mod platform;

use std::collections::HashMap;
use std::io;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError, mpsc};
use std::thread;

use hako_runner::messages::Choice;
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Request, Response, StatusCode};
use tauri::ipc::{self, Channel, InvokeBody};
use tauri::{AppHandle, Manager, UriSchemeResponder, WebviewWindow, Window, WindowEvent};

use super::attach::{self, Source};
use super::commands::Offer;
use super::conversation::question::Answer;
use super::conversation::{Item, Output};
use super::hako_bots;
use super::listing::Schedules;
use super::notices::{self, Notices};
use super::picture::asked_at;
use super::said::Part;
use super::schedules::{self, Awake};
use super::talks::{Changes, Returned, Row, Setup, Taken, Talks, Told, bot_of};
use crate::base::ai::AtWork;
use crate::base::windows::Stood;
use crate::base::{ai, copying, launcher, windows};
use crate::support::beep::beep;
use crate::support::{bundle, handover, preferences, system};

/// The label `tauri.conf.json` gives the window.
const LABEL: &str = "bots";

/// What they are called in what the next Hako is given ([`ai::Feature::name`]).
const NAME: &str = "bots";

/// The Bot whose conversation was open last, or the one of a worker of it.
const LAST_OPEN: &str = "lastBot";

#[derive(Default)]
pub struct State {
    talks: OnceLock<Talks>,
    /// What the Hako before gave, until `talks` has it.
    taken: Mutex<Option<Before>>,
    /// Whether the next Hako has all of it.
    handed_on: AtomicBool,
    /// Not where macOS has none for Hako, as `tauri dev` runs it.
    notices: OnceLock<Notices>,
    /// How often a notice was pressed.
    presses: AtomicU64,
    /// Held while the window goes to the Bot of a notice.
    going: Mutex<()>,
    /// How many presses on a notice have not opened the window yet.
    coming: AtomicUsize,
    /// Where the page hears of the Bots, while there is one.
    page: Mutex<Option<Channel<News>>>,
    /// What the user chose of what the Bots ask, by the IDs of the items.
    choosings: Mutex<HashMap<String, serde_json::Value>>,
    /// Where the window of the Hako before stood, until it is there again.
    reopens: Mutex<Option<Stood>>,
    /// The Bot or worker that the window of the Hako before showed, until the page goes to
    /// one.
    begins_with: Mutex<Option<String>>,
    /// The Bot whose settings the page is to show first.
    begins_in_setup: Mutex<Option<String>>,
}

/// What the Hako before gave, with the input and the output of Hako Bots, if that ran.
struct Before {
    given: serde_json::Value,
    pipes: Option<[OwnedFd; 2]>,
}

/// What there is of the Bots besides [`Talks`], for the next Hako. Every later one has to
/// read it, so it is only added to, with a default for each new field.
#[derive(Deserialize, Serialize)]
struct Given {
    talks: serde_json::Value,
    choosings: HashMap<String, serde_json::Value>,
    #[serde(default)]
    window: Option<Open>,
}

/// The window, while it is open.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Open {
    /// The Bot or worker whose conversation it shows. None before there is one.
    shows: Option<String>,
    stood: Stood,
}

impl State {
    /// With what the Hako before gave, of which this takes what is of the Bots. Nothing else
    /// has pipes.
    pub fn new(taken: Option<&mut handover::Taken>) -> State {
        let taken = taken.and_then(|taken| {
            let given = taken.features.remove(NAME)?;
            Some(Before {
                given,
                pipes: taken.pipes.take(),
            })
        });
        State {
            taken: Mutex::new(taken),
            ..State::default()
        }
    }

    /// Has `talks` go on with what the Hako before gave, if there was one.
    fn take_over(&self, talks: &Talks, data: &Path) {
        let Some(Before { given, pipes }) = lock(&self.taken).take() else {
            return;
        };
        match serde_json::from_value(given) {
            Ok(Given {
                talks: what,
                choosings,
                window,
            }) => {
                *lock(&self.choosings) = choosings;
                if let Some(Open { shows, stood }) = window {
                    *lock(&self.begins_with) = shows;
                    *lock(&self.reopens) = Some(stood);
                }
                let is_old = !hako_bots::is_current(data);
                talks.take_over(Taken {
                    what,
                    pipes,
                    is_old,
                });
            }
            // They end with the pipes, and the user can have them go on.
            Err(error) => {
                log::error!("cannot take over the Bots: {error}");
                if let Some(notices) = self.notices.get() {
                    notices.remove_questions();
                }
            }
        }
    }
}

/// Something about the Bot with the ID `bot`.
#[derive(Clone, Serialize)]
pub struct News {
    bot: String,
    #[serde(flatten)]
    told: Told,
}

/// What the page begins with.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Begin {
    rows: Vec<Row>,
    /// The Bot or worker to open first.
    open: Option<String>,
    /// The Bot to show the settings of, in the place of that conversation.
    setup: Option<String>,
    drafts: HashMap<String, Vec<Part>>,
    choosings: HashMap<String, serde_json::Value>,
    /// What goes back into the drafts, above what is there. The page can get one as
    /// news too, with the same number.
    returned: HashMap<String, Vec<Returned>>,
}

/// The Bots, as one of the AI features.
pub struct Feature;

impl ai::Feature for Feature {
    fn name(&self) -> &'static str {
        NAME
    }

    fn at_work(&self, app: &AppHandle) -> Option<&'static str> {
        let state = app.state::<State>();
        let is_at_work = state.talks.get().is_some_and(Talks::is_any_at_work);
        is_at_work.then_some("実行中の Bot があります")
    }

    fn who_is_at_work(&self, app: &AppHandle) -> Vec<AtWork> {
        let state = app.state::<State>();
        let rows = state.talks.get().map(Talks::at_work).unwrap_or_default();
        let bots = rows.into_iter().map(|row| AtWork {
            name: row.name,
            mark: row.mark,
        });
        bots.collect()
    }

    fn is_busy(&self, app: &AppHandle) -> bool {
        let state = app.state::<State>();
        state.talks.get().is_some_and(Talks::is_any_busy)
    }

    fn hand_on(&self, app: &AppHandle, give: ai::Give) -> ai::Handed {
        let state = app.state::<State>();
        let all = talks(app)?;
        // Before the Bots are held, which the main thread can wait for.
        let handle = app.clone();
        let stood = system::on_main_thread(app, move || windows::stands(&handle, LABEL));
        let window = stood.flatten().map(|stood| Open {
            // Until the page went to one, it is still to open with that of the Hako before.
            shows: (all.shown()).or_else(|| lock(&state.begins_with).clone()),
            stood,
        });
        all.hand_on(|talks, pipes| {
            let given = Given {
                talks,
                choosings: lock(&state.choosings).clone(),
                window: window.clone(),
            };
            let given = serde_json::to_value(given).map_err(|error| error.to_string())?;
            if let Some(notices) = state.notices.get() {
                notices.finish();
            }
            give(given, pipes)?;
            state.handed_on.store(true, Ordering::Release);
            Ok(())
        })
    }

    fn stop(&self, app: &AppHandle) {
        // First, as nothing in it does anything from now on.
        if let Some(window) = app.get_webview_window(LABEL)
            && let Err(error) = window.close()
        {
            log::error!("failed to close the window of the Bots: {error}");
        }
        // Also when nobody opened a Bot yet: what broke off before is not to go on.
        if let Ok(talks) = talks(app) {
            talks.end_all();
        }
    }
}

/// Opens the window, or brings it forward when it is open.
pub fn open(app: &AppHandle) {
    on_main_thread(app, |app| {
        windows::open(app, LABEL);
    });
}

/// Opens the window again that was open in the Hako before.
fn reopen(app: &AppHandle) {
    let stood = lock(&app.state::<State>().reopens).take();
    if let Some(stood) = stood {
        on_main_thread(app, move |app| windows::reopen(app, LABEL, &stood));
    }
}

fn on_main_thread(app: &AppHandle, open: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || open(&handle));
    if let Err(error) = asked {
        log::error!("failed to open the window of the Bots: {error}");
    }
}

/// Hears of the presses on the notices, also of the one that started Hako. That is why it
/// is before Hako runs.
pub fn hear_of_notices(app: &AppHandle) {
    if !has_notices() {
        return;
    }
    let handle = app.clone();
    notices::hear_of_presses(move |id| {
        log::info!("a notice was pressed");
        if let Some(bot) = notices::bot_of(id) {
            pressed(&handle, bot);
        }
    });
}

/// macOS has them only for an app.
fn has_notices() -> bool {
    bundle::path().is_ok()
}

/// A press on a notice, until the window is there for it.
struct Coming(AppHandle);

impl Coming {
    fn start(app: &AppHandle) -> Coming {
        app.state::<State>().coming.fetch_add(1, Ordering::Relaxed);
        Coming(app.clone())
    }
}

impl Drop for Coming {
    fn drop(&mut self) {
        let state = self.0.state::<State>();
        state.coming.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Whether the window is about to open for a notice. macOS also asks Hako to open again
/// for the press, which is not for the launcher then.
#[cfg(target_os = "macos")]
pub fn is_coming(app: &AppHandle) -> bool {
    app.state::<State>().coming.load(Ordering::Relaxed) > 0
}

/// The user pressed a notice of a Bot, which can be one from before they turned the AI
/// features off.
fn pressed(app: &AppHandle, bot: &str) {
    let press = app.state::<State>().presses.fetch_add(1, Ordering::Relaxed) + 1;
    let coming = Coming::start(app);
    let (app, bot) = (app.clone(), bot.to_owned());
    thread::spawn(move || {
        let state = app.state::<State>();
        let going = lock(&state.going);
        // The last one pressed is the one to see.
        if state.presses.load(Ordering::Relaxed) != press {
            return;
        }
        let is_on = ai::is_on(&app);
        if is_on {
            go_to(&app, &bot);
        }
        drop(going);
        // macOS brings Hako to the front for the press, a moment before or after it
        // tells of it. When that comes as Hako gets its Dock icon, the menu bar can stay
        // the one of the app before, so it has to be over by then.
        if !windows::is_any_open(&app) {
            launcher::wait_forward(&app);
        }
        on_main_thread(&app, move |app| {
            if is_on {
                windows::open(app, LABEL);
            } else {
                ai::ask(app, move |app| {
                    go_to(app, &bot);
                    open(app);
                });
            }
            drop(coming);
        });
    });
}

/// Goes to the conversation with a Bot, which is open by the time the window has the
/// keyboard: the one that was open before counts as seen otherwise. It can be gone, and
/// then there are the others.
fn go_to(app: &AppHandle, bot: &str) {
    if let Err(error) = show_bot(app, bot) {
        log::error!("failed to go to the Bot of a notice: {error}");
    }
}

/// Has the window show the conversation with a Bot, now or once it opens.
fn show_bot(app: &AppHandle, bot: &str) -> Result<(), String> {
    let talks = talks_with(app, bot)?;
    // Before the look at the page, which reads it once it is there.
    preferences::write(LAST_OPEN, &bot)?;
    *lock(&app.state::<State>().begins_with) = None;
    *lock(&app.state::<State>().begins_in_setup) = None;
    if lock(&app.state::<State>().page).is_none() {
        return Ok(());
    }
    talks.go_to(bot).map_err(|error| error.to_string())
}

/// The Bots, with this one among them.
fn talks_with<'a>(app: &'a AppHandle, bot: &str) -> Result<&'a Talks, String> {
    let talks = talks(app)?;
    let rows = talks.rows().map_err(|error| error.to_string())?;
    let is_there = rows.iter().any(|row| row.id == bot);
    if is_there {
        Ok(talks)
    } else {
        Err("it is not there".into())
    }
}

/// Opens the window with the settings of this Bot. Its conversation is not in sight there, so
/// it does not count as read.
pub fn open_setup(app: &AppHandle, bot: &str) -> Result<(), String> {
    let talks = talks_with(app, bot)?;
    let state = app.state::<State>();
    // Before the look at the page, which takes it once it is there.
    *lock(&state.begins_in_setup) = Some(bot.into());
    if lock(&state.page).is_some() {
        *lock(&state.begins_in_setup) = None;
        talks.go_to_setup(bot);
    }
    open(app);
    Ok(())
}

/// The schedules of all Bots by what tells them apart, with their names. None while the AI
/// features are off, as nothing comes of them then.
pub fn schedules(app: &AppHandle) -> Vec<(String, String)> {
    let Some(talks) = ai::is_on(app).then(|| talks(app).ok()).flatten() else {
        return Vec::new();
    };
    let rows = talks.schedule_rows(None).into_iter();
    rows.map(|(bot, row)| (format!("{bot}/{}", row.id), row.name))
        .collect()
}

/// Hako quits.
pub fn end(app: &AppHandle) {
    let state = app.state::<State>();
    if state.handed_on.load(Ordering::Acquire) {
        return;
    }
    if let Some(talks) = state.talks.get() {
        talks.write_drafts();
    }
    if let Some(notices) = state.notices.get() {
        notices.end();
    }
    if let Some(talks) = app.state::<State>().talks.get() {
        talks.end();
    }
}

/// Hako started. The conversations are to last while it does so once a year, and what broke
/// off when it ended is to be known.
pub fn start(app: &AppHandle) {
    let (took_over, may_ask) = {
        let state = app.state::<State>();
        let taken = lock(&state.taken);
        // Without Hako Bots, nobody waits for an answer.
        let may_ask = taken.as_ref().is_some_and(|taken| taken.pipes.is_some());
        (taken.is_some(), may_ask)
    };
    if has_notices() {
        let _ = app
            .state::<State>()
            .notices
            .set(Notices::start(took_over, may_ask));
    }
    let app = app.clone();
    thread::spawn(move || {
        let Ok(talks) = talks(&app) else {
            return;
        };
        if ai::is_on(&app) {
            reopen(&app);
        }
        if let Err(error) = talks.keep_all() {
            log::error!("failed to read the Bots to keep their conversations: {error}");
        }
        if !ai::is_on(&app) {
            // Hako can have ended before all of them did.
            talks.end_all();
        } else if let Err(error) = talks.tell_of_unfinished() {
            log::error!("failed to read the Bots for what broke off: {error}");
        }
        follow_clock(&app, talks);
    });
}

/// Has the Bots do what they do at set times. A full minute is soon enough for all of them,
/// and a Mac that slept through one looks once it is awake.
fn follow_clock(app: &AppHandle, talks: &Talks) {
    let mut awake = None;
    while !app.state::<State>().handed_on.load(Ordering::Acquire) {
        let is_needed = ai::is_on(app) && talks.look_at_clock();
        awake = is_needed.then(|| awake.take().unwrap_or_else(Awake::new));
        thread::sleep(schedules::to_next_minute());
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != LABEL || !matches!(event, WindowEvent::Destroyed) {
        return;
    }
    let state = window.state::<State>();
    *lock(&state.page) = None;
    if let Some(talks) = state.talks.get().cloned() {
        let app = window.app_handle().clone();
        // It waits for its turn, and this is the main thread. By then the window can
        // be there again.
        thread::spawn(move || {
            if lock(&app.state::<State>().page).is_none() {
                talks.close();
            }
        });
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn talks(app: &AppHandle) -> Result<&Talks, String> {
    let talks = &app.state::<State>().inner().talks;
    if let Some(talks) = talks.get() {
        return Ok(talks);
    }
    let folder = |found: tauri::Result<PathBuf>| {
        found.map_err(|error| record(format!("could not find a folder for the Bots: {error}")))
    };
    let (data, home) = (
        folder(app.path().app_data_dir())?,
        folder(app.path().home_dir())?,
    );
    let (handle, notified, asking) = (app.clone(), app.clone(), app.clone());
    Ok(talks.get_or_init(|| {
        let tell = move |bot: &str, told| {
            // Also in the launcher, which can be open.
            if matches!(told, Told::Schedules(_) | Told::Gone) {
                handle.state::<Schedules>().look(&handle);
            }
            if let Some(page) = &*lock(&handle.state::<State>().page) {
                let bot = bot.into();
                // The page is gone when it fails.
                let _ = page.send(News { bot, told });
            }
        };
        let notify = move |told| {
            if let Some(notices) = notified.state::<State>().notices.get() {
                notices.tell(told);
            }
        };
        let claude_code = move |got: &dyn Fn(u64, u64)| ai::claude_code(&asking, got);
        let talks = Talks::new(&data, &home, claude_code, tell, notify);
        app.state::<State>().take_over(&talks, &data);
        talks
    }))
}

fn record(error: String) -> String {
    log::error!("{error}");
    error
}

/// The page is there, and hears of the Bots from now on.
#[tauri::command]
pub async fn follow_bots(app: AppHandle, news: Channel<News>) -> Result<Begin, String> {
    let talks = talks(&app)?;
    let state = app.state::<State>();
    // Before the rows are read, so that no change of them is missed in between.
    *lock(&state.page) = Some(news);
    let rows = talks
        .rows()
        .map_err(|error| record(format!("failed to read the Bots: {error}")))?;
    let reader = talks.clone();
    thread::spawn(move || {
        if let Err(error) = reader.read_all() {
            log::error!("failed to read what the Bots said: {error}");
        }
    });
    let before = lock(&state.begins_with).take();
    // It can be gone since.
    let before = before.filter(|id| talks.has(id));
    let open = to_open(&rows, before, preferences::read(LAST_OPEN));
    let (drafts, returned) = talks.written();
    Ok(Begin {
        rows,
        open,
        setup: lock(&state.begins_in_setup)
            .take()
            .filter(|id| talks.has(id)),
        returned,
        drafts,
        choosings: lock(&state.choosings).clone(),
    })
}

/// What the window opens with: what it showed in the Hako before, or else the last Bot, or
/// the first one when that is gone too.
fn to_open(rows: &[Row], before: Option<String>, last: Option<String>) -> Option<String> {
    before.or_else(|| {
        let last = rows.iter().find(|row| Some(&row.id) == last.as_ref());
        last.or(rows.first()).map(|row| row.id.clone())
    })
}

/// The user goes to the conversation with a Bot, or with a worker, which has a name that
/// the row of its Bot gives. What else is done with a Bot is done with a worker the same.
#[tauri::command]
pub async fn open_bot(app: AppHandle, id: String) -> Result<(), String> {
    talks(&app)?.open(&id).map_err(|error| {
        record(format!(
            "failed to open the conversation with a Bot: {error}"
        ))
    })?;
    preferences::write(LAST_OPEN, &bot_of(&id))
        .inspect_err(|error| log::error!("failed to keep which Bot was open: {error}"))
}

/// The user shows the workers of a Bot in the list, or hides them.
#[tauri::command]
pub async fn expand_bot(app: AppHandle, id: String, expanded: bool) -> Result<(), String> {
    talks(&app)?.expand(&id, expanded);
    Ok(())
}

/// The mark that the next Bot gets, when the user chooses no other.
#[tauri::command]
pub async fn free_mark_for_bot(app: AppHandle) -> Result<usize, String> {
    let mark = talks(&app)?.free_mark();
    mark.map_err(|error| record(format!("failed to read the marks of the Bots: {error}")))
}

/// Makes a Bot, unless there is nothing to see in its name. The `task` is what the user
/// has it do, and can be empty.
#[tauri::command]
pub async fn make_bot(
    app: AppHandle,
    name: String,
    mark: usize,
    task: String,
) -> Result<Option<Row>, String> {
    talks(&app)?
        .make(&name, mark, &task)
        .map_err(|error| record(format!("failed to make a Bot: {error}")))
}

/// What there is to change about a Bot, besides what its row shows.
#[tauri::command]
pub async fn setup_of_bot(app: AppHandle, id: String) -> Result<Setup, String> {
    let setup = talks(&app)?.setup(&id);
    setup.map_err(|error| record(format!("failed to read what a Bot is to do: {error}")))
}

/// Changes what the user changed about a Bot, and answers with its row.
#[tauri::command]
pub async fn set_up_bot(app: AppHandle, id: String, changes: Changes) -> Result<Row, String> {
    let row = talks(&app)?.set_up(&id, changes);
    row.map_err(|error| record(format!("failed to change something about a Bot: {error}")))
}

/// The user has a schedule of a Bot wait, or go on.
#[tauri::command]
pub async fn pause_schedule(
    app: AppHandle,
    bot: String,
    id: String,
    paused: bool,
) -> Result<(), String> {
    let done = talks(&app)?.pause_schedule(&bot, &id, paused);
    done.map_err(|error| {
        record(format!(
            "failed to stop a schedule or go on with it: {error}"
        ))
    })
}

#[tauri::command]
pub async fn delete_schedule(app: AppHandle, bot: String, id: String) -> Result<(), String> {
    let done = talks(&app)?.remove_schedule(&bot, &id);
    done.map_err(|error| record(format!("failed to delete a schedule: {error}")))
}

/// Deletes a Bot. It is gone for the page at once, and the rest takes some seconds.
#[tauri::command]
pub async fn delete_bot(app: AppHandle, id: String) -> Result<(), String> {
    let talks = talks(&app)?.clone();
    thread::spawn(move || {
        if let Err(error) = talks.delete(&id) {
            log::error!("failed to delete a Bot: {error}");
        }
    });
    Ok(())
}

/// Whether the window of the Bots has the keyboard.
#[tauri::command]
pub async fn bots_in_front(app: AppHandle, in_front: bool) -> Result<(), String> {
    talks(&app)?.in_front(in_front);
    Ok(())
}

/// Says something to a Bot, which reads it when it gets to it, or at once when it
/// `answers` what the Bot waits for. False when it was not opened, and then it is not
/// said.
#[tauri::command]
pub async fn say_to_bot(
    app: AppHandle,
    id: String,
    parts: Vec<Part>,
    answers: bool,
) -> Result<bool, String> {
    let said = talks(&app)?
        .say(&id, &parts, answers)
        .map_err(|error| record(format!("failed to say something to a Bot: {error}")))?;
    let state = app.state::<State>();
    // The answer can take a while, which is when they are good for something.
    if let Some(notices) = state.notices.get().filter(|_| said) {
        notices.ask();
    }
    Ok(said)
}

/// The items of the conversation before the one with the ID `before`.
#[tauri::command]
pub async fn earlier_with_bot(
    app: AppHandle,
    id: String,
    before: String,
) -> Result<Vec<Item>, String> {
    Ok(talks(&app)?.earlier(&id, &before))
}

/// The user answers what the Bot waits for.
#[tauri::command]
pub async fn answer_bot(
    app: AppHandle,
    id: String,
    question: String,
    answer: Answer,
) -> Result<(), String> {
    talks(&app)?.answer(&id, &question, &answer);
    Ok(())
}

/// Keeps what the user filled in so far for an MCP server, as long as it asks.
#[tauri::command]
pub async fn keep_filled(
    app: AppHandle,
    id: String,
    question: String,
    filled: serde_json::Value,
) -> Result<(), String> {
    talks(&app)?.fill(&id, &question, &filled);
    Ok(())
}

/// Opens the page that an MCP server asks the user to open.
#[tauri::command]
pub async fn open_page_of_question(
    app: AppHandle,
    id: String,
    question: String,
) -> Result<(), String> {
    let talks = talks(&app)?;
    // It can be over since.
    let Some(page) = talks.page(&id, &question) else {
        return Ok(());
    };
    // The error has the address in it, which is not for the record.
    if system::open_address(&page).is_err() {
        let error = "macOS could not open the page of an MCP server";
        return Err(record(error.into()));
    }
    talks.opened(&id, &question);
    Ok(())
}

/// What came out of a step in the conversation, none when there is nothing to show.
#[tauri::command]
pub async fn output_of_step(
    app: AppHandle,
    id: String,
    step: String,
) -> Result<Option<Output>, String> {
    Ok(talks(&app)?.output(&id, &step))
}

/// What to offer for what was typed after a `/`, at the start of the text or not.
#[tauri::command]
pub async fn commands_of_bot(
    app: AppHandle,
    id: String,
    typed: String,
    first: bool,
) -> Result<Vec<Offer>, String> {
    let commands = talks(&app)?.commands(&id);
    Ok(commands.find(&typed, first).into_iter().cloned().collect())
}

/// Keeps what the user has written and not sent. What came back up to the number `took` is
/// in it now.
#[tauri::command]
pub async fn keep_draft(
    app: AppHandle,
    id: String,
    draft: Option<Vec<Part>>,
    took: Option<u64>,
) -> Result<(), String> {
    let talks = talks(&app)?;
    let draft = draft.unwrap_or_default();
    let is_empty = draft.is_empty();
    talks.write_draft(&id, draft, took);
    if is_empty {
        talks.is_empty(&id);
    }
    Ok(())
}

/// Keeps what the user chose so far, until Hako quits. It is also shown with what
/// was not answered.
#[tauri::command]
pub async fn keep_choosing(
    app: AppHandle,
    item: String,
    asked: serde_json::Value,
) -> Result<(), String> {
    lock(&app.state::<State>().choosings).insert(item, asked);
    Ok(())
}

/// Stops the answer of a Bot, and gives back what it did not read.
#[tauri::command]
pub async fn stop_bot(app: AppHandle, id: String) -> Result<(), String> {
    let stopped = talks(&app)?.stop(&id);
    stopped.map_err(|error| record(format!("failed to stop a Bot: {error}")))
}

/// Has a Bot go on that something kept from it.
#[tauri::command]
pub async fn go_on_with_bot(app: AppHandle, id: String) -> Result<(), String> {
    let asked = talks(&app)?.go_on(&id);
    asked.map_err(|error| record(format!("failed to have a Bot go on: {error}")))
}

/// Opens the settings that keep a Bot from going on.
#[tauri::command]
pub async fn open_settings_of_bot(app: AppHandle, id: String) -> Result<(), String> {
    match talks(&app)?.unread_settings(&id) {
        Some(file) => system::open_file(&file).map_err(record),
        None => Ok(()),
    }
}

/// Has a Bot read all of its queue at once.
#[tauri::command]
pub async fn read_queue_now(app: AppHandle, id: String) -> Result<(), String> {
    let asked = talks(&app)?.read_now(&id);
    asked.map_err(|error| record(format!("failed to have a Bot read its queue: {error}")))
}

/// Takes one text out of the queue of a Bot. The user gets it `back`, or drops it.
#[tauri::command]
pub async fn take_out_of_queue(
    app: AppHandle,
    id: String,
    said: String,
    back: bool,
) -> Result<(), String> {
    let asked = talks(&app)?.take_out(&id, &said, back);
    asked.map_err(|error| record(format!("failed to take something out of a queue: {error}")))
}

/// Chooses the model of a Bot and how much effort it makes.
#[tauri::command]
pub async fn choose_for_bot(app: AppHandle, id: String, choice: Choice) -> Result<(), String> {
    talks(&app)?.choose(&id, choice);
    Ok(())
}

/// Copies code or an output in the conversation with a Bot, and says whether it did.
#[tauri::command]
pub fn copy_from_bot(app: AppHandle, text: String) -> bool {
    let copied = copying::copy(&app, &text);
    if !copied {
        log::error!("macOS did not take what was copied from a Bot");
    }
    copied
}

/// The URLs of the files that the user just pasted. On the main thread, as every command
/// that is not `async`.
#[tauri::command]
pub fn pasted_files() -> Vec<String> {
    attach::platform::copied()
}

/// The URLs of the files that the user just dropped.
#[tauri::command]
pub fn dropped_files() -> Vec<String> {
    attach::platform::dropped()
}

/// Has the user choose files and folders, and gives their URLs.
#[tauri::command]
pub async fn choose_files(app: AppHandle, window: WebviewWindow) -> Result<Vec<String>, String> {
    let (tell, told) = mpsc::channel();
    let shown = system::on_main_thread(&app, move || {
        platform::choose_files(&window, move |urls| {
            // The page waits for it, unless it is gone.
            let _ = tell.send(urls);
        })
    });
    shown
        .unwrap_or(Ok(()))
        .map_err(|error| record(format!("failed to have files chosen: {error}")))?;
    let chosen = tauri::async_runtime::spawn_blocking(move || told.recv());
    Ok(chosen.await.ok().and_then(Result::ok).unwrap_or_default())
}

/// The file or folder of a URL, as a part of what the user says. None when nothing tells
/// where it is.
#[tauri::command]
pub async fn attach_file(app: AppHandle, url: String) -> Result<Option<Part>, String> {
    attached(&app, Some(Source::Url(url)), |_| Ok(None)).await
}

/// The same for what is in a file that is nowhere, which is the body of the request. Its
/// name and the ID of the Bot are in the headers.
#[tauri::command]
pub async fn attach_data(
    app: AppHandle,
    request: ipc::Request<'_>,
) -> Result<Option<Part>, String> {
    let InvokeBody::Raw(data) = request.body() else {
        return Ok(None);
    };
    let header = |name: &str| {
        let value = request.headers().get(name)?.to_str().ok()?;
        Some(percent_decode_str(value).decode_utf8_lossy().into_owned())
    };
    let (Some(bot), Some(name)) = (header("bot"), header("name")) else {
        return Ok(None);
    };
    let file = data.clone();
    let source = attach::is_of_image(Path::new(&name)).then(|| Source::Data(data.clone()));
    attached(&app, source, move |talks| {
        talks.keep_file(&bot, &name, &file).map(Some)
    })
    .await
}

/// `or` is for what is no image and has no file. Without a source there is nothing to
/// look at.
async fn attached(
    app: &AppHandle,
    source: Option<Source>,
    or: impl FnOnce(&Talks) -> io::Result<Option<Part>> + Send + 'static,
) -> Result<Option<Part>, String> {
    let talks = talks(app)?.clone();
    // It waits for a process.
    let found = tauri::async_runtime::spawn_blocking(move || {
        let part = match source {
            Some(source) => talks.attach(attach::look(source)?)?,
            None => None,
        };
        part.map_or_else(|| or(&talks), |part| Ok(Some(part)))
    });
    let found = found.await.map_err(io::Error::other).flatten();
    found.map_err(|error| record(format!("failed to attach something: {error}")))
}

/// Gives the page the image that it asks for at an address.
pub fn serve_picture(app: &AppHandle, request: &Request<Vec<u8>>, responder: UriSchemeResponder) {
    let id = asked_at(request.uri().path()).map(String::from);
    let app = app.clone();
    // It is read from the disk.
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<State>();
        let picture = id.and_then(|id| state.talks.get()?.picture(&id));
        let response = match picture {
            Some((form, data)) => Response::builder()
                .header(CONTENT_TYPE, form)
                .header(CACHE_CONTROL, "no-store")
                .body(data),
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Vec::new()),
        };
        responder.respond(response.expect("a status and headers that are known are fine"));
    });
}

/// Shows a file or folder in the Finder that the user gave to a Bot. The alert sounds
/// when it is gone, as nothing else says so.
#[tauri::command]
pub fn show_file(app: AppHandle, path: PathBuf) {
    // A disk that is far away can take long to answer.
    tauri::async_runtime::spawn_blocking(move || {
        let is_there = path.exists();
        system::on_main_thread(&app, move || {
            if is_there {
                system::show_in_finder(&path);
            } else {
                beep();
            }
        });
    });
}

/// Opens a link in what a Bot said in the browser of the user.
#[tauri::command]
pub fn open_link(address: String) {
    if !is_for_a_browser(&address) {
        log::error!("a link of a Bot is not for a browser");
        return;
    }
    // The error has the address in it, which is not for the record.
    if system::open_address(&address).is_err() {
        log::error!("macOS could not open a link of a Bot");
    }
}

/// Any other address could have an app do something, as `x-apple.systempreferences:`
/// does, or open a file.
fn is_for_a_browser(address: &str) -> bool {
    let start = address.split_once("://").map(|(scheme, _)| scheme);
    start.is_some_and(|scheme| {
        ["http", "https"]
            .iter()
            .any(|web| scheme.eq_ignore_ascii_case(web))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::bots::conversation::{Change, Outcome, What};
    use crate::features::bots::talks::{Now, Runs};

    #[test]
    fn opens_only_what_is_for_a_browser() {
        for address in ["https://a.example/b?c=d", "HTTP://a.example"] {
            assert!(is_for_a_browser(address), "{address}");
        }
        for address in [
            "file:///Applications/Calculator.app",
            "x-apple.systempreferences:com.apple.preference",
            "javascript:alert(1)",
            "vscode://a",
            "httpsx://a",
            "/etc",
            "",
        ] {
            assert!(!is_for_a_browser(address), "{address}");
        }
    }

    #[test]
    fn opens_with_what_was_open_before_and_else_with_the_last_bot() {
        let row = |id: &str| Row {
            id: id.into(),
            name: "a".into(),
            mark: 0,
            says: String::new(),
            asks: false,
            unread: false,
            at_work: false,
            workers: Vec::new(),
            expanded: false,
        };
        let rows = [row("a"), row("b")];
        let open = |before: Option<&str>, last: Option<&str>| {
            to_open(&rows, before.map(Into::into), last.map(Into::into))
        };
        assert_eq!(open(Some("b/w1"), Some("b")).as_deref(), Some("b/w1"));
        assert_eq!(open(None, Some("b")).as_deref(), Some("b"));
        assert_eq!(open(None, Some("c")).as_deref(), Some("a"));
        assert_eq!(open(None, None).as_deref(), Some("a"));
        assert_eq!(to_open(&[], None, Some("b".into())), None);
    }

    /// Hako 0.33.0 and those before did not give the window.
    #[test]
    fn takes_over_from_a_hako_that_does_not_tell_of_the_window() {
        let given = serde_json::json!({ "talks": {}, "choosings": {} });
        let given: Given = serde_json::from_value(given).unwrap();
        assert_eq!(given.window, None);
    }

    #[test]
    fn gives_the_next_hako_the_window_as_it_is() {
        let window = serde_json::json!({
            "shows": "a/w1",
            "stood": { "frame": null, "among": "inFront" },
        });
        let read: Open = serde_json::from_value(window.clone()).unwrap();
        assert_eq!(read.shows.as_deref(), Some("a/w1"));
        assert_eq!(serde_json::to_value(read).unwrap(), window);
    }

    #[test]
    fn gives_the_page_what_it_knows() {
        let item = |what| Item {
            id: "1".into(),
            at: None,
            what,
        };
        let end = crate::features::bots::conversation::End {
            at: Some("2026-12-24T00:00:00Z".into()),
            outcome: Outcome::NotRun,
            created: false,
            added: 1,
            removed: 0,
            output: false,
        };
        let step = What::Step {
            tool: crate::features::bots::conversation::Tool::SearchWeb { query: "a".into() },
            end: Some(end),
        };
        let news = |told| {
            let bot = "b".into();
            serde_json::to_value(News { bot, told }).unwrap()
        };
        assert_eq!(
            news(Told::Changed(vec![
                Change::Add {
                    item: item(step),
                    before: None
                },
                Change::Written,
            ])),
            serde_json::json!({
                "bot": "b",
                "type": "changed",
                "value": [
                    { "type": "add", "value": { "before": null, "item": {
                        "id": "1", "at": null, "what": {
                            "type": "step",
                            "tool": { "type": "searchWeb", "query": "a" },
                            "end": {
                                "at": "2026-12-24T00:00:00Z", "outcome": "notRun",
                                "created": false, "added": 1, "removed": 0, "output": false,
                            },
                        },
                    } } },
                    { "type": "written" },
                ],
            })
        );
        assert_eq!(
            news(Told::Commands),
            serde_json::json!({ "bot": "b", "type": "commands" })
        );
        assert_eq!(
            news(Told::Now(super::super::talks::State::Working)),
            serde_json::json!({ "bot": "b", "type": "now", "value": { "type": "working" } })
        );
        assert_eq!(
            news(Told::GoTo),
            serde_json::json!({ "bot": "b", "type": "goTo" })
        );
        assert_eq!(
            news(Told::Answered),
            serde_json::json!({ "bot": "b", "type": "answered" })
        );
        let back = Returned {
            number: 1,
            parts: vec!["a".into()],
        };
        assert_eq!(
            news(Told::Returned(back)),
            serde_json::json!({ "bot": "b", "type": "returned", "value": {
                "number": 1, "parts": [{ "type": "text", "value": "a" }],
            } })
        );
        let runs = Runs {
            now: Some(Now {
                model: "m".into(),
                effort: None,
            }),
            ..Runs::default()
        };
        assert_eq!(
            news(Told::Runs(runs))["value"],
            serde_json::json!({
                "chosen": { "model": null, "effort": null },
                "now": { "model": "m", "effort": null },
                "models": [],
            })
        );
    }
}
