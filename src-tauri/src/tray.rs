//! The menu bar icon and its menu: the settings, quitting Hako, and what
//! `updates.rs` knows of a newer Hako: a mark on the icon and an item that
//! updates.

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
