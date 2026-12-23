//! The panes of System Settings and the settings inside them, as one source of the
//! launcher's items. macOS has no list of them to ask for, so they come from the
//! files System Settings itself has them from, which Apple says nothing about:
//! when those take another form, the panes are gone from the launcher, and nothing
//! else is. Reading the files is in `read`, when a pane is there on this Mac is in
//! `condition`, the items made of them are in `listing`, and what only macOS can do
//! is in `platform`.

mod condition;
mod listing;
mod platform;
mod read;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use tauri::AppHandle;

use crate::icon::with_pool;
use crate::icons::{Icons, Look, Numbers, Subject, Wanted};
use crate::items::{self, Listed, Outcome, Source};
use crate::opening::{self, Target};
use condition::Facts;
use listing::Listing;
use read::Pane;

/// The kind of the items. The key of a pane is its identifier.
const KIND: &str = "setting";

/// Where macOS keeps the panes.
const PANES: &str = "/System/Library/ExtensionKit/Extensions";

/// The panes, as a source of the launcher's items. Clones share one list.
#[derive(Clone)]
pub struct SystemSettings(Arc<State>);

struct State {
    icons: Arc<Icons>,
    /// Whether the files are being read, or were.
    reading: AtomicBool,
    /// What was in the files. They are read once: macOS changes them only with an
    /// update, which restarts the Mac.
    panes: OnceLock<Vec<Pane>>,
    made: Mutex<Made>,
}

/// The list as it was made last, and what it was made for.
#[derive(Default)]
struct Made {
    listing: Option<Arc<Listing>>,
    by: Option<(Facts, Look)>,
    numbers: Numbers,
}

impl SystemSettings {
    pub fn new(icons: Arc<Icons>) -> SystemSettings {
        SystemSettings(Arc::new(State {
            icons,
            reading: AtomicBool::new(false),
            panes: OnceLock::new(),
            made: Mutex::default(),
        }))
    }

    /// The icon of a pane in the list, if `subject` has one.
    pub fn icon(&self, subject: &Subject) -> Option<Wanted> {
        self.listing()?.icon(subject)
    }

    fn listing(&self) -> Option<Arc<Listing>> {
        self.made().listing.clone()
    }

    fn made(&self) -> std::sync::MutexGuard<'_, Made> {
        self.0.made.lock().expect("the panes are never poisoned")
    }

    /// Reads the files in the background, then makes the list on the main thread.
    fn read(&self, app: &AppHandle) {
        let settings = self.clone();
        let app = app.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let panes = with_pool(|| read::panes(Path::new(PANES), &platform::preferred));
            log::info!(
                "read the panes of System Settings: {} panes, {} settings in {} ms",
                panes.len(),
                panes.iter().map(|pane| pane.inside.len()).sum::<usize>(),
                started.elapsed().as_millis()
            );
            if panes.is_empty() {
                log::error!("found no pane of System Settings");
            }
            settings.0.panes.get_or_init(|| panes);
            let handle = app.clone();
            if let Err(error) = app.run_on_main_thread(move || settings.refresh(&handle)) {
                log::error!("failed to list the panes of System Settings: {error}");
            }
        });
    }

    /// Makes the list of `panes` anew, unless it was made for the same, and says
    /// whether it did.
    fn make(&self, panes: &[Pane], facts: Facts, look: Look) -> bool {
        let mut made = self.made();
        if made.by.as_ref() == Some(&(facts.clone(), look)) {
            return false;
        }
        let number = made.numbers.number(look);
        let listing = Listing::new(panes, &facts, look, number);
        self.0.icons.make_ahead(KIND, listing.icons());
        made.listing = Some(Arc::new(listing));
        made.by = Some((facts, look));
        true
    }
}

impl Source for SystemSettings {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn listed(&self) -> Listed {
        match self.listing() {
            Some(listing) => Listed::complete(Arc::clone(&listing.items)),
            None => Listed::not_yet(),
        }
    }

    /// The files take a second to read, and the launcher shows the apps sooner.
    fn is_waited_for(&self) -> bool {
        false
    }

    /// Reads the files the first time. After that, only what tells which panes
    /// this Mac has is asked anew, such as whether it knows a game controller, and
    /// the look of the icons. Called on the main thread, where the appearance is
    /// read.
    fn refresh(&self, app: &AppHandle) {
        let Some(panes) = self.0.panes.get() else {
            if !self.0.reading.swap(true, Ordering::Relaxed) {
                self.read(app);
            }
            return;
        };
        let facts = Facts::of(panes, platform::preference, platform::has_battery);
        if self.make(panes, facts, self.0.icons.look(app)) {
            items::changed(app);
        }
    }

    /// Opens System Settings at what has `key`, which has to be listed.
    fn run(&self, app: &AppHandle, key: &str) -> Outcome {
        let address = self
            .listing()
            .and_then(|listing| listing.address(key))
            .ok_or_else(|| format!("{key} is not a setting the launcher listed"));
        opening::open(app, address.map(Target::Address))
    }
}

#[cfg(test)]
mod tests {
    use super::read::{Inside, Text};
    use super::*;
    use crate::icon::Appearance;

    fn settings() -> SystemSettings {
        SystemSettings::new(Arc::new(Icons::new(|_, _| None)))
    }

    fn sound() -> Pane {
        Pane {
            id: "com.apple.Sound".to_owned(),
            path: "/S/Sound.appex".into(),
            name: Text::new("サウンド", "Sound"),
            faces: Vec::new(),
            inside: vec![Inside {
                anchor: "mute".to_owned(),
                title: Text::new("消音", "Mute"),
                words: Vec::new(),
                only: None,
            }],
        }
    }

    #[test]
    fn has_listed_nothing_until_the_files_are_read_and_is_not_waited_for() {
        let settings = settings();
        assert!(!settings.listed().complete);
        assert!(!settings.is_waited_for());
        assert!(!settings.listed_when_empty());

        settings.make(&[sound()], Facts::default(), Look::default());
        let listed = settings.listed();
        assert!(listed.complete);
        assert_eq!(listed.items.len(), 2);
    }

    #[test]
    fn has_listed_its_items_even_when_there_are_none() {
        let settings = settings();
        assert!(settings.make(&[], Facts::default(), Look::default()));
        assert!(settings.listed().complete);
    }

    #[test]
    fn makes_the_list_anew_only_when_what_it_was_made_for_changed() {
        let settings = settings();
        let light = Look::default();
        let dark = Look {
            appearance: Appearance::Dark,
            ..light
        };
        let laptop = Facts {
            battery: true,
            ..Facts::default()
        };
        let make = |facts: &Facts, look| settings.make(&[sound()], facts.clone(), look);
        assert!(make(&Facts::default(), light));
        assert!(!make(&Facts::default(), light));
        assert!(make(&laptop, light));
        assert!(!make(&laptop, light));
        assert!(make(&laptop, dark));
    }

    #[test]
    fn gives_the_icons_another_address_in_each_look_and_finds_them_by_it() {
        let settings = settings();
        let address = || settings.listed().items[0].icon().to_owned();
        settings.make(&[sound()], Facts::default(), Look::default());
        let light = address();
        let dark = Look {
            appearance: Appearance::Dark,
            style_changes: 0,
        };
        settings.make(&[sound()], Facts::default(), dark);

        assert_ne!(address(), light);
        let wanted = settings.icon(&Subject::File("/S/Sound.appex".into()));
        assert_eq!(wanted.map(|wanted| wanted.look), Some(dark));
        assert!(
            settings
                .icon(&Subject::File("/S/Other.appex".into()))
                .is_none()
        );
    }

    /// Fails once an update of macOS keeps the panes in another form.
    #[cfg(target_os = "macos")]
    #[test]
    fn finds_the_panes_of_this_mac_with_names_and_icons() {
        use crate::items::Item;
        use crate::search::Searchable;

        let icons = Arc::new(crate::icons::of_the_mac());
        let settings = SystemSettings::new(Arc::clone(&icons));
        let panes = with_pool(|| read::panes(Path::new(PANES), &platform::preferred));
        let facts = Facts::of(&panes, platform::preference, platform::has_battery);
        settings.make(&panes, facts, Look::default());
        let items = settings.listed().items;

        let names: Vec<&str> = items.iter().map(Item::name).collect();
        let listed = items.iter().filter(|item| !item.id().contains('?')).count();
        assert!(listed >= 40, "{listed} panes: {names:?}");
        assert!(items.len() - listed >= 400, "{} items", items.len());
        let has = |start: &str| names.iter().any(|name| name.starts_with(start));
        for start in ["Displays", "Night Shift", "Storage"] {
            assert!(has(start), "{start} is not in {names:?}");
        }
        // The one whose name says whether the Mac has a battery.
        assert!(has("Battery") || has("Energy"), "{names:?}");

        // One nobody drew has the icon macOS gives any extension.
        let mut pictures = std::collections::HashSet::new();
        for wanted in settings.listing().unwrap().icons() {
            let subject = wanted.subject.clone();
            let (done, said) = std::sync::mpsc::channel();
            icons.answer(Some(wanted), move |response| {
                let _ = done.send(response);
            });
            let response = said.recv().unwrap();
            assert!(response.status().is_success(), "no icon of {subject:?}");
            assert!(
                pictures.insert(response.into_body()),
                "{subject:?} has the icon of another pane"
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn finds_the_name_of_each_pane_in_japanese_and_in_english() {
        // As the runner is in English, the language of Hako there is too.
        let prefer = |available: &[String], language| match language {
            read::Language::Own => available.iter().find(|name| *name == "ja").cloned(),
            read::Language::English => platform::preferred(available, language),
        };
        let panes = with_pool(|| read::panes(Path::new(PANES), &prefer));
        assert!(!panes.is_empty());
        for pane in &panes {
            let named = pane.faces.iter().filter_map(|face| face.name.as_ref());
            assert!(
                named.chain([&pane.name]).any(|name| name.english.is_some()),
                "{} is only {:?}",
                pane.id,
                pane.name
            );
        }
    }
}
