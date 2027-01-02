//! The emoji and the symbols that come with Hako. No Tauri types.

use serde::{Deserialize, Serialize};

use super::tone::Tone;
use crate::support::search;

/// The file with them, among what comes with Hako.
pub const FILE: &str = "emoji/emoji.json";

/// What kind it is, in the order the kinds are in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    People,
    Nature,
    Food,
    Travel,
    Activities,
    Objects,
    Marks,
    Flags,
    Symbols,
}

#[derive(Debug, Deserialize)]
struct Row {
    text: String,
    group: Kind,
    /// The name that shows first, then how it is read, where that is another, and the name
    /// in English.
    names: Vec<String>,
    /// What else it is found by, with how each is read.
    words: Vec<String>,
    /// With each color of the skin, from light to dark.
    tones: Option<[String; 5]>,
    newer: Option<Newer>,
    often: Option<usize>,
    /// The words that it is to come first for.
    first: Option<Vec<String>>,
}

/// What of it an older macOS may not draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Newer {
    Itself,
    Tones,
}

/// An emoji or a symbol. All of them stay in memory, so the many short texts of one are in
/// few long ones, with a [`BETWEEN`] between two. Each is made as soon as its [`Row`] is
/// read: what all rows take at once would stay with Hako after they are gone.
#[derive(Debug, Deserialize)]
#[serde(try_from = "Row")]
pub struct Emoji {
    pub text: Box<str>,
    pub kind: Kind,
    pub name: Box<str>,
    names: Box<str>,
    words: Box<str>,
    tones: Option<Box<str>>,
    pub newer: Option<Newer>,
    /// Its place among those that people send most.
    pub often: Option<usize>,
    first: Option<Box<str>>,
}

const BETWEEN: char = '\n';

impl Emoji {
    pub fn is_symbol(&self) -> bool {
        self.kind == Kind::Symbols
    }

    /// The names it has, as [`key`] makes them.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.split(BETWEEN)
    }

    /// The words it is found by besides, as [`key`] makes them.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.words.split(BETWEEN).filter(|word| !word.is_empty())
    }

    /// The words that one thinks of it first with, as [`key`] makes them.
    pub fn firsts(&self) -> impl Iterator<Item = &str> {
        self.first.iter().flat_map(|first| first.split(BETWEEN))
    }

    fn tones(&self) -> impl Iterator<Item = &str> {
        self.tones.iter().flat_map(|tones| tones.split(BETWEEN))
    }

    /// The text that goes into an app. One without a skin is the same with every `tone`.
    pub fn with(&self, tone: Tone) -> &str {
        tone.place()
            .and_then(|place| self.tones().nth(place))
            .unwrap_or(&self.text)
    }

    /// Without them it is the same with every color of the skin.
    pub fn lose_tones(&mut self) {
        self.tones = None;
    }

    /// Whether `text` is what goes into an app for it, with some color of the skin.
    pub fn goes_as(&self, text: &str) -> bool {
        &*self.text == text || self.tones().any(|toned| toned == text)
    }

    /// Whether it is this one, whatever the color of its skin, and whether or not the text
    /// says that it is to be drawn in color.
    pub fn is(&self, text: &str) -> bool {
        let bare = |text: &str| -> String { text.chars().filter(|c| !is_a_style(*c)).collect() };
        let text = bare(text);
        bare(&self.text) == text || self.tones().any(|toned| bare(toned) == text)
    }
}

/// Whether it only says how the letter before it is drawn.
fn is_a_style(c: char) -> bool {
    matches!(c, '\u{fe0e}' | '\u{fe0f}')
}

/// The form names and what was typed are compared in: small letters, half as wide, and
/// hiragana for katakana.
pub fn key(text: &str) -> String {
    search::key(text).to_lowercase()
}

/// All of them, in the order they show.
pub fn read(json: &[u8]) -> Result<Vec<Emoji>, String> {
    serde_json::from_slice(json).map_err(|error| error.to_string())
}

impl TryFrom<Row> for Emoji {
    type Error = &'static str;

    fn try_from(row: Row) -> Result<Emoji, Self::Error> {
        let keys = |names: &[String]| joined(names.iter().map(|name| key(name)));
        Ok(Emoji {
            name: row.names.first().ok_or("one has no name")?.as_str().into(),
            names: keys(&row.names),
            words: keys(&row.words),
            text: row.text.into(),
            kind: row.group,
            tones: row.tones.map(|tones| joined(tones.into_iter())),
            newer: row.newer,
            often: row.often,
            first: row.first.map(|first| keys(&first)),
        })
    }
}

fn joined(texts: impl Iterator<Item = String>) -> Box<str> {
    texts
        .collect::<Vec<_>>()
        .join(&BETWEEN.to_string())
        .into_boxed_str()
}

#[cfg(test)]
pub mod tests {
    use std::collections::HashSet;

    use super::*;

    /// What comes with Hako.
    pub fn all() -> Vec<Emoji> {
        read(include_bytes!("../../../emoji/emoji.json")).unwrap()
    }

    fn is_kanji(c: char) -> bool {
        ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々'
    }

    #[test]
    fn each_is_there_once() {
        let all = all();
        let texts: HashSet<_> = all.iter().map(|emoji| &emoji.text).collect();
        assert_eq!(texts.len(), all.len());
        assert!(all.len() > 2000);
    }

    #[test]
    fn each_can_be_found_by_how_its_name_is_read() {
        for emoji in all() {
            assert!(
                emoji.names().any(|name| !name.contains(is_kanji)),
                "{}",
                emoji.name
            );
            let names: Vec<_> = emoji.names().collect();
            assert!(names.len() < 3 || !names[1].contains(is_kanji));
            assert!(names.iter().all(|name| !name.trim().is_empty()));
        }
    }

    #[test]
    fn the_kinds_come_one_after_the_other() {
        let mut kinds: Vec<_> = all().iter().map(|emoji| emoji.kind).collect();
        kinds.dedup();
        assert_eq!(
            kinds,
            [
                Kind::People,
                Kind::Nature,
                Kind::Food,
                Kind::Travel,
                Kind::Activities,
                Kind::Objects,
                Kind::Marks,
                Kind::Flags,
                Kind::Symbols,
            ]
        );
    }

    #[test]
    fn only_one_with_a_skin_takes_its_color() {
        let all = all();
        let of = |text: &str| all.iter().find(|emoji| &*emoji.text == text).unwrap();
        assert_eq!(of("👍").with(Tone::None), "👍");
        assert_eq!(of("👍").with(Tone::Dark), "👍🏿");
        assert_eq!(of("🎉").with(Tone::Dark), "🎉");
    }

    #[test]
    fn one_that_lost_its_colors_has_the_same_text_with_each() {
        let mut all = all();
        let thumb = all.iter_mut().find(|emoji| &*emoji.text == "👍").unwrap();
        thumb.lose_tones();
        assert_eq!(thumb.with(Tone::Dark), "👍");
    }

    #[test]
    fn it_is_the_same_with_another_skin_or_without_the_style() {
        let all = all();
        let of = |text: &str| all.iter().find(|emoji| &*emoji.text == text).unwrap();
        assert!(of("👍").is("👍🏽"));
        assert!(of("❤️").is("❤"));
        assert!(!of("👍").is("👎"));
        // One is a symbol, and the other an emoji.
        assert!(of("♥").is("♥️") && of("♥️").is("♥"));
        assert!(of("♥").goes_as("♥") && !of("♥️").goes_as("♥"));
        assert!(of("👍").goes_as("👍🏽"));
    }

    #[test]
    fn a_symbol_says_nothing_of_how_it_is_drawn() {
        for symbol in all().iter().filter(|emoji| emoji.is_symbol()) {
            assert!(!symbol.text.contains(is_a_style), "{}", symbol.name);
        }
    }

    #[test]
    fn says_what_an_older_macos_may_not_draw() {
        let all = all();
        let of = |text: &str| all.iter().find(|emoji| &*emoji.text == text).unwrap();
        assert_eq!(of("🎉").newer, None);
        assert_eq!(of("🫨").newer, Some(Newer::Itself));
        assert_eq!(of("👯").newer, Some(Newer::Tones));
    }

    #[test]
    fn what_is_not_the_file_is_refused() {
        assert!(read(b"[]").unwrap().is_empty());
        assert!(read(b"{").is_err());
        assert!(read(br#"[{"text":"a","group":"people","names":[],"words":[]}]"#).is_err());
    }
}
