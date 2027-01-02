//! What the launcher offers of the updates: to look for a newer Hako, and to update
//! to the one that was found. They are the items of the menu bar that can be pressed
//! now, so what `status.rs` says of those goes for these too.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use tauri::{AppHandle, Manager};

use super::Shown;
use crate::app::commands;
use crate::base::items::{self, Item, Listed, Outcome, Report, Source};
use crate::base::launcher;
use crate::support::keyboard;
use crate::support::system::on_main_thread;

const KIND: &str = "update";
const UPDATE: &str = "update";
const ASK: &str = "ask";

/// The source of these items. A clone lists the same ones.
#[derive(Clone)]
pub struct Offers(Arc<Mutex<Arc<[Item]>>>);

impl Offers {
    /// Nothing is offered until the first `show`.
    pub fn new() -> Offers {
        Offers(Arc::new(Mutex::new(Arc::new([]))))
    }

    fn items(&self) -> MutexGuard<'_, Arc<[Item]>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lists what can be done now, and says whether that is something else than before.
    fn list(&self, shown: &Shown) -> bool {
        let offered = offered(shown);
        let mut items = self.items();
        let changed = **items != *offered;
        *items = offered.into();
        changed
    }
}

/// Offers in the launcher what the menu bar shows.
pub fn show(app: &AppHandle, shown: &Shown) {
    if app.state::<Offers>().list(shown) {
        items::changed(app);
    }
}

fn offered(shown: &Shown) -> Vec<Item> {
    let mut offered = Vec::new();
    if let Some((text, true)) = &shown.update {
        offered.push(item(
            UPDATE,
            text,
            "Hako をアップデート",
            &["アップデート", "Update Hako", "Update"],
            "/update.svg",
        ));
    }
    if shown.can_ask {
        offered.push(item(
            ASK,
            "アップデートを確認",
            "Hako のアップデートを確認",
            // The first puts it before the update of the Mac, which only ends on the word.
            &["アップデートを確認", "Check for Hako Updates"],
            "/check-for-updates.svg",
        ));
    }
    offered
}

fn item(key: &str, name: &str, full_name: &str, other_names: &[&str], icon: &str) -> Item {
    let other_names: Vec<String> = other_names.iter().map(ToString::to_string).collect();
    Item::new(
        KIND,
        key,
        full_name.to_owned(),
        &other_names,
        icon.to_owned(),
    )
    .shown_as(name.to_owned())
    .found_by(&["更新".to_owned()])
    .at(commands::PLACE.to_owned())
    .done_at_once()
}

impl Source for Offers {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn listed(&self) -> Listed {
        Listed::complete(Arc::clone(&self.items()))
    }

    /// The page has no more than the hotkey to offer of them, and that of one alone.
    fn has_actions(&self) -> bool {
        true
    }

    fn run(&self, app: &AppHandle, key: &str) -> Outcome {
        let does = match key {
            UPDATE => super::update,
            ASK => super::ask,
            _ => {
                let error = format!("there is nothing to do about updates called {key}");
                log::error!("{error}");
                return Outcome::now(Err(error));
            }
        };
        let (outcome, report) = Outcome::later();
        let (app, key) = (app.clone(), key.to_owned());
        thread::spawn(move || run(&app, &key, does, report));
        outcome
    }
}

/// The id of the item that looks for a newer Hako.
pub fn ask_id() -> String {
    items::id(KIND, ASK)
}

/// Looks for a newer Hako as from the menu bar, whatever is in front.
pub fn ask_by_hotkey(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        // Enter can be one of its keys, and the dialog would take the rest of a long press.
        keyboard::wait_for_enter_to_be_up(|| true);
        let handle = app.clone();
        on_main_thread(&app, move || {
            // As where nothing can be pressed in the menu bar: nothing is done, and nothing hidden.
            if !handle.state::<super::State>().lock().shown().can_ask {
                return;
            }
            launcher::hide(&handle);
            super::ask(&handle);
        });
    });
}

/// Hides the launcher, and does it as from the menu bar.
fn run(app: &AppHandle, key: &str, does: fn(&AppHandle), report: Report) {
    // The dialog with the answer would take the rest of a long press for its button.
    keyboard::wait_for_enter_to_be_up(|| true);
    let (handle, id) = (app.clone(), items::id(KIND, key));
    let done = on_main_thread(app, move || {
        // The user may have left the launcher meanwhile. What they chose may also have
        // become impossible just before: then the launcher stays, with what is possible
        // now, instead of hiding with nothing done.
        let shown = handle.state::<super::State>().lock().shown();
        let is_offered = offered(&shown).iter().any(|item| item.id() == id);
        let does_it = is_offered && launcher::shows(&handle, launcher::Screen::Items);
        if does_it {
            launcher::hide(&handle);
            does(&handle);
        }
        does_it
    });
    if done == Some(true) {
        report.send(Ok(()));
    } else {
        report.send_nothing();
    }
}

#[cfg(test)]
mod tests {
    use super::super::status::{Icon, Release, Status};
    use super::*;
    use crate::app::commands::Commands;
    use crate::support::search::{self, Rank, Searchable};
    use std::time::SystemTime;

    fn shown(update: Option<(&str, bool)>, can_ask: bool) -> Shown {
        Shown {
            icon: Icon::Plain,
            update: update.map(|(text, enabled)| (text.to_owned(), enabled)),
            can_ask,
        }
    }

    fn names(offers: &Offers) -> Vec<String> {
        let listed = offers.listed();
        assert!(listed.complete);
        listed
            .items
            .iter()
            .map(|item| item.name().to_owned())
            .collect()
    }

    const NEWER: Option<(&str, bool)> = Some(("アップデート（v0.22.0）", true));

    #[test]
    fn offers_what_can_be_pressed_in_the_menu_bar_at_each_time() {
        let now = SystemTime::now();
        let mut status = Status::<(), ()>::new(now);
        let offers = Offers::new();
        let lists = |status: &Status<(), ()>, expected: &[&str]| {
            offers.list(&status.shown());
            assert_eq!(names(&offers), expected);
        };
        lists(&status, &["アップデートを確認"]);
        // A look of Hako's own does not keep the user from asking.
        status.look_when_due(now);
        lists(&status, &["アップデートを確認"]);
        status.ask();
        lists(&status, &[]);
        let release = Release {
            version: "0.22.0".to_owned(),
            package: (),
        };
        status.looked(Ok(Some(release)), now);
        // The answer is on the screen.
        lists(&status, &[]);
        status.answered();
        lists(&status, &["アップデート（v0.22.0）", "アップデートを確認"]);
        status.update();
        lists(&status, &[]);
    }

    #[test]
    fn says_when_what_it_offers_has_changed() {
        let offers = Offers::new();
        assert!(offers.list(&shown(None, true)));
        assert_eq!(offers.listed().items[0].id(), ask_id());
        assert!(!offers.list(&shown(None, true)));
        assert!(offers.list(&shown(NEWER, true)));
        assert!(offers.list(&shown(Some(("アップデート（v0.23.0）", true)), true)));
        assert!(offers.list(&shown(None, false)));
        // An item that cannot be pressed is as one that is not there.
        assert!(!offers.list(&shown(Some(("アップデート中…", false)), false)));
    }

    #[test]
    fn shows_each_as_a_thing_hako_does_at_once_with_an_icon_that_is_there() {
        for item in offered(&shown(NEWER, true)) {
            assert_eq!(item.place(), Some("Hako"));
            assert_eq!(item.clone().done_at_once(), item);
            let icon = format!("{}/../public{}", env!("CARGO_MANIFEST_DIR"), item.icon());
            assert!(std::path::Path::new(&icon).is_file(), "{icon}");
        }
    }

    /// What is found among these, the commands of Hako, some apps, and the pane and the
    /// setting of the Mac for its own updates.
    fn found(update: Option<(&str, bool)>, query: &str) -> Vec<String> {
        let other = |kind, name: &str, english: &str| {
            Item::new(
                kind,
                name,
                name.to_owned(),
                &[english.to_owned()],
                String::new(),
            )
        };
        let apps = [
            other("app", "カレンダー", "Calendar"),
            other("app", "メモ", "Notes"),
            other("app", "写真", "Photos"),
            other("app", "計算機", "Calculator"),
            other("app", "辞書", "Dictionary"),
            other("app", "Google Chrome", "Google Chrome"),
            other("app", "Slack", "Slack"),
            other("app", "Safari", "Safari"),
            other("app", "Notion", "Notion"),
            other("app", "Docker", "Docker"),
            other("app", "Microsoft AutoUpdate", "Microsoft AutoUpdate"),
        ];
        let settings = [
            other("setting", "ソフトウェアアップデート", "Software Update"),
            other("setting", "自動アップデート", "Automatic Updates").ranked(Rank::Inside),
        ];
        let commands = Commands::all().listed().items;
        let offered = offered(&shown(update, true));
        search::search(
            [&apps[..], &settings[..], &commands[..], &offered[..]],
            query,
            |_| 0.0,
        )
        .into_iter()
        .map(|item| item.name().to_owned())
        .collect()
    }

    #[test]
    fn is_found_before_the_updates_of_the_mac() {
        for query in ["アップデート", "あっぷでーと", "ｱｯﾌﾟﾃﾞｰﾄ", "あっぷ"]
        {
            assert_eq!(
                found(None, query),
                [
                    "アップデートを確認",
                    "ソフトウェアアップデート",
                    "自動アップデート"
                ],
                "{query}"
            );
        }
    }

    #[test]
    fn puts_the_update_there_is_before_looking_for_one() {
        for query in ["アップデート", "あっぷでーと"] {
            assert_eq!(
                found(NEWER, query)[..3],
                [
                    "アップデート（v0.22.0）",
                    "アップデートを確認",
                    "ソフトウェアアップデート"
                ],
                "{query}"
            );
        }
    }

    #[test]
    fn is_found_by_the_other_words_for_it() {
        for query in ["更新", "確認", "check for updates", "hako アップデート"] {
            assert_eq!(found(None, query), ["アップデートを確認"], "{query}");
        }
        assert_eq!(found(NEWER, "update")[0], "アップデート（v0.22.0）");
    }

    #[test]
    fn leaves_the_settings_first_by_the_name_of_hako() {
        assert_eq!(
            found(NEWER, "hako"),
            [
                "設定",
                "ログの書き出し",
                "Hako を再起動",
                "アップデートを確認",
                "アップデート（v0.22.0）"
            ]
        );
    }

    #[test]
    fn comes_after_an_app_whose_name_is_being_typed() {
        for (app, typed) in [
            ("カレンダー", "Calendar"),
            ("Google Chrome", "Google Chrome"),
            ("Google Chrome", "Chrome"),
            ("Slack", "Slack"),
            ("Safari", "Safari"),
            ("Notion", "Notion"),
            ("Docker", "Docker"),
        ] {
            for letters in 2..=typed.len() {
                let query = &typed[..letters];
                let found = found(NEWER, query);
                let place = |name: &str| found.iter().position(|item| item == name);
                assert!(place(app).is_some(), "{query}");
                for ours in ["アップデートを確認", "アップデート（v0.22.0）"] {
                    assert!(
                        place(ours).is_none_or(|ours| place(app) < Some(ours)),
                        "{query}: {found:?}"
                    );
                }
            }
        }
    }
}
