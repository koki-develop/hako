//! Updating Hako: looking for a newer version, at the start, every few hours
//! and when the user asks, downloading it, putting it in the place of this one
//! and opening it, once Hako is not in use or the user wants it. What to do and
//! show when is decided in `updates/status.rs`, and whether Hako is in use in
//! `updates/in_use.rs`.
//!
//! The official updater plugin looks, downloads and replaces the app. It takes
//! only what is signed with the key whose public half is in `tauri.conf.json`,
//! which also says where it looks.

mod in_use;
mod platform;
mod status;

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{launcher, tray, windows};
use in_use::Signs;
use platform::{Choice, Dialog};
use status::{Answer, Look, Release};

pub use status::{Icon, Shown};

/// What Hako is started with when it takes the place of an older one.
const UPDATED_ARG: &str = "--updated";

/// How often Hako checks whether it is time to look. It goes by the clock and
/// not by a wait as long as the interval, which would stand still while the
/// Mac sleeps.
const CLOCK: Duration = Duration::from_secs(60);
/// How often Hako checks whether it is in use while a newer one waits.
const WAITING_CLOCK: Duration = Duration::from_secs(10);

/// A connection that takes longer, or sends nothing for as long, has failed.
/// There is no limit on the whole download, which may be slow.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// The archive of the app, kept in memory until it is put in place.
type Download = Arc<Vec<u8>>;
type Status = status::Status<Update, Download>;
type Step = status::Step<Update, Download>;

pub struct State(Mutex<Status>);

impl State {
    /// Never held while something waits for the main thread, which takes it
    /// too.
    fn lock(&self) -> MutexGuard<'_, Status> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn plugin() -> impl tauri::plugin::Plugin<Wry> {
    tauri_plugin_updater::Builder::new().build()
}

/// Whether this Hako has just taken the place of an older one, given the
/// arguments it was started with.
pub fn started_by_update(mut args: impl Iterator<Item = String>) -> bool {
    args.any(|arg| arg == UPDATED_ARG)
}

/// Looks for a newer Hako now and from here on, and updates to it while Hako is
/// not in use. The menu bar icon is there by then.
pub fn start(app: &AppHandle) {
    app.manage(State(Mutex::new(Status::new(SystemTime::now()))));
    let app = app.clone();
    thread::spawn(move || {
        loop {
            if app.state::<State>().lock().look_when_due(SystemTime::now()) {
                look(&app);
            }
            update_by_itself(&app);
            let waiting = app.state::<State>().lock().is_waiting();
            thread::sleep(if waiting { WAITING_CLOCK } else { CLOCK });
        }
    });
}

/// The user asks whether there is a newer Hako, and is told either way.
pub fn ask(app: &AppHandle) {
    let look_for = app.state::<State>().lock().ask();
    refresh(app);
    let app = app.clone();
    match look_for {
        Look::Go => {
            thread::spawn(move || {
                look(&app);
                update_by_itself(&app);
            });
        }
        Look::Known(answer) => {
            thread::spawn(move || tell(&app, answer));
        }
        Look::No => {}
    }
}

/// The user wants the newer Hako.
pub fn update(app: &AppHandle) {
    let step = {
        let state = app.state::<State>();
        let mut status = state.lock();
        let before = status.shown().icon;
        let step = status.update();
        // Before the lock goes, as `carry_out` stops the icon once the update
        // is over, which a step on its way can bring about at any time.
        if before != Icon::Updating && status.shown().icon == Icon::Updating {
            tray::start_moving(app);
        }
        step
    };
    refresh(app);
    if let Some(step) = step {
        let app = app.clone();
        thread::spawn(move || carry_out(&app, step));
    }
}

/// Takes the steps that can be taken now without the user. Whether Hako is in
/// use is asked before each of them.
fn update_by_itself(app: &AppHandle) {
    while let Some(step) = step_by_itself(app) {
        carry_out(app, step);
    }
}

fn step_by_itself(app: &AppHandle) -> Option<Step> {
    let state = app.state::<State>();
    if !state.lock().is_waiting() {
        return None;
    }
    let in_use = in_use::in_use(&Signs {
        launcher_shown: launcher::is_shown(app),
        window_open: windows::is_any_open(app),
        untouched: platform::untouched(),
        desktop_on_screen: platform::is_desktop_on_screen(),
    });
    let can_replace = can_replace();
    let (step, icon) = {
        let mut status = state.lock();
        let before = status.shown();
        let step = status.by_itself(SystemTime::now(), in_use, can_replace);
        let shown = status.shown();
        (step, (shown != before).then_some(shown.icon))
    };
    if let Some(icon) = icon {
        log::info!("the menu bar icon: {icon:?}, can replace itself: {can_replace}");
        refresh(app);
    }
    step
}

/// Has the menu bar show what is known now.
fn refresh(app: &AppHandle) {
    let handle = app.clone();
    // Read on the main thread, so that the last thing shown is the last thing
    // known.
    let shown = app.run_on_main_thread(move || {
        let shown = handle.state::<State>().lock().shown();
        tray::show(&handle, &shown);
    });
    if let Err(error) = shown {
        log::error!("failed to show the update in the menu bar: {error}");
    }
}

fn look(app: &AppHandle) {
    let found = newer(app);
    match &found {
        Ok(Some(release)) => log::info!("found Hako {}", release.version),
        Ok(None) => log::info!("found no newer Hako"),
        Err(error) => log::error!("failed to look for a newer Hako: {error}"),
    }
    let answer = app
        .state::<State>()
        .lock()
        .looked(found.map_err(|_| ()), SystemTime::now());
    refresh(app);
    if let Some(answer) = answer {
        let app = app.clone();
        // The one who looks goes on while the answer is on the screen.
        thread::spawn(move || tell(&app, answer));
    }
}

fn newer(app: &AppHandle) -> Result<Option<Release<Update>>, String> {
    // What `tauri dev` runs is no app, and must not be replaced.
    bundle()?;
    let updater = app
        .updater_builder()
        .configure_client(|client| {
            client
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(READ_TIMEOUT)
        })
        .build()
        .map_err(|error| error.to_string())?;
    let update =
        tauri::async_runtime::block_on(updater.check()).map_err(|error| error.to_string())?;
    Ok(update.map(|update| Release {
        version: update.version.clone(),
        package: update,
    }))
}

/// Tells the user what came of the look they asked for, and waits until they
/// have read it.
fn tell(app: &AppHandle, answer: Answer) {
    let dialog = match answer {
        Answer::Newer { version } => Dialog {
            title: format!("Hako v{version} があります"),
            message: "アップデートが完了すると自動で再起動します。".to_owned(),
            accept: "アップデート",
            decline: Some("あとで"),
        },
        Answer::Latest => Dialog {
            title: "Hako は最新です".to_owned(),
            message: format!("バージョン {} を使っています。", app.package_info().version),
            accept: "OK",
            decline: None,
        },
        Answer::Failed => Dialog {
            title: "アップデートを確認できません".to_owned(),
            message: "少し時間をおいてもう一度試してください。".to_owned(),
            accept: "OK",
            decline: None,
        },
    };
    let choice = platform::show(&dialog);
    app.state::<State>().lock().answered();
    refresh(app);
    if dialog.decline.is_some() && choice == Choice::Accept {
        update(app);
    }
}

/// Takes the step, and the ones after it that the user waits for. Only the user
/// who waits is told of a failure.
fn carry_out(app: &AppHandle, step: Step) {
    let mut next = Some(step);
    while let Some(step) = next {
        let mut failure = None;
        next = match take(app, step) {
            Ok(next) => next,
            Err(dialog) => {
                if app.state::<State>().lock().failed(SystemTime::now()) {
                    failure = Some(dialog);
                }
                None
            }
        };
        if next.is_none() {
            tray::stop_moving(app);
        }
        refresh(app);
        if let Some(failure) = failure {
            let app = app.clone();
            // Hako goes on looking while the dialog is on the screen.
            thread::spawn(move || {
                platform::show(&failure);
                app.state::<State>().lock().failure_read();
            });
        }
    }
}

/// Takes one step, and returns the next one, or what to tell the user when it
/// failed. Hako quits after the last.
fn take(app: &AppHandle, step: Step) -> Result<Option<Step>, Dialog> {
    let state = app.state::<State>();
    let began = Instant::now();
    match step {
        Step::Download(release) => {
            log::info!("downloading Hako {}", release.version);
            let download = download(&release.package)
                .map_err(|error| failed_to_update(&release.version, &error))?;
            log::info!(
                "downloaded Hako {} in {:.1?}",
                release.version,
                began.elapsed()
            );
            Ok(state.lock().downloaded(&release.version, download))
        }
        Step::Replace(release, download) => {
            log::info!("updating to Hako {}", release.version);
            release
                .package
                .install(download.as_slice())
                .map_err(|error| failed_to_update(&release.version, &error.to_string()))?;
            log::info!(
                "put Hako {} in place in {:.1?}",
                release.version,
                began.elapsed()
            );
            Ok(state.lock().replaced(release.version))
        }
        Step::Open => {
            // The newer Hako takes over from an icon at rest.
            tray::stop_moving(app);
            bundle()
                .and_then(|bundle| open(&bundle))
                .map_err(|error| failed_to_open(&error))?;
            log::info!("quitting for the newer Hako");
            tray::close_menu(app);
            app.exit(0);
            Ok(None)
        }
    }
}

fn failed_to_update(version: &str, error: &str) -> Dialog {
    log::error!("failed to update to Hako {version}: {error}");
    Dialog {
        title: "アップデートできませんでした".to_owned(),
        message: "Hako は今のバージョンのまま使えます。".to_owned(),
        accept: "OK",
        decline: None,
    }
}

fn failed_to_open(error: &str) -> Dialog {
    log::error!("failed to open the newer Hako: {error}");
    Dialog {
        title: "Hako を開き直せませんでした".to_owned(),
        message: "メニューバーの Hako からもう一度「アップデート」を選んでください。".to_owned(),
        accept: "OK",
        decline: None,
    }
}

/// What it returns is checked against the key of Hako.
fn download(update: &Update) -> Result<Download, String> {
    tauri::async_runtime::block_on(update.download(|_, _| {}, || {}))
        .map(Arc::new)
        .map_err(|error| error.to_string())
}

/// Whether the updater can replace the app this Hako runs from on its own.
/// Where it cannot write, it has macOS ask for the password of an
/// administrator.
fn can_replace() -> bool {
    bundle().is_ok_and(|bundle| {
        platform::can_write(&bundle) && bundle.parent().is_some_and(platform::can_write)
    })
}

/// The app this Hako runs from.
fn bundle() -> Result<std::path::PathBuf, String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("could not find where Hako runs from: {error}"))?;
    bundle_of(&executable)
        .map(Path::to_path_buf)
        .ok_or_else(|| "Hako does not run from an app".to_owned())
}

/// The app an executable is in: `Hako.app/Contents/MacOS/hako`.
fn bundle_of(executable: &Path) -> Option<&Path> {
    let contents = executable.parent()?.parent()?;
    let bundle = contents.parent()?;
    (contents.ends_with("Contents") && bundle.extension()? == "app").then_some(bundle)
}

/// Opens the newer Hako beside this one, without bringing it to the front.
/// Tauri's own `restart` quits whether or not the app could be opened, which
/// would leave the user with no Hako.
fn open(bundle: &Path) -> Result<(), String> {
    let output = Command::new("/usr/bin/open")
        .args(["-n", "-g"])
        .arg(bundle)
        .args(["--args", UPDATED_ARG])
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(args: &[&str]) -> impl Iterator<Item = String> {
        args.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn a_start_by_an_update_is_told_from_any_other() {
        assert!(started_by_update(args(&["hako", "--updated"])));
        assert!(!started_by_update(args(&["hako"])));
        assert!(!started_by_update(args(&["hako", "--login"])));
    }

    #[test]
    fn only_a_hako_that_runs_from_an_app_has_one_to_replace() {
        assert_eq!(
            bundle_of(Path::new("/Applications/Hako.app/Contents/MacOS/hako")),
            Some(Path::new("/Applications/Hako.app"))
        );
        assert_eq!(
            bundle_of(Path::new("/src/hako/src-tauri/target/debug/hako")),
            None
        );
    }
}
