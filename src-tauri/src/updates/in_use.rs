//! Whether the user is using Hako, for what Hako does by itself only while
//! nobody does. Pure, no Tauri types.

use std::time::Duration;

/// How long after the last key, click or move of the pointer the user may
/// still be about to use Hako.
const REST: Duration = Duration::from_secs(60);

/// What says that Hako is in use, besides the dialogs of an update, which
/// `status.rs` knows of. Something new that Hako does for the user, which
/// quitting would stop, gets a field here.
#[derive(Clone, Debug)]
pub struct Signs {
    pub launcher_shown: bool,
    /// Whether the list to switch between windows shows, or macOS takes a picture for it.
    pub switching: bool,
    /// Whether any ordinary window is open (`windows::is_any_open`).
    pub window_open: bool,
    /// Whether an app is being moved to the Trash with its files.
    pub uninstalling: bool,
    /// Whether an extension is unpacked, asked about or installed.
    pub installing: bool,
    /// How long the user has not touched the keyboard, the mouse or the
    /// trackpad, in any app.
    pub untouched: Duration,
    /// Whether the display is on and shows the desktop of the user. A Hako
    /// started while it is off or locked cannot draw the launcher beforehand.
    pub desktop_on_screen: bool,
    /// Whether something that was copied or deleted is on its way to the file of
    /// the clipboard history. It takes some seconds at most, so only an app that
    /// copies without a pause could hold up an update, and the icon in the menu bar
    /// is marked once one has waited for a day.
    pub writing: bool,
    /// Whether one of the AI features is at something: it works, waits for an answer of the
    /// user, has something for them that is gone once Hako ends, or Claude Code is got for it.
    pub ai_busy: bool,
}

pub fn in_use(signs: &Signs) -> bool {
    signs.launcher_shown
        || signs.switching
        || signs.window_open
        || signs.uninstalling
        || signs.installing
        || signs.untouched < REST
        || !signs.desktop_on_screen
        || signs.writing
        || signs.ai_busy
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT_ALONE: Signs = Signs {
        launcher_shown: false,
        switching: false,
        window_open: false,
        uninstalling: false,
        installing: false,
        untouched: REST,
        desktop_on_screen: true,
        writing: false,
        ai_busy: false,
    };

    #[test]
    fn a_hako_left_alone_for_a_minute_is_not_in_use() {
        assert!(!in_use(&LEFT_ALONE));
    }

    #[test]
    fn each_sign_alone_says_that_hako_is_in_use() {
        for signs in [
            Signs {
                launcher_shown: true,
                ..LEFT_ALONE
            },
            Signs {
                switching: true,
                ..LEFT_ALONE
            },
            Signs {
                window_open: true,
                ..LEFT_ALONE
            },
            Signs {
                uninstalling: true,
                ..LEFT_ALONE
            },
            Signs {
                installing: true,
                ..LEFT_ALONE
            },
            Signs {
                untouched: REST - Duration::from_millis(1),
                ..LEFT_ALONE
            },
            Signs {
                desktop_on_screen: false,
                ..LEFT_ALONE
            },
            Signs {
                writing: true,
                ..LEFT_ALONE
            },
            Signs {
                ai_busy: true,
                ..LEFT_ALONE
            },
        ] {
            assert!(in_use(&signs), "{signs:?}");
        }
    }
}
