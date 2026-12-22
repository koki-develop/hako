//! The menu bar icon and its menu: the only way to quit Hako, and the switch
//! for starting it at login.

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::{autostart, updates};

const LAUNCH_AT_LOGIN_ID: &str = "launch-at-login";
const QUIT_ID: &str = "quit";

/// Puts the icon in the menu bar. The app keeps it there until it exits.
pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let launches_at_login = autostart::is_enabled(app).unwrap_or_else(|error| {
        log::error!("failed to read whether Hako starts at login: {error}");
        false
    });
    let launch_at_login = CheckMenuItem::with_id(
        app,
        LAUNCH_AT_LOGIN_ID,
        "ログイン時に起動",
        true,
        launches_at_login,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT_ID, "Hako を終了", true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", "アップデートを確認…", true, None::<&str>)?;
    let item = MenuItem::with_id(app, "update", "", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &check,
            &PredefinedMenuItem::separator(app)?,
            &launch_at_login,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let tray = TrayIconBuilder::new()
        // A template image: macOS draws it from its alpha channel alone, in
        // the colour the menu bar calls for.
        .icon_templated(tauri::include_image!("./icons/tray.png"))
        .menu(&menu)
        // This receives the events of every menu in the app, so it goes by id.
        .on_menu_event(move |app, event| {
            if event.id() == LAUNCH_AT_LOGIN_ID {
                apply_launch_at_login(app, &launch_at_login);
            } else if event.id() == QUIT_ID {
                log::info!("quitting from the menu bar");
                app.exit(0);
            } else if event.id() == "check" {
                updates::manual(app);
            } else if event.id() == "update" {
                updates::install(app);
            }
        })
        .build(app)?;
    app.manage(updates::Shown {
        tray,
        menu,
        item,
        update: Default::default(),
    });
    Ok(())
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
