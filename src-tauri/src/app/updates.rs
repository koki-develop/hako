//! Updating Hako: looking for a newer version, at the start, every few hours
//! and when the user asks, downloading it, putting it in the place of this one
//! and opening it, once Hako is not in use or the user wants it. It also has Hako
//! restart when the user wants that, which is the last step alone. What to do and
//! show when is decided in `updates/status.rs`, whether Hako is in use in
//! `updates/in_use.rs`, and what the launcher offers of it is in
//! `updates/offers.rs`.
//!
//! The official updater plugin looks, downloads and replaces the app. It takes
//! only what is signed with the key whose public half is in `tauri.conf.json`,
//! which also says where it looks.

mod in_use;
mod offers;
mod platform;
mod status;

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::app::tray;
use crate::base::{ai, launcher, windows};
use crate::features::apps::uninstall;
use crate::features::{clipboard, extensions, switcher};
use crate::support::bundle;
use crate::support::dialog::{self, Choice, Dialog};
use crate::support::handover::{self, Opening, TAKES_ARG};
use crate::support::system::end_this_process_after;
use in_use::Signs;
use status::{Answer, Look, Release};

pub use offers::{Offers, ask_by_hotkey, ask_id};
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

/// How long this Hako gets to quit once the next one has what works in the AI features.
const ENDS_WITHIN: Duration = Duration::from_secs(3);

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
    refresh(app);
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

/// The user has Hako restart. What works in the AI features goes on.
pub fn restart(app: &AppHandle) {
    log::info!("restarting, as the user chose");
    let step = {
        let state = app.state::<State>();
        let mut status = state.lock();
        let before = status.shown().icon;
        let step = status.restart();
        // It is about to update, which the user waits for now, as in `update`.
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
    let in_use = is_in_use(app);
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

fn is_in_use(app: &AppHandle) -> bool {
    in_use::in_use(&Signs {
        launcher_shown: launcher::is_shown(app),
        switching: switcher::is_in_use(app),
        window_open: windows::is_any_open(app),
        uninstalling: uninstall::is_busy(app),
        installing: extensions::install::is_busy(app),
        untouched: platform::untouched(),
        desktop_on_screen: platform::is_desktop_on_screen(),
        writing: clipboard::screen::is_writing(app),
        ai_busy: ai::is_any_busy(app),
    })
}

/// Has the menu bar and the launcher show what is known now.
fn refresh(app: &AppHandle) {
    let handle = app.clone();
    // Read on the main thread, so that the last thing shown is the last thing
    // known.
    let shown = app.run_on_main_thread(move || {
        let shown = handle.state::<State>().lock().shown();
        tray::show(&handle, &shown);
        offers::show(&handle, &shown);
    });
    if let Err(error) = shown {
        log::error!("failed to show what is known of an update: {error}");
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
    bundle::path()?;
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
            message: format!("現在のバージョンは {} です。", app.package_info().version),
            accept: "OK",
            decline: None,
        },
        Answer::Failed => Dialog {
            title: "アップデートの確認に失敗しました".to_owned(),
            message: "しばらく待ってから再度試してください。".to_owned(),
            accept: "OK",
            decline: None,
        },
    };
    let choice = dialog::show(&dialog);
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
        let restarting = matches!(step, Step::Restart);
        next = match take(app, step) {
            Ok(next) => next,
            Err(dialog) => {
                let state = app.state::<State>();
                let mut status = state.lock();
                if restarting {
                    status.restart_failed();
                    failure = Some(dialog);
                } else if status.failed(SystemTime::now()) {
                    failure = Some(dialog);
                }
                status.restart_if_asked()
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
                dialog::show(&failure);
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
            let message = "メニューバーの Hako からもう一度「アップデート」を選択してください。";
            open_next(app).map_err(|error| failed_to_open(&error, message))?;
            Ok(None)
        }
        Step::Restart => {
            open_next(app).map_err(|error| failed_to_open(&error, "Hako は今のまま使えます。"))?;
            Ok(None)
        }
    }
}

fn failed_to_update(version: &str, error: &str) -> Dialog {
    log::error!("failed to update to Hako {version}: {error}");
    Dialog {
        title: "アップデートに失敗しました".to_owned(),
        message: "Hako は今のバージョンのまま使えます。".to_owned(),
        accept: "OK",
        decline: None,
    }
}

fn failed_to_open(error: &str, message: &str) -> Dialog {
    log::error!("failed to open the next Hako: {error}");
    Dialog {
        title: "Hako の再起動に失敗しました".to_owned(),
        message: message.to_owned(),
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
    bundle::path().is_ok_and(|bundle| {
        platform::can_write(&bundle) && bundle.parent().is_some_and(platform::can_write)
    })
}

/// Has the Hako that is where this one runs from take the place of this one, which quits
/// once that has what works in the AI features (`handover.rs`). When it does not, this one
/// goes on. Tauri's own `restart` quits whether or not the app could be opened, which
/// would leave the user with no Hako.
fn open_next(app: &AppHandle) -> Result<(), String> {
    let bundle = bundle::path()?;
    let mut next = handover::meet(|at| open(&bundle, at))?;
    // That took some seconds.
    let is_by_itself = app.state::<State>().lock().is_by_itself();
    if is_by_itself && is_in_use(app) && app.state::<State>().lock().put_off() {
        log::info!("Hako is in use again, and the newer one has to wait");
        return Ok(());
    }
    ai::hand_on(app, &mut |ai, pipes| next.give(ai, pipes))?;
    log::info!("quitting for the next Hako");
    next.leave_open();
    // Hako can be about to quit already, and wait for the features, which are of the next one.
    end_this_process_after(ENDS_WITHIN);
    tray::close_menu(app);
    // An app that ends while it is in the Dock and leaves something running stays there, and
    // macOS 27 tells the user of that.
    #[cfg(target_os = "macos")]
    if let Err(error) = app.set_activation_policy(tauri::ActivationPolicy::Accessory) {
        log::error!("failed to leave the Dock: {error}");
    }
    app.exit(0);
    Ok(())
}

/// Opens it beside this one, without bringing it to the front, to connect `at` this place.
fn open(bundle: &Path, at: &Path) -> Result<Opening, String> {
    let opening = Command::new("/usr/bin/open")
        .args(["-n", "-g"])
        .arg(bundle)
        .args(["--args", UPDATED_ARG, TAKES_ARG])
        .arg(at)
        .stderr(Stdio::piped())
        .spawn();
    opening
        .map(Opening::from)
        .map_err(|error| error.to_string())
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
}
