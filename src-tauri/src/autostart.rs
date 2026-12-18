//! Starting Hako at login.

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_plugin_autostart::ManagerExt;

/// The argument the login item passes, so a start at login can be told from
/// the user opening the app.
const LOGIN_ARG: &str = "--login";

/// The plugin that owns the login item, which starts Hako with [`LOGIN_ARG`].
pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_autostart::Builder::new()
        .arg(LOGIN_ARG)
        .build()
}

/// Whether Hako is set to start at login.
pub fn is_enabled(app: &AppHandle) -> Result<bool, tauri_plugin_autostart::Error> {
    app.autolaunch().is_enabled()
}

/// Sets whether Hako starts at login.
pub fn set_enabled(app: &AppHandle, enabled: bool) -> Result<(), tauri_plugin_autostart::Error> {
    if enabled {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    }
}

/// Whether these command line arguments are the ones the login item passes.
pub fn launched_at_login<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|arg| arg.as_ref() == LOGIN_ARG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_a_login_start_with_the_login_argument() {
        assert!(launched_at_login([
            "/Applications/Hako.app/Contents/MacOS/hako",
            "--login"
        ]));
    }

    #[test]
    fn is_not_a_login_start_without_arguments() {
        assert!(!launched_at_login([
            "/Applications/Hako.app/Contents/MacOS/hako"
        ]));
    }

    #[test]
    fn is_a_login_start_with_the_login_argument_among_others() {
        assert!(launched_at_login([
            "/Applications/Hako.app/Contents/MacOS/hako",
            "--verbose",
            "--login",
            "extra",
        ]));
    }

    #[test]
    fn is_not_a_login_start_with_only_other_arguments() {
        assert!(!launched_at_login([
            "/Applications/Hako.app/Contents/MacOS/hako",
            "--verbose",
            "--login-later",
        ]));
    }
}
