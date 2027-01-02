//! What the window to translate in has: the text that the user wrote, and its translation.
//! Both stay when the window closes, until Hako ends. No Tauri types.

use serde::Serialize;

use super::languages::{Kind, Language, Targets, kind_of};
use super::run::{Ended, News, Trouble};
use crate::base::ai::ask::Asking;
use crate::base::ai::words;

#[derive(Default)]
pub struct Pad {
    text: String,
    targets: Targets,
    /// What the user chose where it is for this text alone.
    chosen: Option<Chosen>,
    shown: Option<Shown>,
    doing: Doing,
    /// How far the download of Claude Code is, while there is one. It goes on when the
    /// translation that began it is over, and the next one waits for it.
    downloads: Option<String>,
    /// How many were begun, which tells one from the one before it.
    begun: u64,
}

struct Chosen {
    language: Language,
    /// There was no text, so it is for the one that comes.
    before_text: bool,
}

/// A translation, also while it is on its way.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    /// What it is of.
    of: String,
    into: Language,
    text: String,
    /// Whether all of it is there.
    is_whole: bool,
    /// What to say of the extra money that it was for, if it was.
    pays: Option<&'static str>,
}

#[derive(Default)]
enum Doing {
    #[default]
    Nothing,
    Translates {
        number: u64,
        /// What it translates.
        of: String,
        asking: Asking,
    },
    /// It could not be translated.
    Failed(Trouble),
}

/// What the page shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sight {
    pub target: Language,
    pub shown: Option<Shown>,
    /// The text that it translates now.
    pub translating: Option<String>,
    /// What it waits for first.
    pub held_up: Option<HeldUp>,
    pub trouble: Option<Trouble>,
}

/// The download of Claude Code, and how far it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldUp {
    says: &'static str,
    so_far: String,
}

/// What to translate now.
pub struct Begun {
    pub number: u64,
    pub asking: Asking,
    pub text: String,
    pub into: Language,
}

impl Pad {
    pub fn new(targets: Targets, text: String) -> Pad {
        Pad {
            text,
            targets,
            ..Pad::default()
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn targets(&self) -> Targets {
        self.targets
    }

    /// Has another text, and nothing of the one before.
    pub fn take(&mut self, text: String) {
        self.close();
        self.shown = None;
        self.chosen = None;
        self.text = text;
    }

    /// What the text is translated into.
    pub fn target(&self) -> Language {
        let chosen = self.chosen.as_ref().map(|chosen| chosen.language);
        chosen.unwrap_or_else(|| self.targets.of(kind_of(&self.text)))
    }

    /// The user changed the text.
    pub fn write(&mut self, text: String) {
        self.text = text;
        let of_another = |shown: &Shown| !is_edited(&shown.of, &self.text);
        let is_another = self.text.trim().is_empty() || self.shown.as_ref().is_some_and(of_another);
        let kind = kind_of(&self.text);
        let is_over = |chosen: &mut Chosen| match kind {
            _ if is_another => true,
            Kind::None | Kind::Kanji => false,
            Kind::Japanese | Kind::Other => !chosen.before_text,
        };
        self.chosen.take_if(is_over);
    }

    /// The user chose another language. Gives what to translate into it, where there is a
    /// translation already, or one on its way.
    pub fn choose(&mut self, language: Language) -> Option<Begun> {
        let kind = kind_of(&self.text);
        self.chosen = (!self.targets.choose(kind, language)).then_some(Chosen {
            language,
            before_text: kind == Kind::None,
        });
        let is_wanted = self.shown.is_some() || self.is_translating();
        is_wanted.then(|| self.begin()).flatten()
    }

    /// The user wants it translated, in the place of any that is on its way. None when there
    /// is nothing to translate.
    pub fn begin(&mut self) -> Option<Begun> {
        if self.text.trim().is_empty() {
            return None;
        }
        self.stop();
        self.shown = None;
        self.begun += 1;
        let (number, asking) = (self.begun, Asking::default());
        self.doing = Doing::Translates {
            number,
            of: self.text.clone(),
            asking: asking.clone(),
        };
        Some(Begun {
            number,
            asking,
            text: self.text.clone(),
            into: self.target(),
        })
    }

    /// Ends the one on its way. What came of it stays, and is not all of it.
    pub fn stop(&mut self) {
        if let Doing::Translates { asking, .. } = &self.doing {
            asking.stop();
            self.doing = Doing::Nothing;
        }
    }

    /// The window closed. What went wrong is not to be there as it opens again.
    pub fn close(&mut self) {
        self.stop();
        self.doing = Doing::Nothing;
    }

    /// Whether the one with this number is still wanted.
    pub fn is_at(&self, begun: u64) -> bool {
        matches!(self.doing, Doing::Translates { number, .. } if number == begun)
    }

    /// Takes in what came of the one that was begun. Says whether that changes what shows.
    pub fn hear(&mut self, begun: &Begun, news: &News) -> bool {
        if let News::Downloads(so_far) = news {
            let is_new = self.downloads != *so_far;
            self.downloads.clone_from(so_far);
            return is_new && self.is_translating();
        }
        if !self.is_at(begun.number) {
            return false;
        }
        let shown = self.shown.get_or_insert_with(|| Shown {
            of: begun.text.clone(),
            into: begun.into,
            text: String::new(),
            is_whole: false,
            pays: None,
        });
        match news {
            News::Downloads(_) => {}
            News::More(more) => shown.text.push_str(more),
            News::Anew => shown.text.clear(),
            News::Pays => shown.pays = Some(words::PAYS),
        }
        true
    }

    /// The one that was begun ended. Says whether it was still wanted.
    pub fn end(&mut self, begun: &Begun, ended: Ended) -> bool {
        if !self.is_at(begun.number) {
            return false;
        }
        self.doing = Doing::Nothing;
        match ended {
            Ok(()) => {
                if let Some(shown) = &mut self.shown {
                    shown.is_whole = true;
                }
            }
            Err(trouble) => {
                // A part of it would look like all of it.
                self.shown = None;
                self.doing = trouble.map_or(Doing::Nothing, Doing::Failed);
            }
        }
        true
    }

    /// The translation, when all of it is there.
    pub fn whole(&self) -> Option<String> {
        let shown = self.shown.as_ref().filter(|shown| shown.is_whole)?;
        Some(shown.text.clone())
    }

    pub fn is_translating(&self) -> bool {
        matches!(self.doing, Doing::Translates { .. })
    }

    /// Whether it waits for a download.
    pub fn is_held_up(&self) -> bool {
        self.is_translating() && self.downloads.is_some()
    }

    /// Whether the user has to sign in before it can be translated.
    pub fn is_signed_out(&self) -> bool {
        matches!(&self.doing, Doing::Failed(trouble) if trouble.is_signed_out())
    }

    pub fn sight(&self) -> Sight {
        let mut sight = Sight {
            target: self.target(),
            shown: self.shown.clone().filter(|shown| !shown.text.is_empty()),
            translating: None,
            held_up: None,
            trouble: None,
        };
        match &self.doing {
            Doing::Nothing => {}
            Doing::Translates { of, .. } => {
                sight.translating = Some(of.clone());
                let so_far = self.downloads.clone();
                sight.held_up = so_far.map(|so_far| HeldUp {
                    says: words::DOWNLOADS,
                    so_far,
                });
            }
            Doing::Failed(trouble) => sight.trouble = Some(*trouble),
        }
        sight
    }
}

/// Whether a text is what someone made of another by editing it, and not one of its own: at
/// least half of the shorter one is still there, from its start and from its end.
fn is_edited(before: &str, now: &str) -> bool {
    let (before, now): (Vec<char>, Vec<char>) = (before.chars().collect(), now.chars().collect());
    let same = |pairs: &mut dyn Iterator<Item = (&char, &char)>| {
        pairs.take_while(|(one, other)| one == other).count()
    };
    let shorter = before.len().min(now.len());
    let start = same(&mut before.iter().zip(&now));
    let end = same(&mut before.iter().rev().zip(now.iter().rev()));
    2 * (start + end) >= shorter
}

#[cfg(test)]
mod tests {
    use super::*;

    const JAPANESE: &str = "明日は延期します。";

    fn pad(text: &str) -> Pad {
        Pad::new(Targets::default(), text.into())
    }

    fn more(text: &str) -> News {
        News::More(text.into())
    }

    fn translated(pad: &mut Pad, into: &str) {
        let begun = pad.begin().unwrap();
        assert!(pad.hear(&begun, &more(into)));
        assert!(pad.end(&begun, Ok(())));
    }

    #[test]
    fn has_a_translation_once_all_of_it_is_there() {
        let mut pad = pad(JAPANESE);
        let begun = pad.begin().unwrap();
        assert_eq!(
            (begun.text.as_str(), begun.into),
            (JAPANESE, Language::English)
        );
        assert!(pad.hear(&begun, &more("It is ")));
        assert!(pad.hear(&begun, &more("late.")));
        let sight = pad.sight();
        assert!(sight.translating.is_some() && !sight.shown.unwrap().is_whole);
        assert_eq!(pad.whole(), None);
        assert!(pad.end(&begun, Ok(())));
        let sight = pad.sight();
        let shown = sight.shown.unwrap();
        assert!(!sight.translating.is_some() && shown.is_whole);
        assert_eq!(pad.whole().as_deref(), Some("It is late."));
        assert_eq!(
            (shown.text.as_str(), shown.of.as_str()),
            ("It is late.", JAPANESE)
        );
    }

    #[test]
    fn begins_with_nothing_once_it_is_written_anew() {
        let mut pad = pad(JAPANESE);
        let begun = pad.begin().unwrap();
        pad.hear(&begun, &more("It i"));
        pad.hear(&begun, &News::Anew);
        assert_eq!(pad.sight().shown, None);
        pad.hear(&begun, &more("It is late."));
        assert_eq!(pad.sight().shown.unwrap().text, "It is late.");
    }

    #[test]
    fn hears_nothing_more_of_one_that_is_over() {
        let mut pad = pad(JAPANESE);
        let first = pad.begin().unwrap();
        let second = pad.begin().unwrap();
        assert!(first.asking.is_stopped() && !second.asking.is_stopped());
        assert!(!pad.hear(&first, &more("a")));
        assert!(!pad.end(&first, Err(None)));
        assert!(pad.is_translating());
        pad.stop();
        assert!(second.asking.is_stopped());
        assert!(!pad.hear(&second, &more("a")));
        assert_eq!(pad.sight().shown, None);
    }

    #[test]
    fn what_came_stays_when_the_user_stops_it_and_goes_when_it_failed() {
        let mut pad = pad(JAPANESE);
        let begun = pad.begin().unwrap();
        pad.hear(&begun, &more("It i"));
        pad.stop();
        let shown = pad.sight().shown.unwrap();
        assert!(!shown.is_whole && shown.text == "It i");

        let trouble = Trouble {
            says: "no",
            goes_on: Some(words::SIGN_IN),
            helps_again: true,
        };
        let begun = pad.begin().unwrap();
        pad.hear(&begun, &more("It i"));
        pad.end(&begun, Err(Some(trouble)));
        let sight = pad.sight();
        assert_eq!((sight.shown, sight.trouble), (None, Some(trouble)));
        assert!(pad.is_signed_out());
        pad.close();
        assert!(!pad.is_signed_out() && pad.sight().trouble.is_none());
    }

    #[test]
    fn shows_how_far_a_download_is_until_it_is_over() {
        let mut pad = pad(JAPANESE);
        let begun = pad.begin().unwrap();
        let downloads = |so_far: &str| News::Downloads(Some(so_far.into()));
        assert!(pad.hear(&begun, &downloads("1 / 330 MB")));
        assert!(!pad.hear(&begun, &downloads("1 / 330 MB")));
        // The download of the first is the one that the second waits for.
        let next = pad.begin().unwrap();
        assert!(pad.hear(&begun, &downloads("2 / 330 MB")));
        assert_eq!(pad.sight().held_up.unwrap().so_far, "2 / 330 MB");
        assert!(pad.hear(&begun, &News::Downloads(None)));
        assert_eq!(pad.sight().held_up, None);
        assert!(pad.is_at(next.number));
    }

    #[test]
    fn translates_anew_into_another_language_only_where_there_is_a_translation() {
        let mut pad = pad(JAPANESE);
        assert!(pad.choose(Language::French).is_none());
        assert_eq!(pad.target(), Language::French);
        translated(&mut pad, "a");
        let begun = pad.choose(Language::Korean).unwrap();
        assert_eq!(begun.into, Language::Korean);
        let again = pad.choose(Language::German).unwrap();
        assert!(begun.asking.is_stopped() && again.into == Language::German);
    }

    #[test]
    fn has_what_was_chosen_for_each_kind_of_text() {
        let mut pad = pad(JAPANESE);
        pad.choose(Language::Korean);
        pad.write("See you tomorrow.".into());
        assert_eq!(pad.target(), Language::Japanese);
        pad.write("またね。".into());
        assert_eq!(pad.target(), Language::Korean);
    }

    #[test]
    fn what_is_chosen_for_kanji_alone_is_not_for_the_next_text() {
        let mut pad = pad("了解");
        assert_eq!(pad.target(), Language::Japanese);
        pad.choose(Language::English);
        assert_eq!(pad.target(), Language::English);
        pad.write("See you.".into());
        assert_eq!(pad.target(), Language::Japanese);
        assert_eq!(pad.targets(), Targets::default());
    }

    #[test]
    fn what_is_chosen_without_a_text_is_for_the_one_that_comes() {
        let mut pad = pad("");
        assert_eq!(pad.target(), Language::English);
        pad.choose(Language::German);
        pad.write("See you.".into());
        assert_eq!(pad.target(), Language::German);
        pad.write(String::new());
        assert_eq!(pad.target(), Language::English);
    }

    /// It begins with what is in no language yet.
    #[test]
    fn what_is_chosen_without_a_text_stays_while_one_begins() {
        for begins in ["「", "3", "\n", "https://example.com ", "m"] {
            let mut pad = pad("");
            pad.choose(Language::German);
            pad.write(begins.into());
            pad.write("「3月は忙しいです。」".into());
            let expected = if begins == "\n" {
                Language::English
            } else {
                Language::German
            };
            assert_eq!(pad.target(), expected, "{begins:?}");
        }
    }

    /// As when the window opens again, with all of the text selected.
    #[test]
    fn what_is_chosen_for_one_text_is_not_for_another_that_takes_its_place() {
        let mut pad = pad("");
        pad.choose(Language::German);
        pad.write(JAPANESE.into());
        translated(&mut pad, "a");
        pad.write("明日は金曜に延期します。".into());
        assert_eq!(pad.target(), Language::German);
        pad.write("お世話になっております。".into());
        assert_eq!(pad.target(), Language::English);
    }

    #[test]
    fn has_nothing_to_translate_without_a_text() {
        assert!(pad(" \n").begin().is_none());
    }
}
