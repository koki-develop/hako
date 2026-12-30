//! The schedules of the Bots in the launcher. One opens the settings of its Bot, where the
//! user sees what is to be done and stops it.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use tauri::AppHandle;

use super::screen;
use crate::base::items::{self, Item, Listed, Outcome, Source};

const KIND: &str = "schedule";
const PLACE: &str = "スケジュール";
const ICON: &str = "/bots.svg";

/// Those there are, once somebody looked.
#[derive(Clone, Default)]
pub struct Schedules(Arc<Mutex<Option<Arc<[Item]>>>>);

impl Schedules {
    /// Looks which there are, not on this thread, as that can wait for a file.
    pub fn look(&self, app: &AppHandle) {
        let (schedules, app) = (self.clone(), app.clone());
        thread::spawn(move || {
            let all = screen::schedules(&app);
            if schedules.list(all.into_iter().map(|(key, name)| item(&key, name))) {
                items::changed(&app);
            }
        });
    }

    /// Whether they are others than before.
    fn list(&self, now: impl Iterator<Item = Item>) -> bool {
        let now: Arc<[Item]> = now.collect();
        let mut listed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let is_new = listed.as_ref() != Some(&now);
        *listed = Some(now);
        is_new
    }
}

fn item(key: &str, name: String) -> Item {
    Item::new(KIND, key, name, &[], ICON.into())
        .found_by(&[PLACE.into()])
        .at(PLACE.into())
        .of_ai()
}

impl Source for Schedules {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn listed(&self) -> Listed {
        let listed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        listed
            .clone()
            .map_or_else(Listed::not_yet, Listed::complete)
    }

    /// The files of the Bots are read for them.
    fn is_waited_for(&self) -> bool {
        false
    }

    fn refresh(&self, app: &AppHandle) {
        self.look(app);
    }

    fn run(&self, app: &AppHandle, key: &str) -> Outcome {
        let bot = key.split_once('/').map_or(key, |(bot, _)| bot);
        let opened = screen::open_setup(app, bot);
        Outcome::now(opened.inspect_err(|error| {
            log::error!("failed to open the settings of a Bot: {error}");
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::search::Searchable;

    #[test]
    fn lists_them_by_their_ids_and_says_when_they_are_others() {
        let schedules = Schedules::default();
        assert!(!schedules.listed().complete);
        let one = |name: &str| [item("b1/s1", name.into())].into_iter();
        assert!(schedules.list(one("朝のまとめ")));
        assert!(!schedules.list(one("朝のまとめ")));
        assert!(schedules.list(one("夜のまとめ")));

        let listed = schedules.listed();
        assert!(listed.complete);
        let item = &listed.items[0];
        // What is kept of its use has no name.
        assert_eq!(item.id(), "schedule:b1/s1");
        assert_eq!((item.name(), item.place()), ("夜のまとめ", Some(PLACE)));
        assert!(schedules.list([].into_iter()));
        assert!(schedules.listed().complete);
    }
}
