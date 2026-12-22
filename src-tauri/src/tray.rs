//! The menu bar icon and its menu: the only way to quit Hako, the switch for
//! starting it at login, and what `updates.rs` knows of a newer Hako: a mark on
//! the icon and an item that updates.

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Wry};

use crate::{autostart, updates};

// Template images: macOS draws them from their alpha channel alone, in the
// colour the menu bar calls for.
const ICON: Image = tauri::include_image!("./icons/tray.png");
const ICON_MARKED: Image = tauri::include_image!("./icons/tray-update.png");

const UPDATE_ID: &str = "update";
const ASK_FOR_UPDATE_ID: &str = "ask-for-update";
const LAUNCH_AT_LOGIN_ID: &str = "launch-at-login";
const QUIT_ID: &str = "quit";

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
    let launches_at_login = autostart::is_enabled(app).unwrap_or_else(|error| {
        log::error!("failed to read whether Hako starts at login: {error}");
        false
    });
    let update = MenuItem::with_id(app, UPDATE_ID, "", true, None::<&str>)?;
    let ask_for_update = MenuItem::with_id(
        app,
        ASK_FOR_UPDATE_ID,
        "アップデートを確認…",
        true,
        None::<&str>,
    )?;
    let launch_at_login = CheckMenuItem::with_id(
        app,
        LAUNCH_AT_LOGIN_ID,
        "ログイン時に起動",
        true,
        launches_at_login,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT_ID, "Hako を終了", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &ask_for_update,
            &PredefinedMenuItem::separator(app)?,
            &launch_at_login,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let icon = TrayIconBuilder::new()
        .icon_templated(ICON)
        .menu(&menu)
        // This receives the events of every menu in the app, so it goes by id.
        .on_menu_event(move |app, event| {
            if event.id() == UPDATE_ID {
                updates::update(app);
            } else if event.id() == ASK_FOR_UPDATE_ID {
                updates::ask(app);
            } else if event.id() == LAUNCH_AT_LOGIN_ID {
                apply_launch_at_login(app, &launch_at_login);
            } else if event.id() == QUIT_ID {
                log::info!("quitting from the menu bar");
                app.exit(0);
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

/// Makes the login item match the check mark, which the click has already
/// flipped. When that fails the check mark goes back, so it never shows a
/// state Hako is not in.
fn apply_launch_at_login(app: &AppHandle, item: &CheckMenuItem<Wry>) {
    let enabled = match item.is_checked() {
        Ok(enabled) => enabled,
        Err(error) => {
            log::error!("failed to read the launch at login check mark: {error}");
            return;
        }
    };
    match autostart::set_enabled(app, enabled) {
        Ok(()) => log::info!("set Hako to start at login: {enabled}"),
        Err(error) => {
            log::error!("failed to change whether Hako starts at login: {error}");
            if let Err(error) = item.set_checked(!enabled) {
                log::error!("failed to restore the launch at login check mark: {error}");
            }
        }
    }
}
