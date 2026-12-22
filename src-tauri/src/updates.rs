//! Updating Hako: looking for a newer version, at the start, every few hours
//! and when the user asks, saying so in the menu bar, and, once the user wants
//! it, putting it in the place of this one and opening it. What to do and show
//! when is decided in `updates/status.rs`.
//!
//! The official updater plugin looks, downloads and replaces the app. It takes
//! only what is signed with the key whose public half is in `tauri.conf.json`,
//! which also says where it looks.

mod platform;
mod status;

use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::tray;
use platform::{Choice, Dialog};
use status::{Answer, Look, Release, Status, Step};

pub use status::Shown;

/// What Hako is started with when it takes the place of an older one.
const UPDATED_ARG: &str = "--updated";

/// How often Hako checks whether it is time to look. It goes by the clock and
/// not by a wait as long as the interval, which would stand still while the
/// Mac sleeps.
const CLOCK: Duration = Duration::from_secs(60);

/// A connection that takes longer, or sends nothing for as long, has failed.
/// There is no limit on the whole download, which may be slow.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

pub struct State(Mutex<Status<Update>>);

impl State {
    /// Never held while something waits for the main thread, which takes it
    /// too.
    fn lock(&self) -> MutexGuard<'_, Status<Update>> {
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

/// Looks for a newer Hako now and from here on. The menu bar icon is there by
/// then.
pub fn start(app: &AppHandle) {
    app.manage(State(Mutex::new(Status::new(SystemTime::now()))));
    tray::probe(app, || {
        if let Err(error) = bundle().and_then(|bundle| open(&bundle)) {
            log::error!("probe: {error}");
        }
    });
    if std::env::args().any(|arg| arg.starts_with("--probe") || arg == UPDATED_ARG) {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        loop {
            if app.state::<State>().lock().look_when_due(SystemTime::now()) {
                look(&app);
            }
            thread::sleep(CLOCK);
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
            thread::spawn(move || look(&app));
        }
        Look::Known(answer) => {
            thread::spawn(move || tell(&app, answer));
        }
        Look::No => {}
    }
}

/// The user wants the newer Hako.
pub fn update(app: &AppHandle) {
    let step = app.state::<State>().lock().update();
    let Some(step) = step else {
        return;
    };
    refresh(app);
    let app = app.clone();
    thread::spawn(move || {
        if let Some(failure) = carry_out(&app, step) {
            app.state::<State>().lock().update_failed();
            refresh(&app);
            platform::show(&failure);
        }
    });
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
            message: "アップデートすると、Hako が再起動します。".to_owned(),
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
            message: "少し時間をおいて、もう一度試してください。".to_owned(),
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

/// Puts the newer Hako in the place of this one, opens it and quits. It
/// returns only when that failed, with what to tell the user.
fn carry_out(app: &AppHandle, step: Step<Update>) -> Option<Dialog> {
    if let Step::Replace(release) = step {
        log::info!("updating to Hako {}", release.version);
        let began = Instant::now();
        if let Err(error) = replace(&release.package) {
            log::error!("failed to update to Hako {}: {error}", release.version);
            return Some(Dialog {
                title: "アップデートできませんでした".to_owned(),
                message: "Hako は今のバージョンのまま使えます。".to_owned(),
                accept: "OK",
                decline: None,
            });
        }
        log::info!(
            "put Hako {} in place in {:.1?}",
            release.version,
            began.elapsed()
        );
        app.state::<State>().lock().replaced(release.version);
    }
    match bundle().and_then(|bundle| open(&bundle)) {
        Ok(()) => {
            log::info!("quitting for the newer Hako");
            app.exit(0);
            None
        }
        Err(error) => {
            log::error!("failed to open the newer Hako: {error}");
            Some(Dialog {
                title: "Hako を開き直せませんでした".to_owned(),
                message: "メニューバーの Hako から、もう一度「アップデート」を選んでください。"
                    .to_owned(),
                accept: "OK",
                decline: None,
            })
        }
    }
}

/// The download is checked against the key of Hako before anything is
/// replaced.
fn replace(update: &Update) -> Result<(), String> {
    tauri::async_runtime::block_on(update.download_and_install(|_, _| {}, || {}))
        .map_err(|error| error.to_string())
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
