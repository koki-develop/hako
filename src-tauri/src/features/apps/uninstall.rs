//! Uninstalling an app from the launcher: its files are shown on a screen of their own
//! first, and go to the Trash once the user agrees. Which files those are is in
//! `leftovers`, `zap` and `homebrew`, in which order they go in `removing`, what the page shows
//! in `going`, and what only macOS can do in `platform`.

mod going;
mod homebrew;
mod leftovers;
mod platform;
mod removing;
mod zap;

use std::cell::{Cell, OnceCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use super::{running, scan};
use crate::base::items::{self, Action, Item};
use crate::base::launcher::{self, Screen, WINDOW_LABEL};
use crate::base::permissions;
use crate::support::bundle;
use crate::support::search::Searchable;
use going::{App, Desk, Files, Going, Launcher, Next, View};
use leftovers::{Known, Leftover, Leftovers, Registry, Stays};
use removing::{Ended, Mac, Refusal};
use zap::Cask;

/// Tells the webview that there is something else to show of the app.
const CHANGED_EVENT: &str = "uninstall-changed";

/// How long the page waits for the sizes before it shows the files without them.
const SIZES_WAIT: Duration = Duration::from_millis(300);

/// How long the app itself is looked at for its size.
const WHOLE_LIMIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct State {
    desk: Mutex<Desk>,
    /// Held while files are moved: one app after the other.
    moving: Mutex<()>,
    /// How many apps are on their way.
    busy: AtomicUsize,
}

fn desk(app: &AppHandle) -> MutexGuard<'_, Desk> {
    app.state::<State>()
        .inner()
        .desk
        .lock()
        .expect("what is being uninstalled is never poisoned")
}

/// Whether the app at `path` can be uninstalled. What comes with macOS cannot, wherever
/// a link leads to it from, and of an app that is a link only the link would go.
pub fn is_possible(path: &Path) -> bool {
    !path.is_symlink() && fs::canonicalize(path).is_ok_and(|place| !place.starts_with("/System"))
}

/// Whether files are being moved, or an app is to quit for that.
pub fn is_busy(app: &AppHandle) -> bool {
    app.state::<State>().busy.load(Ordering::Relaxed) > 0
}

/// Looks for the files of the app at `path` and has the launcher show them, or opens the
/// window with the permission for it when that is missing. Called on the main thread.
pub fn open(handle: &AppHandle, path: &Path, item: &Item) {
    let number = desk(handle).ask();
    let runs = !processes(path).is_empty();
    // What was given is taken as given still, so that the user does not wait. It is asked
    // again before anything is done.
    let is_permitted = permissions::are_given(handle, Action::Uninstall.needs());
    let handle = handle.clone();
    let path = path.to_owned();
    let (name, icon) = (item.name().to_owned(), item.icon().to_owned());
    thread::spawn(move || {
        if !(is_permitted || is_permitted_now(&handle)) {
            return on_main_thread(&handle, move |handle| {
                if desk(handle).is_asked(number) {
                    permissions::open(handle, Action::Uninstall.needs());
                }
            });
        }
        let started = Instant::now();
        let app = App {
            known: read(&path),
            identity: removing::identity(&path),
            name,
            icon,
            runs,
        };
        let Some(home) = home(&handle) else {
            return;
        };
        let finder = Finder::new(home);
        let files = find(&app.known, &finder);
        let found = files.all.len();
        if !desk(&handle).open(number, app.clone(), files.clone()) {
            return;
        }

        let (tell, measured) = mpsc::channel();
        let measuring = handle.clone();
        thread::spawn(move || {
            let files = measure(&app.known, &files);
            log::info!(
                "{} goes with {} of {found} files, looked at in {} ms",
                app.known.path.display(),
                files.all.len(),
                started.elapsed().as_millis()
            );
            let is_shown = desk(&measuring).measured(number, files);
            // Nobody waits any more when it took long.
            let _ = tell.send(());
            if is_shown {
                changed(&measuring);
            }
        });
        let _ = measured.recv_timeout(SIZES_WAIT);

        on_main_thread(&handle, move |handle| {
            // Not when the user went back, or hid the launcher, meanwhile.
            let is_wanted = {
                let desk = desk(handle);
                desk.is_at(number) && desk.is_asked(number)
            };
            if is_wanted && launcher::is_at(handle, Screen::Items) == Some(true) {
                launcher::show_from_items(handle, Screen::Uninstall);
            }
        });
    });
}

/// Whether the user lets Hako have the Finder move files now. Not on the main thread.
fn is_permitted_now(app: &AppHandle) -> bool {
    permissions::read_now(app, Action::Uninstall.needs())
}

fn read(path: &Path) -> Known {
    Known {
        path: path.to_owned(),
        identifier: scan::identifier(path),
        names: scan::names(path),
        helpers: leftovers::helpers(path),
    }
}

/// Where the files of an app are looked for, and what is known of the other apps.
struct Finder {
    home: PathBuf,
    casks: Vec<Cask>,
    /// The apps there are now, as macOS may not know one of them.
    others: Vec<Known>,
}

impl Finder {
    fn new(home: PathBuf) -> Finder {
        let casks = read_casks().unwrap_or_else(|error| {
            log::error!("failed to read what the casks tell of apps: {error}");
            Vec::new()
        });
        let others = scan::places(&scan::locations(Some(&home)))
            .into_iter()
            .map(|path| Known {
                names: scan::names(&path),
                path,
                ..Known::default()
            })
            .collect();
        Finder {
            home,
            casks,
            others,
        }
    }

    /// The files of the app, by their names alone.
    fn look(&self, app: &Known, gone: bool) -> Leftovers {
        let mut found = leftovers::of(app, &self.home, &Installed, gone);
        found.others.extend(zap::of(
            app,
            &self.home,
            &self.casks,
            &self.others,
            &Installed,
            gone,
        ));
        found
    }
}

/// The table that comes with Hako (`casks/generate.ts`).
fn read_casks() -> Result<Vec<Cask>, String> {
    let place = bundle::resource("casks/casks.json").ok_or("Hako has no folder for it")?;
    let text = fs::read(place).map_err(|error| error.to_string())?;
    serde_json::from_slice(&text).map_err(|error| error.to_string())
}

fn find(app: &Known, finder: &Finder) -> Files {
    let found = finder.look(app, false);
    let record = homebrew::record_of(&app.path, &homebrew::CASKROOMS.map(Path::new));
    let all = std::iter::once(&app.path)
        .chain(&found.agents)
        .chain(&found.others)
        .chain(&record)
        .map(|place| Leftover {
            place: place.clone(),
            size: None,
        })
        .collect();
    Files {
        all,
        agents: found.agents,
        measured: false,
    }
}

/// The files with what they take, without those that have to stay.
fn measure(app: &Known, files: &Files) -> Files {
    let all: Vec<Leftover> = files
        .all
        .iter()
        .filter_map(|file| {
            measured(app, &file.place)
                .inspect_err(|why| leave(&file.place, *why))
                .ok()
        })
        .collect();
    let is_there = |agent: &&PathBuf| all.iter().any(|file| file.place == **agent);
    Files {
        agents: files.agents.iter().filter(is_there).cloned().collect(),
        all,
        measured: true,
    }
}

fn measured(app: &Known, place: &Path) -> Result<Leftover, Stays> {
    if place == app.path || is_record(place) {
        return Ok(leftovers::whole(place, WHOLE_LIMIT));
    }
    // Nothing is found for an app without an identifier.
    leftovers::measured(place, app.identifier.as_deref().unwrap_or_default())
}

fn leave(place: &Path, why: Stays) {
    log::info!("left {}: {why:?}", place.display());
}

/// Whether Homebrew keeps it.
fn is_record(place: &Path) -> bool {
    homebrew::CASKROOMS
        .iter()
        .any(|caskroom| place.starts_with(caskroom))
}

/// The app that is being uninstalled, as the page shows it.
#[tauri::command]
pub fn read_uninstall(app: AppHandle) -> Option<View> {
    let home = home(&app)?;
    desk(&app).now().map(|going| View::of(going, &home))
}

/// The user agreed: the app quits, and goes to the Trash with its files.
#[tauri::command]
pub fn uninstall(app: AppHandle, by_force: bool) {
    let going = {
        let mut desk = desk(&app);
        desk.runs(|path| !processes(path).is_empty());
        desk.go_on(by_force)
    };
    let Some(going) = going else {
        return;
    };
    changed(&app);
    let state = app.state::<State>();
    state.busy.fetch_add(1, Ordering::Relaxed);
    let handle = app.clone();
    thread::spawn(move || {
        let ended = {
            let state = handle.state::<State>();
            let _one_after_the_other = state.moving.lock();
            // Before the app quits for nothing: the user may have taken it back. And they
            // may have called it off while another app was waited for.
            if going.is_called_off() || is_permitted_now(&handle) {
                remove(&handle, &going, by_force)
            } else {
                on_main_thread(&handle, |handle| {
                    permissions::open(handle, Action::Uninstall.needs());
                });
                Ended::Forbidden
            }
        };
        let state = handle.state::<State>();
        state.busy.fetch_sub(1, Ordering::Relaxed);
        on_main_thread(&handle, move |handle| end(handle, going, ended));
    });
}

/// The user goes back to the items, which are as they were, or closed the actions before
/// the page turned from there.
#[tauri::command]
pub fn leave_uninstall(app: AppHandle) {
    desk(&app).call_off();
    if launcher::is_at(&app, Screen::Uninstall) == Some(true) {
        launcher::show(&app, Screen::Items);
    }
}

/// The screen of the launcher for an app to uninstall.
pub struct InTheLauncher;

impl launcher::Part for InTheLauncher {
    fn turns(&self, app: &AppHandle, to: Screen, _round: u64) {
        if to != Screen::Uninstall {
            desk(app).turn_away();
        }
    }

    /// What stayed of an app can be shown now.
    fn hidden(&self, app: &AppHandle) {
        if !desk(app).take_later() {
            return;
        }
        let app = app.clone();
        // Off the main thread and back, as the launcher is still being hidden.
        thread::spawn(move || {
            on_main_thread(&app, |app| launcher::show(app, Screen::Uninstall));
        });
    }
}

fn remove(handle: &AppHandle, going: &Going, by_force: bool) -> Ended {
    let app = &going.app.known;
    let shown = app.path.display();
    log::info!("uninstalling {shown}, by force: {by_force}");
    let Some(home) = home(handle) else {
        return Ended::AppStays("Hako does not know the home folder".to_owned());
    };
    // Another app may have come since the files were shown, or something been put in one.
    // It is asked once the app is gone, which may take until the user typed a password.
    let finder = OnceCell::new();
    let ours = |place: &Path| {
        let finder = finder.get_or_init(|| Finder::new(home.clone()));
        let found = finder.look(app, true);
        let is_ours = is_record(place)
            || found
                .agents
                .iter()
                .chain(&found.others)
                .any(|one| one == place);
        let looked_at = match is_ours {
            true => measured(app, place).map(|_| ()),
            false => Err(Stays::Shared),
        };
        looked_at.inspect_err(|why| leave(place, *why)).is_ok()
    };
    let ended = removing::remove(
        &Real {
            app: handle,
            number: going.number(),
            front: Cell::default(),
        },
        &going.shown(),
        by_force,
        || going.is_called_off(),
        || {
            let moves = desk(handle).moves(going);
            changed(handle);
            moves
        },
        ours,
    );
    match &ended {
        Ended::Moved { left } => {
            log::info!("moved {shown} to the Trash, {} files stayed", left.len());
            for place in left {
                log::error!("failed to move {} to the Trash", place.display());
            }
        }
        Ended::AppStays(why) => log::error!("failed to move {shown} to the Trash: {why}"),
        Ended::StillRuns => log::info!("{shown} did not quit"),
        Ended::Gone => log::info!("{shown} is gone already"),
        Ended::Forbidden | Ended::CalledOff | Ended::Cancelled => {
            log::info!("uninstalling {shown} was called off")
        }
    }
    ended
}

/// Shows how it ended. Called on the main thread.
fn end(handle: &AppHandle, going: Going, ended: Ended) {
    if let (Ended::Moved { .. }, Some(path)) = (&ended, going.app.known.path.to_str()) {
        super::hotkeys::on_uninstalled(handle, path);
    }
    let launcher = match launcher::is_at(handle, Screen::Uninstall) {
        None => Launcher::Hidden,
        Some(true) => Launcher::AtIt,
        Some(false) => Launcher::Elsewhere,
    };
    let next = desk(handle).end(going, ended, launcher);
    match next {
        Next::Nothing => {}
        Next::Tell => changed(handle),
        Next::HideLauncher => launcher::hide(handle),
        Next::ShowLauncher => launcher::show(handle, Screen::Uninstall),
    }
    // The app is out of the list.
    items::refresh(handle);
}

/// The apps macOS knows of on this Mac.
struct Installed;

impl Registry for Installed {
    fn places(&self, identifier: &str) -> Vec<PathBuf> {
        crate::support::icon::with_pool(|| super::platform::places(identifier))
    }
    fn is_read_only(&self, place: &Path) -> bool {
        platform::is_read_only(place)
    }
}

/// The processes of the app, and then of its helpers. Called on the main thread.
fn processes(app: &Path) -> Vec<i32> {
    let running = super::platform::running();
    let mut processes = super::running_as(app, &running);
    processes.extend(running::helpers(app, &processes, &running));
    running::ids(&processes)
}

/// How often it is looked whether an app came to the front.
const LOOKS_IN_FRONT: usize = 10;

/// The Mac Hako runs on.
struct Real<'a> {
    app: &'a AppHandle,
    /// The number of the app that is uninstalled.
    number: u64,
    /// The process of the app that was in front as the app was asked to quit.
    front: Cell<Option<i32>>,
}

impl Real<'_> {
    /// Asks on the main thread.
    fn on_main_thread<Answer: Default + Send + 'static>(
        &self,
        ask: impl FnOnce(&AppHandle) -> Answer + Send + 'static,
    ) -> Answer {
        let (tell, told) = mpsc::channel();
        on_main_thread(self.app, move |app| {
            // The one who asked waits for it.
            let _ = tell.send(ask(app));
        });
        told.recv().unwrap_or_default()
    }
}

impl Mac for Real<'_> {
    fn processes(&self, app: &Path) -> Vec<i32> {
        let app = app.to_owned();
        self.on_main_thread(move |_| processes(&app))
    }

    fn quit(&self, processes: &[i32], by_force: bool) {
        self.front
            .set(self.on_main_thread(|_| super::platform::in_front()));
        for &process in processes {
            super::platform::quit(process, by_force);
        }
    }

    fn bring_forward(&self, processes: &[i32]) -> bool {
        let (front, stay, number) = (self.front.get(), processes.to_vec(), self.number);
        let (is_over, asked) = self.on_main_thread(move |app| {
            if launcher::is_visible() == Some(true) && !is_watched(app, number) {
                return (false, Vec::new());
            }
            if super::platform::in_front() != front {
                return (true, Vec::new());
            }
            // Those of the menu bar and helpers have no window to answer, so the launcher
            // goes on and says that they did not quit.
            let asked: Vec<i32> = stay
                .into_iter()
                .filter(|&process| super::platform::is_in_dock(process))
                .collect();
            // The app itself last, which its helpers come after.
            asked
                .iter()
                .rev()
                .for_each(|&process| super::platform::bring_forward(process));
            (true, asked)
        });
        if asked.is_empty() {
            return is_over;
        }
        for _ in 0..LOOKS_IN_FRONT {
            thread::sleep(removing::LOOK_EVERY);
            let asked = asked.clone();
            let is_there = self.on_main_thread(move |app| {
                let is_there = super::platform::in_front().is_some_and(|one| asked.contains(&one));
                // It may have been in front all along, with the launcher over it.
                if is_there && is_watched(app, number) {
                    launcher::hide(app);
                }
                is_there
            });
            if is_there {
                break;
            }
        }
        true
    }

    fn is_watched(&self) -> bool {
        let number = self.number;
        self.on_main_thread(move |app| is_watched(app, number))
    }

    fn runs(&self, processes: &[i32]) -> bool {
        processes.iter().any(|&process| platform::runs(process))
    }

    fn wait(&self, time: Duration) {
        thread::sleep(time);
    }

    fn unload(&self, agents: &[PathBuf]) {
        platform::unload(agents);
    }

    fn trash(&self, places: &[PathBuf]) -> Result<(), Refusal> {
        for place in places {
            log::info!("asking the Finder to move {} to the Trash", place.display());
        }
        platform::trash(places)
            .inspect_err(|error| log::info!("the Finder did not move them: {error:?}"))
    }
}

/// Whether the launcher shows how far the app is that was asked for as `number`. Called on
/// the main thread.
fn is_watched(app: &AppHandle, number: u64) -> bool {
    launcher::is_at(app, Screen::Uninstall) == Some(true) && desk(app).is_at(number)
}

fn home(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .home_dir()
        .inspect_err(|error| log::error!("failed to find the home folder: {error}"))
        .ok()
}

fn on_main_thread(app: &AppHandle, then: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || then(&handle)) {
        log::error!("failed to go on with uninstalling an app: {error}");
    }
}

/// Tells the webview that the app is shown otherwise.
fn changed(app: &AppHandle) {
    if let Err(error) = app.emit_to(WINDOW_LABEL, CHANGED_EVENT, ()) {
        log::error!("failed to tell the webview of the app being uninstalled: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn leaves_what_comes_with_macos_and_what_is_a_link() {
        let folder = Folder::new();
        let app = folder.join("Tool.app");
        fs::create_dir(&app).unwrap();
        assert!(is_possible(&app));
        assert!(!is_possible(&folder.join("Gone.app")));

        let link = folder.join("Link.app");
        std::os::unix::fs::symlink(&app, &link).unwrap();
        assert!(!is_possible(&link));
    }
}
