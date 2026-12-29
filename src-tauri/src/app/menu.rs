//! The application menu, and what its items and those of the menu bar icon
//! (`tray.rs`) do. It shows while a window besides the launcher is open
//! (`windows.rs`), and macOS runs the shortcuts through its items whether it
//! shows or not: without the Edit menu, ⌘C, ⌘V, ⌘Z and the like do nothing in
//! the search input, and without the Window menu ⌘W closes no window. The
//! launcher can neither be closed nor put away in the Dock, so in it ⌘W and ⌘M
//! do nothing. It keeps ⌘Q and ⌘H from the menu itself (`panel.rs`).

mod platform;

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Wry};

use crate::app::{quit, settings, updates};

const SETTINGS_ID: &str = "settings";
const RESTART_ID: &str = "restart";
const QUIT_ID: &str = "quit";

/// The item that opens the settings. ⌘, opens them while Hako has the
/// keyboard.
pub fn settings_item(app: &AppHandle) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::with_id(app, SETTINGS_ID, "設定…", true, Some("Cmd+,"))
}

/// The item that has Hako restart, above the one that quits it.
pub fn restart_item(app: &AppHandle) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::with_id(app, RESTART_ID, "Hako を再起動", true, None::<&str>)
}

/// The item that quits Hako. Only a menu that has the keyboard's shortcuts
/// gives it one.
pub fn quit_item(app: &AppHandle, shortcut: Option<&str>) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::with_id(app, QUIT_ID, "Hako を終了", true, shortcut)
}

/// Does what the item chosen says, in whichever menu it is.
pub fn on_event(app: &AppHandle, event: MenuEvent) {
    log::info!("an item of a menu was chosen: {}", event.id().as_ref());
    if event.id() == SETTINGS_ID {
        settings::open(app);
    } else if event.id() == RESTART_ID {
        updates::restart(app);
    } else if event.id() == QUIT_ID {
        quit::ask(app);
    }
}

/// Builds the menu, once as Hako starts. macOS treats the first submenu as the application's own.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    platform::record_choices();
    let application = Submenu::with_items(
        app,
        "Hako",
        true,
        &[
            &settings_item(app)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some("Hako を隠す"))?,
            &PredefinedMenuItem::separator(app)?,
            &restart_item(app)?,
            &quit_item(app, Some("Cmd+Q"))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "編集",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("取り消す"))?,
            &PredefinedMenuItem::redo(app, Some("やり直す"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some("カット"))?,
            &PredefinedMenuItem::copy(app, Some("コピー"))?,
            &PredefinedMenuItem::paste(app, Some("ペースト"))?,
            &PredefinedMenuItem::select_all(app, Some("すべてを選択"))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "ウインドウ",
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some("しまう"))?,
            &PredefinedMenuItem::close_window(app, Some("閉じる"))?,
        ],
    )?;
    Menu::with_items(app, &[&application, &edit, &window])
}
