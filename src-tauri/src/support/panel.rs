//! A panel of Hako: a window that takes the keyboard without bringing Hako to
//! the front, as Spotlight's does, or takes none at all. The app the user works in
//! stays in front while the panel shows, so that hiding the panel gives the keyboard
//! back to it, and leaves the other windows of Hako as they were.
//!
//! Tauri makes no such window, and a window that was made cannot become one:
//! macOS reads whether a click brings the app to the front when the window is
//! made. So the panel is made here, and what Tauri put in its own window, the
//! page and the material behind it, moves into it. Tauri's window stays, never
//! shown, for what Tauri says of the panel: its page and whether the Mac is light
//! or dark. Everything else about the window is asked of the panel.

mod material;
mod platform;

use tauri::{AppHandle, Manager};

use crate::support::system;
use material::Material;

/// A panel, whose page and material are those of a window in `tauri.conf.json`.
#[derive(Clone, Copy)]
pub struct Panel {
    /// The label of the window.
    pub label: &'static str,
    /// How many levels it is over the windows that apps keep in front of the
    /// rest, which are on `NSFloatingWindowLevel`.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub above_floating: isize,
    /// Whether it can have the keyboard as it is made, which it has while it is in sight alone.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub takes_keyboard: bool,
}

/// How the user left a panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Left {
    /// For something else that has the keyboard, or is about to take it.
    ForAnApp,
    /// For nothing that takes the keyboard, such as the Dock or the menu bar.
    ForNoApp,
}

/// Whose window a click went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Owner {
    /// An app with a Dock icon, or the one in front.
    App,
    Dock,
    Other,
}

/// How a click on a window of another process leaves the panel, or `None`
/// when it does not: on what macOS shows over the work at hand, such as the
/// candidates of an input method, the tools of a screenshot or a notification.
/// Some of those are on the layers of the Dock and the menu bar, so it takes
/// more than the layer to tell them apart. `plain` is a click with the main
/// button and without ⌘: any other leaves the app it is on where it is.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn left_by_click(owner: Owner, layer: i64, in_the_menu_bar: bool, plain: bool) -> Option<Left> {
    match owner {
        Owner::App if plain => Some(Left::ForAnApp),
        Owner::App | Owner::Dock => Some(Left::ForNoApp),
        // The wallpaper is on layers below those of apps.
        Owner::Other if layer < 0 || in_the_menu_bar => Some(Left::ForNoApp),
        Owner::Other => None,
    }
}

/// Whether a panel keeps a key pressed with ⌘ alone from the menu of Hako: ⌘Q
/// and ⌘H, which quit and hide Hako in its other windows, are pressed by
/// mistake in a panel, or for the app under it. `key` is what the key
/// types while ⌘ is held.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn keeps_from_the_menu(key: &str) -> bool {
    ["q", "h"].iter().any(|kept| key.eq_ignore_ascii_case(kept))
}

/// Whether a panel can have the keyboard now, which macOS asks before it gives it
/// one: also as another window of Hako hides, when the keyboard goes to the window
/// behind it that can have it. A panel that is on the screen out of sight, for its
/// page to draw, is asked too, and would keep what the user types next from the app
/// they work in. `alpha` is how much of the panel is seen, from 0 to 1.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn can_have_keyboard(takes_keyboard: bool, alpha: f64) -> bool {
    takes_keyboard && alpha > 0.0
}

/// How far the glass is tinted toward black in dark mode and toward white in
/// light mode on the major version of macOS, so that the names on it read over
/// a page of the other brightness too. On macOS 26 it is as dark as Spotlight;
/// macOS 27 draws the glass much darker on its own, and the same tint there
/// leaves it black.
fn glass_tint(macos: u64) -> f64 {
    if macos >= 27 { 0.3 } else { 0.85 }
}

impl Panel {
    /// Makes the panel, finishes it to the material `tauri.conf.json` put behind
    /// the page, and records which material that is. Once, before the panel is
    /// first shown and after Tauri has made the window. `left` is called each time the
    /// user leaves it, and with how.
    pub fn make(self, app: &AppHandle, left: impl Fn(Left) + 'static) {
        let label = self.label;
        let window = app
            .get_webview_window(label)
            .expect("the window of a panel is made before the panel");
        if let Err(error) = self.move_in(&window, left) {
            log::error!("failed to make the panel of the {label}: {error}");
        }
        let tint = glass_tint(system::version().major);
        match material::finish(self, self.corner_radius(app), tint) {
            Ok(Material::LiquidGlass) => {
                log::info!(
                    "the {label} shows Liquid Glass, tinted {:.0}%",
                    tint * 100.0
                );
            }
            Ok(Material::Hud) => log::info!("the {label} shows the HUD"),
            Ok(Material::None) => log::error!("the {label} has no material"),
            Err(error) => log::error!("failed to finish the material of the {label}: {error}"),
        }
    }

    /// The radius of the corners `tauri.conf.json` gives the window effect.
    fn corner_radius(self, app: &AppHandle) -> f64 {
        app.config()
            .app
            .windows
            .iter()
            .find(|window| window.label == self.label)
            .and_then(|window| window.window_effects.as_ref())
            .and_then(|effects| effects.radius)
            .unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glass_is_tinted_as_dark_as_spotlight_on_macos_26() {
        assert_eq!(glass_tint(26), 0.85);
    }

    #[test]
    fn the_glass_is_tinted_less_from_macos_27_which_draws_it_darker() {
        assert_eq!(glass_tint(27), 0.3);
        assert_eq!(glass_tint(28), 0.3);
    }

    #[test]
    fn a_panel_in_sight_can_have_the_keyboard() {
        assert!(can_have_keyboard(true, 1.0));
        // As a panel that fades is, on its way.
        assert!(can_have_keyboard(true, 0.1));
    }

    #[test]
    fn a_panel_out_of_sight_can_have_no_keyboard() {
        assert!(!can_have_keyboard(true, 0.0));
    }

    #[test]
    fn a_panel_that_takes_no_keyboard_can_have_none_in_sight_either() {
        assert!(!can_have_keyboard(false, 1.0));
        assert!(!can_have_keyboard(false, 0.0));
    }

    #[test]
    fn a_click_on_an_app_leaves_for_it_on_whatever_layer_its_window_is() {
        for layer in [0, 3, 25, 101] {
            assert_eq!(
                left_by_click(Owner::App, layer, false, true),
                Some(Left::ForAnApp)
            );
        }
    }

    #[test]
    fn a_click_that_leaves_an_app_where_it_is_leaves_for_no_app() {
        assert_eq!(
            left_by_click(Owner::App, 0, false, false),
            Some(Left::ForNoApp)
        );
    }

    #[test]
    fn a_click_on_the_wallpaper_the_dock_or_the_menu_bar_leaves_for_no_app() {
        for (owner, layer, in_the_menu_bar) in [
            (Owner::Other, -2_147_483_624, false),
            (Owner::Dock, 20, false),
            (Owner::Other, 24, true),
            (Owner::Other, 25, true),
        ] {
            assert_eq!(
                left_by_click(owner, layer, in_the_menu_bar, true),
                Some(Left::ForNoApp)
            );
        }
    }

    #[test]
    fn keeps_quitting_and_hiding_from_the_menu_and_no_other_shortcut() {
        for key in ["q", "Q", "h", "H"] {
            assert!(keeps_from_the_menu(key), "{key}");
        }
        for key in [",", "v", "w", "m", "a", ""] {
            assert!(!keeps_from_the_menu(key), "{key}");
        }
    }

    /// The tools of a screenshot have a window on the layer of the menu bar.
    #[test]
    fn a_click_on_what_macos_shows_over_the_work_leaves_the_panel_showing() {
        for layer in [0, 3, 20, 24, 25, 101, 1499] {
            assert_eq!(left_by_click(Owner::Other, layer, false, true), None);
        }
    }
}
