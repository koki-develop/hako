//! What the page of the switcher is told. Its side of it is `src/switcher/backend.ts`.
//! Pure, no Tauri types.

use serde::Serialize;

use super::flow::List;
use super::order::Id;
use super::windows::Window;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Told {
    /// Draw these windows, and say the number back once they are drawn.
    Draw {
        round: u64,
        room_height: f64,
        tiles: Vec<Tile>,
        #[serde(flatten)]
        choice: Choice,
    },
    Choose {
        round: u64,
        #[serde(flatten)]
        choice: Choice,
    },
    /// The picture of the window is at this address now.
    Picture { id: Id, picture: String },
    /// The list is out of sight.
    Over,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    id: Id,
    title: String,
    app: String,
    icon: String,
    picture: Option<String>,
    left: f64,
    top: f64,
    width: f64,
    picture_width: f64,
    picture_height: f64,
}

/// The chosen window, and how far the rows are scrolled for it to be seen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Choice {
    chosen: Id,
    scrolled: f64,
}

/// The list as the page shows it.
#[derive(Debug, Default)]
pub struct Page {
    /// Which list it is, counted from the start of Hako.
    round: u64,
    first_row: usize,
}

impl Page {
    /// Another list than before.
    pub fn begin(&mut self) {
        self.round += 1;
        self.first_row = 0;
    }

    pub fn is_of(&self, round: u64) -> bool {
        self.round == round
    }

    pub fn round(&self) -> u64 {
        self.round
    }

    /// `icon` and `picture` give the address of that of a window.
    pub fn draw(
        &mut self,
        list: &List,
        icon: impl Fn(&Window) -> String,
        picture: impl Fn(Id) -> Option<String>,
    ) -> Told {
        let tiles = list.windows.iter().zip(&list.layout.tiles);
        let tiles = tiles.map(|(window, tile)| Tile {
            id: window.id,
            title: window.title.clone(),
            app: window.app_name.clone(),
            icon: icon(window),
            picture: picture(window.id),
            left: tile.x,
            top: list.layout.top_of(tile.row),
            width: tile.width,
            picture_width: tile.picture.width,
            picture_height: tile.picture.height,
        });
        Told::Draw {
            round: self.round,
            room_height: list.layout.picture_height,
            tiles: tiles.collect(),
            choice: self.choice(list),
        }
    }

    pub fn choose(&mut self, list: &List) -> Told {
        Told::Choose {
            round: self.round,
            choice: self.choice(list),
        }
    }

    fn choice(&mut self, list: &List) -> Choice {
        let chosen = list
            .windows
            .iter()
            .position(|window| window.id == list.chosen);
        if let Some(chosen) = chosen {
            self.first_row = list.layout.first_row(chosen, self.first_row);
        }
        Choice {
            chosen: list.chosen,
            scrolled: list.layout.top_of(self.first_row),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::super::layout::{Layout, Size};
    use super::*;

    const DISPLAY: Size = Size {
        width: 1470.0,
        height: 956.0,
    };

    fn windows(count: Id) -> Vec<Window> {
        let window = |id| Window {
            id,
            app: 10,
            app_name: "Notes".into(),
            title: format!("Plan {id}"),
            size: Size {
                width: 1200.0,
                height: 800.0,
            },
            in_the_dock: false,
            desktops: vec![1],
        };
        (1..=count).map(window).collect()
    }

    fn layout(windows: &[Window]) -> Layout {
        let sizes: Vec<Size> = windows.iter().map(|window| window.size).collect();
        Layout::of(&sizes, DISPLAY)
    }

    fn json(told: &Told) -> Value {
        serde_json::to_value(told).expect("JSON")
    }

    #[test]
    fn tells_the_page_by_the_names_it_knows() {
        let windows = windows(2);
        let layout = layout(&windows);
        let list = List {
            windows: &windows,
            chosen: 2,
            layout: &layout,
        };
        let mut page = Page::default();
        page.begin();
        let icon = |window: &Window| format!("icon of {}", window.app);
        let picture = |id| (id == 1).then(|| "the first".to_owned());

        let tile = |id: Id, left: f64, picture: Option<&str>| {
            json!({
                "id": id,
                "title": format!("Plan {id}"),
                "app": "Notes",
                "icon": "icon of 10",
                "picture": picture,
                "left": left,
                "top": 0.0,
                "width": 410.0,
                "pictureWidth": 390.0,
                "pictureHeight": 260.0,
            })
        };
        assert_eq!(
            json(&page.draw(&list, icon, picture)),
            json!({
                "kind": "draw",
                "round": 1,
                "roomHeight": 260.0,
                "tiles": [tile(1, 0.0, Some("the first")), tile(2, 414.0, None)],
                "chosen": 2,
                "scrolled": 0.0,
            })
        );
        assert_eq!(
            json(&page.choose(&list)),
            json!({ "kind": "choose", "round": 1, "chosen": 2, "scrolled": 0.0 })
        );
        let picture = Told::Picture {
            id: 2,
            picture: "the second".to_owned(),
        };
        assert_eq!(
            json(&picture),
            json!({ "kind": "picture", "id": 2, "picture": "the second" })
        );
        assert_eq!(json(&Told::Over), json!({ "kind": "over" }));
    }

    #[test]
    fn scrolls_to_the_choice_and_begins_at_the_top_again() {
        let windows = windows(40);
        let layout = layout(&windows);
        let mut page = Page::default();
        let scrolled = |page: &mut Page, chosen| {
            let list = List {
                windows: &windows,
                chosen,
                layout: &layout,
            };
            json(&page.choose(&list))["scrolled"].as_f64()
        };
        page.begin();
        assert_eq!(scrolled(&mut page, 1), Some(0.0));
        let last = scrolled(&mut page, 40);
        assert!(last > Some(0.0));
        // The one before it is in sight.
        assert_eq!(scrolled(&mut page, 39), last);
        page.begin();
        assert_eq!(scrolled(&mut page, 2), Some(0.0));
    }

    #[test]
    fn what_the_page_says_of_the_list_before_is_not_of_this_one() {
        let mut page = Page::default();
        page.begin();
        let before = page.round();
        assert!(page.is_of(before));
        page.begin();
        assert!(!page.is_of(before));
        assert!(page.is_of(page.round()));
    }
}
