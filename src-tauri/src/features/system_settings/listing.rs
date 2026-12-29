//! The items made of the panes on this Mac: which panes and settings there are, what
//! each is called and found by, and the address that opens it. No Tauri types.

use std::collections::HashMap;
use std::sync::Arc;

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};

use super::KIND;
use super::condition::Facts;
use super::read::{Face, Inside, Only, Pane, Text};
use crate::base::icons::{self, Changed, Look, Subject, Wanted};
use crate::base::items::Item;
use crate::support::search::Rank;

/// Panes that are not listed though nothing in their files tells them from the
/// others. System Settings shows each only at times: when something needs the
/// user's attention, headphones are connected, the Mac is one of a school, or it
/// has a drive for discs. The last is listed inside the privacy pane.
const PANES_LEFT_OUT: &[&str] = &[
    "com.apple.FollowUpSettings.FollowUpSettingsExtension",
    "com.apple.HeadphoneSettings",
    "com.apple.Classroom-Settings.extension",
    "com.apple.CD-DVD-Settings.extension",
    "com.apple.SecurityImprovements-Settings.extension",
];

const ACCESSIBILITY: &str = "com.apple.Accessibility-Settings.extension";

/// Settings that are not listed, by their pane and the part of it: each is called
/// like something that would be done at once, and that opening it does nothing more
/// was not seen.
const SETTINGS_LEFT_OUT: &[(&str, &str)] = &[
    (ACCESSIBILITY, "AX_FKA_COMMANDS_RESTORE_DEFAULTS"),
    (ACCESSIBILITY, "AX_PME_SAMPLE"),
    (ACCESSIBILITY, "AX_POINTER_RESET_COLOR"),
    (ACCESSIBILITY, "AX_SPEECH_TEST"),
    (ACCESSIBILITY, "AX_VOICE_CONTROL_OPEN_TRAINING"),
    (ACCESSIBILITY, "AX_VOICE_OPTION_COMMANDS_DELETE_ALL"),
    (ACCESSIBILITY, "AX_VOICE_OPTION_COMMANDS_EXPORT"),
    (ACCESSIBILITY, "AX_VOICE_OPTION_COMMANDS_IMPORT"),
    (ACCESSIBILITY, "AX_VOICE_OPTION_VOCAB_DELETE_ALL"),
    (ACCESSIBILITY, "AX_VOICE_OPTION_VOCAB_EXPORT"),
    (ACCESSIBILITY, "AX_VOICE_OPTION_VOCAB_IMPORT"),
    (ACCESSIBILITY, "AX_VO_OPEN_TRAINING"),
    (ACCESSIBILITY, "AX_VO_OPEN_UTILITY"),
    (ACCESSIBILITY, "AX_ZOOM_RESTORE_SHORTCUT"),
    // Erasing everything on the Mac is in the same part as moving in from another.
    ("com.apple.Transfer-Reset-Settings.extension", "primary"),
];

/// A pane of so many settings that they come after those of the others.
const CROWDED: &str = ACCESSIBILITY;

const SYSTEM_SETTINGS: &str = "システム設定";

/// What an address may have after its `?` as it is.
const IN_ADDRESS: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

/// The items, with the address that opens each, by its key, and the icons they
/// have.
pub struct Listing {
    pub items: Arc<[Item]>,
    addresses: HashMap<String, String>,
    subjects: Vec<Subject>,
    look: Look,
}

impl Listing {
    /// The items of those of `panes` that are there on a Mac with these `facts`,
    /// with icons in `look`, which the list numbers `number`.
    pub fn new(panes: &[Pane], facts: &Facts, look: Look, number: u64) -> Listing {
        let mut listing = Listing {
            items: Arc::new([]),
            addresses: HashMap::new(),
            subjects: Vec::new(),
            look,
        };
        let mut items = Vec::new();
        for pane in panes {
            if !PANES_LEFT_OUT.contains(&pane.id.as_str()) && is_there(pane, facts) {
                listing.add(pane, facts, number, &mut items);
            }
        }
        listing.items = items.into();
        listing
    }

    fn add(&mut self, pane: &Pane, facts: &Facts, number: u64, items: &mut Vec<Item>) {
        // Only a condition that is known to hold says what the pane is like.
        let face = |has: fn(&Face) -> bool| {
            pane.faces
                .iter()
                .find(|face| face.when.holds(facts) == Some(true) && has(face))
        };
        let name = face(|face| face.name.is_some())
            .and_then(|face| face.name.as_ref())
            .unwrap_or(&pane.name);
        let subject = face(|face| face.icon.is_some())
            .and_then(|face| face.icon.clone())
            .map_or_else(|| Subject::File(pane.path.clone()), Subject::Type);
        let icon = icons::address(&subject, Changed::NEVER, number);
        self.subjects.push(subject);

        let there = |setting: &&Inside| {
            let left_out = SETTINGS_LEFT_OUT.contains(&(&pane.id, &setting.anchor));
            let on_this_mac = match setting.only {
                Some(Only::Portable) => facts.battery,
                Some(Only::Desktop) => !facts.battery,
                None => true,
            };
            on_this_mac && !left_out
        };
        // A setting called as its pane is stands for the whole of it.
        let (same, inside): (Vec<&Inside>, Vec<&Inside>) = pane
            .inside
            .iter()
            .filter(there)
            .partition(|setting| setting.title.own == name.own);

        let words: Vec<String> = same
            .iter()
            .flat_map(|setting| setting.words.iter().cloned())
            .collect();
        let item = |key: &str, title: &Text| {
            let english = title.english.as_slice();
            Item::new(KIND, key, title.own.clone(), english, icon.clone())
        };
        let address = format!("x-apple.systempreferences:{}", pane.id);
        items.push(
            item(&pane.id, name)
                .at(SYSTEM_SETTINGS.to_owned())
                .found_by(&words),
        );
        self.addresses.insert(pane.id.clone(), address.clone());

        let place = format!("{SYSTEM_SETTINGS} › {}", name.own);
        let rank = if pane.id == CROWDED {
            Rank::FarInside
        } else {
            Rank::Inside
        };
        for setting in inside {
            // In English, so that Hako in another language keeps what was used.
            let title = &setting.title;
            let key = format!(
                "{}?{}/{}",
                pane.id,
                setting.anchor,
                title.english.as_ref().unwrap_or(&title.own)
            );
            // Two of one title in one part of a pane open the same.
            if self.addresses.contains_key(&key) {
                continue;
            }
            items.push(
                item(&key, title)
                    .at(place.clone())
                    .found_by(&setting.words)
                    .ranked(rank),
            );
            let anchor = utf8_percent_encode(&setting.anchor, IN_ADDRESS);
            self.addresses.insert(key, format!("{address}?{anchor}"));
        }
    }

    /// The address that opens what has `key`, if it is listed.
    pub fn address(&self, key: &str) -> Option<String> {
        self.addresses.get(key).cloned()
    }

    /// The icon of a pane listed, if `subject` has one.
    pub fn icon(&self, subject: &Subject) -> Option<Wanted> {
        self.subjects
            .contains(subject)
            .then(|| self.wanted(subject.clone()))
    }

    pub fn icons(&self) -> Vec<Wanted> {
        self.subjects
            .iter()
            .map(|subject| self.wanted(subject.clone()))
            .collect()
    }

    fn wanted(&self, subject: Subject) -> Wanted {
        Wanted {
            subject,
            changed: Changed::NEVER,
            look: self.look,
        }
    }
}

/// Whether the pane is there: when nothing says it is not. One that then is not
/// there after all only brings System Settings to the front, and one missing though
/// it is there would be worse.
fn is_there(pane: &Pane, facts: &Facts) -> bool {
    let hidden = pane
        .faces
        .iter()
        .any(|face| face.hidden && face.when.holds(facts) == Some(true));
    let shown = pane.faces.is_empty()
        || pane
            .faces
            .iter()
            .any(|face| !face.hidden && face.when.holds(facts) != Some(false));
    shown && !hidden
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::features::system_settings::condition::{Condition, Preference};
    use crate::support::search::{self, Searchable};

    fn pane(id: &str, name: Text, inside: Vec<Inside>) -> Pane {
        Pane {
            id: id.to_owned(),
            path: format!("/S/{id}.appex").into(),
            name,
            faces: Vec::new(),
            inside,
        }
    }

    fn setting(anchor: &str, title: Text, words: &[&str]) -> Inside {
        Inside {
            anchor: anchor.to_owned(),
            title,
            words: words.iter().map(ToString::to_string).collect(),
            only: None,
        }
    }

    fn face(when: Condition, hidden: bool) -> Face {
        Face {
            when,
            hidden,
            name: None,
            icon: None,
        }
    }

    fn listing(panes: &[Pane], facts: &Facts) -> Listing {
        Listing::new(panes, facts, Look::default(), 0)
    }

    fn names(listing: &Listing) -> Vec<&str> {
        listing.items.iter().map(Item::name).collect()
    }

    fn found(listing: &Listing, query: &str) -> Vec<String> {
        search::search([listing.items.iter()], query, |_| 0.0)
            .into_iter()
            .map(|item| item.name().to_owned())
            .collect()
    }

    const LAPTOP: Facts = Facts {
        battery: true,
        preferences: std::collections::BTreeMap::new(),
    };

    #[test]
    fn lists_a_pane_and_the_settings_inside_it_with_the_address_of_each() {
        let sound = pane(
            "com.apple.Sound",
            Text::new("サウンド", "Sound"),
            vec![
                setting("mute", Text::new("消音", "Mute"), &[]),
                setting("a b/c=d&e%", Text::new("音量", "Volume"), &[]),
            ],
        );
        let listing = listing(&[sound], &LAPTOP);
        let address = |id: &str| listing.address(id.strip_prefix("setting:").unwrap());

        let expected = [
            (
                "setting:com.apple.Sound",
                "x-apple.systempreferences:com.apple.Sound",
            ),
            (
                "setting:com.apple.Sound?mute/Mute",
                "x-apple.systempreferences:com.apple.Sound?mute",
            ),
            (
                "setting:com.apple.Sound?a b/c=d&e%/Volume",
                "x-apple.systempreferences:com.apple.Sound?a%20b/c=d&e%25",
            ),
        ];
        assert_eq!(listing.items.len(), expected.len());
        for (item, (id, opens)) in listing.items.iter().zip(expected) {
            assert_eq!(item.id(), id);
            assert_eq!(address(id).as_deref(), Some(opens));
        }
        assert_eq!(listing.address("com.apple.Sound?other"), None);
        assert_eq!(listing.address(""), None);
    }

    #[test]
    fn says_where_each_is() {
        let sound = pane(
            "sound",
            Text::new("サウンド", "Sound"),
            vec![setting("mute", Text::new("消音", "Mute"), &[])],
        );
        let listing = listing(&[sound], &LAPTOP);
        let places: Vec<Option<&str>> = listing.items.iter().map(Item::place).collect();
        assert_eq!(
            places,
            [Some("システム設定"), Some("システム設定 › サウンド")]
        );
    }

    #[test]
    fn leaves_out_the_panes_that_are_not_on_this_mac() {
        let controllers: Preference = ("com.apple.GC".to_owned(), "show".to_owned());
        let told = |is| Condition::Preference(controllers.clone(), is);
        let with = |id: &str, faces| Pane {
            faces,
            ..pane(id, Text::new(id, id), Vec::new())
        };
        let panes = [
            with("always", vec![]),
            with(
                "controllers",
                vec![face(told(true), false), face(told(false), true)],
            ),
            with(
                "unknown",
                vec![
                    face(Condition::Unknown, false),
                    face(Condition::Unknown, true),
                ],
            ),
            with("laptop", vec![face(Condition::Battery(true), false)]),
            with("hidden", vec![face(Condition::Always, true)]),
        ];

        assert_eq!(
            names(&listing(&panes, &Facts::default())),
            ["always", "unknown"]
        );
        let facts = Facts {
            battery: true,
            preferences: [(controllers.clone(), true)].into(),
        };
        assert_eq!(
            names(&listing(&panes, &facts)),
            ["always", "controllers", "unknown", "laptop"]
        );
    }

    #[test]
    fn leaves_out_the_panes_and_settings_that_are_not_to_be_listed() {
        let mut panes: Vec<Pane> = PANES_LEFT_OUT
            .iter()
            .map(|id| pane(id, Text::new("ない", "None"), Vec::new()))
            .collect();
        let ids: BTreeSet<&str> = SETTINGS_LEFT_OUT.iter().map(|(id, _)| *id).collect();
        for id in &ids {
            let mut inside: Vec<Inside> = SETTINGS_LEFT_OUT
                .iter()
                .filter(|(of, _)| of == id)
                .map(|(_, anchor)| setting(anchor, Text::new("リセット", "Reset"), &[]))
                .collect();
            inside.push(setting("other", Text::new("ほか", "Other"), &[]));
            panes.push(pane(id, Text::new("ある", "There"), inside));
        }
        let listing = listing(&panes, &LAPTOP);
        assert_eq!(names(&listing), ["ある", "ほか"].repeat(ids.len()));
    }

    #[test]
    fn has_the_name_and_the_icon_of_the_condition_that_holds() {
        let named = |battery, name, icon: &str| Face {
            name: Some(name),
            icon: Some(icon.to_owned()),
            ..face(Condition::Battery(battery), false)
        };
        let power = Pane {
            faces: vec![
                named(false, Text::new("エネルギー", "Energy"), "icon.energy"),
                named(true, Text::new("バッテリー", "Battery"), "icon.battery"),
                Face {
                    name: Some(Text::new("謎", "Mystery")),
                    ..face(Condition::Unknown, false)
                },
            ],
            ..pane("power", Text::new("PowerPreferences", "Power"), Vec::new())
        };
        let panes = [power];
        for (facts, query, name, icon) in [
            (LAPTOP, "battery", "バッテリー", "icon.battery"),
            (Facts::default(), "energy", "エネルギー", "icon.energy"),
        ] {
            let listing = listing(&panes, &facts);
            assert_eq!(found(&listing, query), [name]);
            let icon = Subject::Type(icon.to_owned());
            assert_eq!(
                listing.items[0].icon(),
                icons::address(&icon, Changed::NEVER, 0)
            );
            assert!(listing.icon(&icon).is_some());
            assert!(
                listing
                    .icon(&Subject::File("/S/power.appex".into()))
                    .is_none()
            );
        }
    }

    #[test]
    fn lists_only_the_settings_this_kind_of_mac_has() {
        let only = |only, title| Inside {
            only: Some(only),
            ..setting("a", Text::new(title, title), &[])
        };
        let inside = vec![
            only(Only::Portable, "Lid"),
            only(Only::Desktop, "Restart after a power failure"),
        ];
        let panes = [pane("power", Text::new("電源", "Power"), inside)];
        assert_eq!(names(&listing(&panes, &LAPTOP)), ["電源", "Lid"]);
        assert_eq!(
            names(&listing(&panes, &Facts::default())),
            ["電源", "Restart after a power failure"]
        );
    }

    #[test]
    fn takes_a_setting_called_as_its_pane_for_the_pane_with_its_words() {
        let wallet = pane(
            "wallet",
            Text::new("ウォレット", "Wallet"),
            vec![setting(
                "main",
                Text::new("ウォレット", "Wallet"),
                &["クレカ"],
            )],
        );
        let keyboard = pane(
            "keyboard",
            Text::new("キーボード", "Keyboard"),
            // Called as another pane is, and as another setting of its own.
            vec![
                setting("a", Text::new("ウォレット", "Wallet"), &[]),
                setting("b", Text::new("ショートカット", "Shortcuts"), &[]),
                setting("c", Text::new("ショートカット", "Shortcut"), &[]),
            ],
        );
        let listing = listing(&[wallet, keyboard], &LAPTOP);
        assert_eq!(
            names(&listing),
            [
                "ウォレット",
                "キーボード",
                "ウォレット",
                "ショートカット",
                "ショートカット"
            ]
        );
        let first = search::search([listing.items.iter()], "クレカ", |_| 0.0);
        assert_eq!(first[0].id(), "setting:wallet");
        assert_eq!(first.len(), 1);
    }

    #[test]
    fn lists_a_setting_its_pane_has_twice_once() {
        let mute = |anchor| setting(anchor, Text::new("消音", "Mute"), &[]);
        let inside = vec![mute("a"), mute("a"), mute("b")];
        let listing = listing(
            &[pane("sound", Text::new("サウンド", "Sound"), inside)],
            &LAPTOP,
        );
        let ids: Vec<&str> = listing.items.iter().map(Item::id).collect();
        assert_eq!(
            ids,
            [
                "setting:sound",
                "setting:sound?a/Mute",
                "setting:sound?b/Mute"
            ]
        );
    }

    #[test]
    fn puts_the_settings_of_accessibility_after_the_others() {
        let zoom = |id| {
            let inside = vec![setting("zoom", Text::new("ズーム機能", "Zoom"), &["拡大"])];
            pane(id, Text::new(id, id), inside)
        };
        let listing = listing(&[zoom(CROWDED), zoom("mouse")], &LAPTOP);
        for query in ["ズーム", "拡大"] {
            let ids: Vec<&str> = search::search([listing.items.iter()], query, |_| 0.0)
                .into_iter()
                .map(Item::id)
                .collect();
            assert_eq!(
                ids,
                [
                    "setting:mouse?zoom/Zoom".to_owned(),
                    format!("setting:{CROWDED}?zoom/Zoom")
                ],
                "{query}"
            );
        }
    }
}
