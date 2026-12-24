//! Which of the windows macOS has are windows to the user. It keeps many more: of
//! menus, of what an app put away without closing it, and tabs behind another. The
//! window server knows them apart, so no app is asked, which could hang. Pure, no
//! Tauri types.

use super::layout::Size;
use super::order::{App, Id};

/// A window as the window server has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub id: Id,
    pub app: App,
    pub app_name: String,
    pub title: Option<String>,
    pub size: Size,
    pub layer: i64,
    pub alpha: f64,
    /// The window it belongs to, as a sheet does, or 0.
    pub parent: Id,
    pub attributes: u64,
    pub tags: u64,
    /// The desktops it is on. A tab behind another is on none.
    pub desktops: Vec<u64>,
}

/// A window the user can go to.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: Id,
    pub app: App,
    pub app_name: String,
    pub title: String,
    pub size: Size,
    pub in_the_dock: bool,
    pub desktops: Vec<u64>,
}

/// Bits of what the window server says of a window. They are not public: which is
/// which was read from yabai's source, and checked on macOS 26 and 27.
mod bits {
    /// Of the attributes: it is on its desktop, whether that shows or not.
    pub const ON_ITS_DESKTOP: u64 = 1 << 1;
    /// Of the tags: an ordinary window.
    pub const DOCUMENT: u64 = 1;
    /// Of the tags: both, for one that floats over the others of its app and is
    /// shown for the user to work in.
    pub const FLOATING: u64 = 1 << 1;
    pub const MODAL: u64 = 1 << 31;
    /// Of the tags: its app is hidden, with ⌘H.
    pub const HIDDEN: u64 = 1 << 39;
    /// Of the tags: it is in the Dock.
    pub const IN_THE_DOCK: u64 = 1 << 60;
}

impl Seen {
    fn is_a_window(&self) -> bool {
        let shaped = self.tags & bits::DOCUMENT != 0
            || (self.tags & bits::FLOATING != 0 && self.tags & bits::MODAL != 0);
        let kept = self.attributes & bits::ON_ITS_DESKTOP != 0
            || self.tags & (bits::HIDDEN | bits::IN_THE_DOCK) != 0;
        self.layer == 0
            && self.parent == 0
            && self.alpha > 0.0
            && shaped
            && kept
            && !self.desktops.is_empty()
    }
}

/// The windows among them, in the order they come in.
pub fn windows(seen: Vec<Seen>) -> Vec<Window> {
    seen.into_iter()
        .filter(Seen::is_a_window)
        .map(|seen| Window {
            id: seen.id,
            app: seen.app,
            title: seen
                .title
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| seen.app_name.clone()),
            app_name: seen.app_name,
            size: seen.size,
            in_the_dock: seen.tags & bits::IN_THE_DOCK != 0,
            desktops: seen.desktops,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What macOS 26 and 27 said of an ordinary window that shows.
    fn shown() -> Seen {
        Seen {
            id: 1,
            app: 7,
            app_name: "Notes".into(),
            title: Some("Plans".into()),
            size: Size {
                width: 700.0,
                height: 482.0,
            },
            layer: 0,
            alpha: 1.0,
            parent: 0,
            attributes: 0x3,
            tags: 0x0300_0001_0048_2001,
            desktops: vec![1],
        }
    }

    fn ids(seen: Vec<Seen>) -> Vec<Id> {
        windows(seen).iter().map(|window| window.id).collect()
    }

    #[test]
    fn lists_windows_wherever_the_user_left_them() {
        let in_the_dock = Seen {
            id: 2,
            attributes: 0x1,
            tags: 0x1300_0001_0048_0001,
            ..shown()
        };
        let of_a_hidden_app = Seen {
            id: 3,
            attributes: 0x1,
            tags: 0x0300_0081_0048_0001,
            ..shown()
        };
        let in_full_screen = Seen {
            id: 4,
            tags: 0x0300_0401_0008_2401,
            desktops: vec![14],
            ..shown()
        };

        let listed = windows(vec![shown(), in_the_dock, of_a_hidden_app, in_full_screen]);

        let away: Vec<_> = listed
            .iter()
            .map(|window| (window.id, window.in_the_dock))
            .collect();
        assert_eq!(away, [(1, false), (2, true), (3, false), (4, false)]);
        assert_eq!(listed[3].desktops, [14]);
    }

    #[test]
    fn leaves_out_what_is_no_window_to_the_user() {
        let put_away = Seen {
            attributes: 0x1,
            tags: 0x0300_0001_0048_0001,
            ..shown()
        };
        let behind_another_tab = Seen {
            desktops: vec![],
            ..put_away.clone()
        };
        for (what, seen) in [
            ("put away but not closed", put_away),
            ("a tab behind another", behind_another_tab),
            (
                "over the others, as a menu",
                Seen {
                    layer: 101,
                    ..shown()
                },
            ),
            (
                "clear",
                Seen {
                    alpha: 0.0,
                    ..shown()
                },
            ),
            (
                "part of another",
                Seen {
                    parent: 9,
                    ..shown()
                },
            ),
            ("no window by its shape", Seen { tags: 0, ..shown() }),
        ] {
            assert!(ids(vec![seen]).is_empty(), "{what}");
        }
    }

    #[test]
    fn a_floating_window_counts_when_the_user_works_in_it() {
        let palette = Seen {
            tags: bits::FLOATING,
            ..shown()
        };
        let asking = Seen {
            tags: bits::FLOATING | bits::MODAL,
            ..shown()
        };
        let modal_alone = Seen {
            tags: bits::MODAL,
            ..shown()
        };
        assert!(ids(vec![palette, modal_alone]).is_empty());
        assert_eq!(ids(vec![asking]), [1]);
    }

    #[test]
    fn a_window_without_a_title_has_the_name_of_its_app() {
        for title in [None, Some(String::new()), Some(" ".into())] {
            let listed = windows(vec![Seen { title, ..shown() }]);
            assert_eq!(listed[0].title, "Notes");
        }
        assert_eq!(windows(vec![shown()])[0].title, "Plans");
    }
}
