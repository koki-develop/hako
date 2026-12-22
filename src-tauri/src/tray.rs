//! The menu bar icon and its menu: the settings, quitting Hako, and what
//! `updates.rs` knows of a newer Hako: a mark on the icon and an item that
//! updates.

mod motion;

use std::thread;
use std::time::Instant;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Wry};

use crate::{menu, updates};

// Template images: macOS draws them from their alpha channel alone, in the
// colour the menu bar calls for.
const ICON: Image = tauri::include_image!("./icons/tray.png");
const ICON_MARKED: Image = tauri::include_image!("./icons/tray-update.png");

const UPDATE_ID: &str = "update";
const ASK_FOR_UPDATE_ID: &str = "ask-for-update";

/// What of the menu bar changes with what is known of a newer Hako.
struct State {
    icon: TrayIcon,
    menu: Menu<Wry>,
    /// In the menu only while there is a newer Hako.
    update: MenuItem<Wry>,
    ask_for_update: MenuItem<Wry>,
}

/// Puts the icon in the menu bar. The app keeps it there until it exits.
pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let update = MenuItem::with_id(app, UPDATE_ID, "", true, None::<&str>)?;
    let ask_for_update = MenuItem::with_id(
        app,
        ASK_FOR_UPDATE_ID,
        "アップデートを確認…",
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(
        app,
        &[
            &menu::settings_item(app)?,
            &ask_for_update,
            &PredefinedMenuItem::separator(app)?,
            &menu::quit_item(app, None)?,
        ],
    )?;

    let icon = TrayIconBuilder::new()
        .icon_templated(ICON)
        .menu(&menu)
        // This receives the events of every menu in the app, so it goes by id.
        // What the items of `menu.rs` do is written there.
        .on_menu_event(|app, event| {
            if event.id() == UPDATE_ID {
                updates::update(app);
            } else if event.id() == ASK_FOR_UPDATE_ID {
                updates::ask(app);
            }
        })
        .build(app)?;
    app.manage(State {
        icon,
        menu,
        update,
        ask_for_update,
    });
    Ok(())
}

/// Shows what is known of a newer Hako.
pub fn show(app: &AppHandle, shown: &updates::Shown) {
    if let Err(error) = app.state::<State>().show(shown) {
        log::error!("failed to show the update in the menu bar: {error}");
    }
}

/// Has the icon move for as long as the work takes, in whole laps: the icon is
/// as it always is when this returns, and moved long enough to be seen however
/// short the work was.
pub fn busy<T: Send>(app: &AppHandle, work: impl FnOnce() -> T + Send) -> T {
    let frames: Vec<_> = motion::lap(ICON.rgba(), ICON.width() as usize, calm())
        .into_iter()
        .map(|(at, rgba)| (at, Image::new_owned(rgba, ICON.width(), ICON.height())))
        .collect();
    thread::scope(|scope| {
        let work = scope.spawn(work);
        loop {
            let began = Instant::now();
            for (at, frame) in &frames {
                thread::sleep(at.saturating_sub(began.elapsed()));
                let (handle, frame) = (app.clone(), frame.clone());
                let _ = app.run_on_main_thread(move || {
                    let _ = handle.state::<State>().icon.set_icon_templated(Some(frame));
                });
            }
            thread::sleep(motion::LAP.saturating_sub(began.elapsed()));
            if work.is_finished() {
                return work.join().expect("the update panicked");
            }
        }
    })
}

/// Whether this Mac is set to reduce motion.
#[cfg(target_os = "macos")]
fn calm() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
fn calm() -> bool {
    false
}

/// A probe, not for merge: `--probe=<ms>` updates to itself, taking that long;
/// `--probe-fail=<ms>` fails at the end.
pub fn probe(app: &AppHandle, open: fn()) {
    let arg = std::env::args().find(|arg| arg.starts_with("--probe"));
    let Some((name, ms)) = arg.as_deref().and_then(|arg| arg.split_once('=')) else {
        return;
    };
    let (app, fail, ms) = (
        app.clone(),
        name == "--probe-fail",
        ms.parse().unwrap_or(200),
    );
    thread::spawn(move || {
        let set = |icon: Image<'static>| {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = handle.state::<State>().icon.set_icon_templated(Some(icon));
            });
        };
        thread::sleep(std::time::Duration::from_secs(8));
        set(ICON_MARKED);
        thread::sleep(std::time::Duration::from_secs(2));
        log::info!("probe: busy, calm {}", calm());
        busy(&app, || thread::sleep(std::time::Duration::from_millis(ms)));
        log::info!("probe: done");
        if fail {
            set(ICON_MARKED);
        } else {
            let began = Instant::now();
            open();
            log::info!("probe: opened in {:?}", began.elapsed());
            app.exit(0);
        }
    });
}

impl State {
    fn show(&self, shown: &updates::Shown) -> tauri::Result<()> {
        let icon = if shown.marked { ICON_MARKED } else { ICON };
        self.icon.set_icon_templated(Some(icon))?;
        self.ask_for_update.set_enabled(shown.can_ask)?;
        let listed = self.menu.get(UPDATE_ID).is_some();
        match &shown.update {
            Some((text, enabled)) => {
                self.update.set_text(text)?;
                self.update.set_enabled(*enabled)?;
                if !listed {
                    self.menu.insert(&self.update, 0)?;
                }
            }
            None if listed => self.menu.remove(&self.update)?,
            None => {}
        }
        Ok(())
    }
}
