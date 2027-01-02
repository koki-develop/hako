//! Each place a window can be moved to, as the source of items of kind `window`. They are
//! found by typing: with nothing typed, only the ones used lately are listed.

use std::sync::{Arc, mpsc};
use std::thread;

use tauri::AppHandle;

use super::{NEEDED, Place, move_window};
use crate::base::items::{self, Item, Listed, Outcome, Report, Source};
use crate::base::launcher;
use crate::support::keyboard;
use crate::support::search::Rank;
use crate::support::system::on_main_thread;

const KIND: &str = "window";

/// What they are for, which the launcher shows after the name.
const FOR: &str = "ウィンドウ";

struct Action {
    place: Place,
    /// What it is known by in what Hako remembers, so it never changes. The settings
    /// know its hotkey by the same.
    key: &'static str,
    name: &'static str,
    /// How the name is read, which is what is typed before it is converted.
    read: &'static str,
    english: &'static str,
    /// The address of its icon, a file in `public/`.
    icon: &'static str,
}

const ACTIONS: &[Action] = &[
    Action {
        place: Place::LeftHalf,
        key: "leftHalf",
        name: "左半分",
        read: "ひだりはんぶん",
        english: "Left Half",
        icon: "/left-half.svg",
    },
    Action {
        place: Place::RightHalf,
        key: "rightHalf",
        name: "右半分",
        read: "みぎはんぶん",
        english: "Right Half",
        icon: "/right-half.svg",
    },
    Action {
        place: Place::TopHalf,
        key: "topHalf",
        name: "上半分",
        read: "うえはんぶん",
        english: "Top Half",
        icon: "/top-half.svg",
    },
    Action {
        place: Place::BottomHalf,
        key: "bottomHalf",
        name: "下半分",
        read: "したはんぶん",
        english: "Bottom Half",
        icon: "/bottom-half.svg",
    },
    Action {
        place: Place::Maximized,
        key: "maximized",
        name: "最大化",
        read: "さいだいか",
        english: "Maximize",
        icon: "/maximized.svg",
    },
];

impl Action {
    fn item(&self) -> Item {
        // One name of all its words, so that words of different ones, as in "window 左",
        // find it too.
        let words = [
            self.name,
            self.read,
            FOR,
            "ウインドウ",
            "Window",
            self.english,
        ];
        Item::new(KIND, self.key, words.join(" "), &[], self.icon.to_owned())
            .shown_as(self.name.to_owned())
            .at(FOR.to_owned())
            // Its many letters would come for almost anything typed.
            .ranked(Rank::AsTyped)
            .needing(&NEEDED)
            .done_at_once()
    }
}

pub struct Actions {
    items: Arc<[Item]>,
}

impl Actions {
    pub fn new() -> Actions {
        Actions {
            items: ACTIONS.iter().map(Action::item).collect(),
        }
    }
}

impl Source for Actions {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn listed(&self) -> Listed {
        Listed::complete(Arc::clone(&self.items))
    }

    /// The page has no more than the hotkey to offer of them.
    fn has_actions(&self) -> bool {
        true
    }

    fn run(&self, app: &AppHandle, key: &str) -> Outcome {
        let Some(place) = find(key) else {
            let error = format!("no window can be moved to {key}");
            log::error!("{error}");
            return Outcome::now(Err(error));
        };
        let (outcome, report) = Outcome::later();
        let app = app.clone();
        thread::spawn(move || run(&app, place, report));
        outcome
    }
}

/// The id of the item that moves a window there.
pub fn item(place: Place) -> Option<String> {
    let action = ACTIONS.iter().find(|action| action.place == place)?;
    Some(items::id(KIND, action.key))
}

fn find(key: &str) -> Option<Place> {
    let action = ACTIONS.iter().find(|action| action.key == key)?;
    Some(action.place)
}

fn run(app: &AppHandle, place: Place, report: Report) {
    keyboard::wait_for_enter_to_be_up(|| true);
    let (tell, told) = mpsc::channel();
    let handle = app.clone();
    on_main_thread(app, move || {
        // The user may have left the launcher meanwhile.
        if launcher::shows(&handle, launcher::Screen::Items) {
            move_window(&handle, place, move |is_there| {
                let _ = tell.send(is_there);
            });
        }
    });
    // Nobody tells when no app got the keyboard after the launcher.
    if told.recv() == Ok(true) {
        report.send(Ok(()));
    } else {
        report.send_nothing();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::items::id;
    use crate::support::search;

    /// The names of what `query` finds among an app, a setting inside another and these.
    fn found(query: &str) -> Vec<String> {
        let app = |name: &str| Item::new("app", name, name.to_owned(), &[], String::new());
        let others = [
            app("Night Owl"),
            app("Microsoft Word"),
            Item::new(
                "setting",
                "a",
                "ウィンドウの整理".to_owned(),
                &[],
                String::new(),
            )
            .ranked(Rank::Inside),
        ];
        let actions = Actions::new().listed().items;
        search::search([&others[..], &actions[..]], query, |_| 0.0)
            .into_iter()
            .map(|item| search::Searchable::name(item).to_owned())
            .collect()
    }

    #[test]
    fn has_an_action_for_each_place_by_the_name_the_settings_know_it_by() {
        let places: Vec<Place> = ACTIONS.iter().map(|action| action.place).collect();
        assert_eq!(places, Place::ALL);
        for action in ACTIONS {
            assert_eq!(serde_json::to_value(action.place).unwrap(), action.key);
            assert_eq!(find(action.key), Some(action.place));
        }
        assert_eq!(find("center"), None);
        assert_eq!(
            Actions::new().listed().items[0].id(),
            id("window", "leftHalf")
        );
    }

    #[test]
    fn finds_an_action_by_its_name_how_it_is_read_and_english() {
        for query in ["左半分", "左", "ひだり", "left half", "half left", "LEFT"] {
            assert_eq!(found(query), ["左半分"], "{query}");
        }
        for query in ["最大化", "さいだい", "maximize", "max"] {
            assert_eq!(found(query), ["最大化"], "{query}");
        }
        assert_eq!(found("半分").len(), 4);
    }

    #[test]
    fn finds_all_of_them_by_what_they_are_for_before_what_is_inside_another() {
        for query in ["ウィンドウ", "うぃんどう"] {
            assert_eq!(
                found(query),
                [
                    "上半分",
                    "下半分",
                    "右半分",
                    "左半分",
                    "最大化",
                    "ウィンドウの整理"
                ],
                "{query}"
            );
        }
        for query in ["ウインドウ", "window", "win"] {
            assert_eq!(found(query).len(), 5, "{query}");
        }
        for query in ["window 左", "左 ウィンドウ", "window left"] {
            assert_eq!(found(query), ["左半分"], "{query}");
        }
    }

    #[test]
    fn is_not_found_by_letters_that_are_not_next_to_each_other() {
        assert_eq!(found("night"), ["Night Owl"]);
        assert_eq!(found("word"), ["Microsoft Word"]);
        assert!(found("lfthlf").is_empty());
    }

    #[test]
    fn comes_after_an_app_that_matches_as_well() {
        assert_eq!(found("n")[0], "Night Owl");
        assert_eq!(found("w")[0], "Microsoft Word");
    }

    #[test]
    fn has_an_icon_of_its_own_for_each_action() {
        let public = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../public");
        for action in ACTIONS {
            let file = public.join(action.icon.trim_start_matches('/'));
            assert!(file.is_file(), "{}", file.display());
            let name = action.icon.replace(['/', '-'], "").replace(".svg", "");
            assert_eq!(name, action.key.to_lowercase());
        }
    }
}
