//! The menu bar icon and its menu: the settings, restarting and quitting Hako, and what
//! `updates.rs` knows of a newer Hako: a mark on the icon, an item that
//! updates, and an icon that moves while Hako updates for the user.

mod motion;
mod platform;

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Wry};

use crate::app::{menu, updates};
use updates::Icon;

// Template images: macOS draws them from their alpha channel alone, in the
// colour the menu bar calls for.
const ICON: Image = tauri::include_image!("./icons/tray.png");
const ICON_MARKED: Image = tauri::include_image!("./icons/tray-update.png");

const UPDATE_ID: &str = "update";
const ASK_FOR_UPDATE_ID: &str = "ask-for-update";

/// Whether the icon moves.
#[derive(Clone, Copy, PartialEq)]
enum Moving {
    No,
    Yes,
    /// Until the end of the lap it is in.
    LastLap,
}

/// What of the menu bar changes with what is known of a newer Hako.
struct State {
    icon: TrayIcon,
    menu: Menu<Wry>,
    /// In the menu only while there is a newer Hako.
    update: MenuItem<Wry>,
    ask_for_update: MenuItem<Wry>,
    moving: Mutex<Moving>,
    /// The icon has come to rest.
    stopped: Condvar,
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
            &menu::restart_item(app)?,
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
        moving: Mutex::new(Moving::No),
        stopped: Condvar::new(),
    });
    Ok(())
}

/// Shows what is known of a newer Hako.
pub fn show(app: &AppHandle, shown: &updates::Shown) {
    if let Err(error) = app.state::<State>().show(shown) {
        log::error!("failed to show the update in the menu bar: {error}");
    }
}

/// Has the icon move until `stop_moving`.
pub fn start_moving(app: &AppHandle) {
    let state = app.state::<State>();
    let before = std::mem::replace(&mut *state.moving(), Moving::Yes);
    match before {
        Moving::No => {
            let app = app.clone();
            thread::spawn(move || move_icon(&app));
        }
        // It goes on, and whoever waits for it to stop need not any more.
        Moving::LastLap => state.stopped.notify_all(),
        Moving::Yes => {}
    }
}

/// Returns once the icon is at rest, which it is at the end of a lap: it moves
/// for long enough to be seen however short the update was. Not to be called on
/// the main thread, which draws the icon.
pub fn stop_moving(app: &AppHandle) {
    let state = app.state::<State>();
    let mut moving = state.moving();
    if *moving == Moving::Yes {
        *moving = Moving::LastLap;
    }
    drop(
        state
            .stopped
            .wait_while(moving, |moving| *moving == Moving::LastLap),
    );
}

fn move_icon(app: &AppHandle) {
    let state = app.state::<State>();
    let (width, height) = (ICON.width(), ICON.height());
    let frames = motion::lap(
        ICON.rgba(),
        width as usize,
        crate::support::motion::is_reduced(),
    );
    loop {
        let began = Instant::now();
        for (i, (at, rgba)) in frames.iter().enumerate() {
            // macOS asking for a password holds the main thread up, and with it
            // the icon. What is late by then is left out.
            if frames
                .get(i + 1)
                .is_some_and(|(next, _)| began.elapsed() >= *next)
            {
                continue;
            }
            thread::sleep(at.saturating_sub(began.elapsed()));
            // This returns once the main thread has drawn it.
            let frame = Image::new(rgba, width, height);
            if let Err(error) = state.icon.set_icon_templated(Some(frame)) {
                log::error!("failed to move the menu bar icon: {error}");
            }
        }
        thread::sleep(motion::LAP.saturating_sub(began.elapsed()));
        let mut moving = state.moving();
        if *moving == Moving::LastLap {
            *moving = Moving::No;
            state.stopped.notify_all();
            return;
        }
    }
}

/// Closes the menu if it is open, for Hako to quit: an app goes on running
/// until its menu is closed.
pub fn close_menu(app: &AppHandle) {
    if let Err(error) = platform::close_menu(&app.state::<State>().icon) {
        log::error!("failed to close the menu: {error}");
    }
}

impl State {
    fn moving(&self) -> MutexGuard<'_, Moving> {
        self.moving.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn show(&self, shown: &updates::Shown) -> tauri::Result<()> {
        match shown.icon {
            Icon::Plain => self.icon.set_icon_templated(Some(ICON))?,
            Icon::Marked => self.icon.set_icon_templated(Some(ICON_MARKED))?,
            // `move_icon` draws it.
            Icon::Updating => {}
        }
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
