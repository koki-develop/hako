//! Hako's windows besides the launcher: ordinary windows of a Mac app. They
//! stay when the user goes to another app or uses the launcher, and close with
//! ⌘W (`menu.rs`). While one is open, Hako is an app with a Dock icon, found
//! with ⌘Tab too; when the last one closes, Hako goes back to the menu bar
//! alone.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, Window, WindowEvent};

use crate::launcher;

/// Whether Hako is in the Dock.
#[derive(Default)]
pub struct State {
    in_the_dock: AtomicBool,
}

/// Puts Hako in the Dock for a window that was made, while it is out of sight
/// and Hako is not in front. macOS decides as an app comes forward whether it
/// is one with a Dock icon: for a Hako that gets its icon later, the app before
/// it stays the one in front, which leaves the keyboard nowhere when Hako is
/// hidden, and the window out of sight in the space of an app in full screen.
pub fn made(app: &AppHandle) {
    follow(app);
}

/// Takes Hako out of the Dock when its last window closes. A window that
/// closes is gone from Tauri's windows by the time it is said to be destroyed.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed) {
        follow(window.app_handle());
    }
}

/// Whether any window besides the launcher is open: on the screen, behind
/// other apps, in the Dock or hidden with Hako.
pub fn is_any_open(app: &AppHandle) -> bool {
    any_ordinary(app.webview_windows().keys())
}

/// Brings the windows forward when the user opens Hako again, from its Dock
/// icon or the Finder, and says whether there were any. macOS has brought Hako
/// to the front by then, and with it the windows on the screen; the ones put
/// away in the Dock stay there, so when all are, one is taken out.
#[cfg(target_os = "macos")]
pub fn come_forward(app: &AppHandle) -> bool {
    let open: Vec<_> = app
        .webview_windows()
        .into_iter()
        .filter(|(label, _)| is_ordinary(label))
        .map(|(_, window)| window)
        .collect();
    let Some(first) = open.first() else {
        return false;
    };
    let put_away = open
        .iter()
        .all(|window| window.is_minimized().unwrap_or(false));
    if put_away && let Err(error) = first.unminimize().and_then(|()| first.set_focus()) {
        log::error!("failed to take a window out of the Dock: {error}");
    }
    true
}

/// Has Hako in the Dock while a window is open. When the last one closes,
/// leaving the Dock also makes macOS give the keyboard to the app that had it
/// before.
fn follow(app: &AppHandle) {
    let open = is_any_open(app);
    if app
        .state::<State>()
        .in_the_dock
        .swap(open, Ordering::Relaxed)
        == open
    {
        return;
    }
    #[cfg(target_os = "macos")]
    {
        use tauri::ActivationPolicy;
        let policy = if open {
            ActivationPolicy::Regular
        } else {
            ActivationPolicy::Accessory
        };
        if let Err(error) = app.set_activation_policy(policy) {
            log::error!("failed to bring Hako in or out of the Dock: {error}");
            return;
        }
    }
    log::info!("Hako is in the Dock: {open}");
}

fn any_ordinary<'a>(labels: impl IntoIterator<Item = &'a String>) -> bool {
    labels.into_iter().any(|label| is_ordinary(label))
}

fn is_ordinary(label: &str) -> bool {
    label != launcher::WINDOW_LABEL
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(labels: &[&str]) -> bool {
        any_ordinary(&labels.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn the_launcher_alone_is_no_open_window() {
        assert!(!open(&["launcher"]));
    }

    #[test]
    fn a_window_is_open_until_the_last_one_closes() {
        assert!(open(&["launcher", "settings", "welcome"]));
        assert!(open(&["launcher", "welcome"]));
        assert!(!open(&["launcher"]));
    }
}
