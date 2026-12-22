//! The menu bar icon and its menu.

use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;

use crate::menu::{QUIT_ID, SETTINGS_ID};

/// Puts the icon in the menu bar. The app keeps it there until it exits.
pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, SETTINGS_ID, "設定…", true, Some("Cmd+,"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT_ID, "Hako を終了", true, None::<&str>)?,
        ],
    )?;
    TrayIconBuilder::new()
        // A template image: macOS draws it from its alpha channel alone, in
        // the colour the menu bar calls for.
        .icon_templated(tauri::include_image!("./icons/tray.png"))
        .menu(&menu)
        .build(app)?;
    Ok(())
}
