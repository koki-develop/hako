//! The application menu. It shows while a window besides the launcher is open
//! (`windows.rs`), and macOS runs the shortcuts through its items whether it
//! shows or not: without the Edit menu, ⌘C, ⌘V, ⌘Z and the like do nothing in
//! the search input, and without the Window menu ⌘W closes no window. The
//! launcher can neither be closed nor put away in the Dock, so in it ⌘W and ⌘M
//! do nothing.

use tauri::menu::{Menu, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Wry};

/// Builds the menu. macOS treats the first submenu as the application's own;
/// it is left empty, so there is no Quit item and ⌘Q does not quit Hako.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let application = Submenu::with_items(app, "Hako", true, &[])?;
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
