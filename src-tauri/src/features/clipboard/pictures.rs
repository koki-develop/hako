//! The addresses the page asks for the pictures of the clipboard history at: the
//! images, and the icons of the kinds of file. No Tauri types.
//!
//! The icon of a file is that of its kind, by its name alone: the list never waits
//! for the disk a file is on.

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::support::icon::{Appearance, IN_A_ROW};

/// The scheme of the addresses, which the content security policy allows.
pub const SCHEME: &str = "clipboard";

/// The side of the icon of a file that is shown alone, in pixels: 64 points.
const ALONE: u8 = 128;

/// What the page asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Asked {
    /// The smaller image of this number.
    Image(i64),
    Icon(Icon),
}

/// The icon of a kind of file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    /// The last part of the name, or nothing.
    pub extension: String,
    /// An app is a folder too.
    pub is_folder: bool,
    pub appearance: Appearance,
    /// In pixels.
    pub side: u8,
}

impl Icon {
    /// That of the file at the place, a URL that ends with "/" for a folder.
    pub fn of(place: &str, name: &str, appearance: Appearance) -> Icon {
        let extension = match name.rsplit_once('.') {
            // Such as ".zshrc".
            Some(("", _)) | None => "",
            Some((_, extension)) => extension,
        };
        Icon {
            extension: extension.to_lowercase(),
            is_folder: place.ends_with('/'),
            appearance,
            side: IN_A_ROW,
        }
    }

    pub fn alone(self) -> Icon {
        Icon {
            side: ALONE,
            ..self
        }
    }

    pub fn address(&self) -> String {
        let kind = if self.is_folder { "folder" } else { "file" };
        let appearance = match self.appearance {
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        };
        let extension = utf8_percent_encode(&self.extension, NON_ALPHANUMERIC);
        format!(
            "{SCHEME}://localhost/{kind}/{appearance}/{}/{extension}",
            self.side
        )
    }
}

pub fn address_of_image(id: i64) -> String {
    format!("{SCHEME}://localhost/image/{id}")
}

/// What an address asks for, given the part of it that follows the host.
pub fn asked_at(address_path: &str) -> Option<Asked> {
    let parts: Vec<&str> = address_path.strip_prefix('/')?.split('/').collect();
    match parts[..] {
        ["image", id] => id.parse().ok().map(Asked::Image),
        [kind @ ("file" | "folder"), appearance, side, extension] => Some(Asked::Icon(Icon {
            extension: percent_decode_str(extension)
                .decode_utf8()
                .ok()?
                .into_owned(),
            is_folder: kind == "folder",
            appearance: match appearance {
                "light" => Appearance::Light,
                "dark" => Appearance::Dark,
                _ => return None,
            },
            side: side
                .parse()
                .ok()
                .filter(|side| [IN_A_ROW, ALONE].contains(side))?,
        })),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(address: &str) -> &str {
        address.strip_prefix("clipboard://localhost").unwrap()
    }

    #[test]
    fn asks_for_an_image_by_its_number() {
        assert_eq!(
            asked_at(path(&address_of_image(12))),
            Some(Asked::Image(12))
        );
    }

    #[test]
    fn asks_for_the_icon_of_a_file_by_the_end_of_its_name() {
        for (place, name, extension, is_folder) in [
            ("file:///a/b.PDF", "b.PDF", "pdf", false),
            ("file:///a/b.tar.gz", "b.tar.gz", "gz", false),
            ("file:///a/Safari.app/", "Safari.app", "app", true),
            ("file:///a/bills/", "bills", "", true),
            ("file:///a/Makefile", "Makefile", "", false),
            ("file:///a/.zshrc", ".zshrc", "", false),
            ("file:///a/b.%2Fc%3F", "b./c?", "/c?", false),
        ] {
            for appearance in [Appearance::Light, Appearance::Dark] {
                let icon = Icon::of(place, name, appearance);
                assert_eq!(
                    (icon.extension.as_str(), icon.is_folder),
                    (extension, is_folder),
                    "{place}"
                );
                for icon in [icon.clone(), icon.alone()] {
                    assert_eq!(asked_at(path(&icon.address())), Some(Asked::Icon(icon)));
                }
            }
        }
    }

    #[test]
    fn answers_no_other_address() {
        for path in [
            "",
            "/",
            "/image/",
            "/image/x",
            "/image/1/2",
            "/file/light/56",
            "/file/blue/56/pdf",
            "/file/light/57/pdf",
            "/disk/light/56/pdf",
        ] {
            assert_eq!(asked_at(path), None, "{path}");
        }
    }
}
