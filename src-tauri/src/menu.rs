//! The application menu. It shows while a window besides the launcher is open
//! (`windows.rs`), and macOS runs the shortcuts through its items whether it
//! shows or not: without the Edit menu, ⌘C, ⌘V, ⌘Z and the like do nothing in
//! the search input, and without the Window menu ⌘W closes no window. The
//! launcher can neither be closed nor put away in the Dock, so in it ⌘W and ⌘M
//! do nothing.

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Wry};

/// Builds the menu. macOS treats the first submenu as the application's own;
/// it is left empty, so there is no Quit item and ⌘Q does not quit Hako.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let application = Submenu::with_items(
        app,
        "Hako",
        true,
        &[
            &MenuItem::with_id(app, SETTINGS_ID, "設定…", true, Some("Cmd+,"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, HIDE_ID, "Hako を隠す", true, Some("Cmd+H"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT_KEY_ID, "Hako を終了", true, Some("Cmd+Q"))?,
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

pub const SETTINGS_ID: &str = "settings";
pub const QUIT_ID: &str = "quit";
const HIDE_ID: &str = "hide";
const QUIT_KEY_ID: &str = "quit-by-key";

pub fn on_event(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    log::info!("PROBE menu {id}");
    if id == SETTINGS_ID {
        crate::settings::open(app);
    } else if id == QUIT_ID || id == QUIT_KEY_ID && !crate::launcher::is_showing() {
        log::info!("quitting from the menu");
        app.exit(0);
    } else if id == HIDE_ID && !crate::launcher::is_showing() {
        #[cfg(target_os = "macos")]
        let _ = app.hide();
    }
}
