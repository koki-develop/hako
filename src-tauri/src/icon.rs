//! Drawing an icon that macOS has for a page: of an app (`apps/icons.rs`), or of
//! a kind of file in the clipboard history.

mod platform;

use tauri::Theme;

pub use platform::*;

/// The side of an icon in a row of the launcher, in pixels: the 28 points it is
/// shown at, on a display with two pixels to a point.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const IN_A_ROW: u8 = 56;

/// Whether macOS draws in light or in dark. An icon in some of the styles of
/// System Settings, such as Tinted, is drawn otherwise in each.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    Light,
    Dark,
}

impl From<Theme> for Appearance {
    fn from(theme: Theme) -> Appearance {
        match theme {
            Theme::Dark => Appearance::Dark,
            _ => Appearance::Light,
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
pub mod testing {
    /// The width and the height a PNG says it has.
    pub fn png_size(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (number(16), number(20))
    }
}
