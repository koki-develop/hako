//! Which language a text is translated into. It is in Japanese or it is not: Claude finds out
//! by itself what it is then. No Tauri types.

use std::iter;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    Japanese,
    English,
    Korean,
    ChineseSimplified,
    ChineseTraditional,
    Spanish,
    French,
    German,
}

impl Language {
    /// What Claude is told.
    pub fn name(self) -> &'static str {
        match self {
            Language::Japanese => "Japanese",
            Language::English => "English",
            Language::Korean => "Korean",
            Language::ChineseSimplified => "Simplified Chinese",
            Language::ChineseTraditional => "Traditional Chinese",
            Language::Spanish => "Spanish",
            Language::French => "French",
            Language::German => "German",
        }
    }
}

/// What a text is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// There is no word in it.
    None,
    Japanese,
    Other,
    /// Nothing but kanji, which can be Chinese too. It counts as [`Kind::Other`].
    Kanji,
}

/// What the two kinds are translated into, as the user chose last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Targets {
    japanese: Language,
    other: Language,
}

impl Default for Targets {
    fn default() -> Targets {
        Targets {
            japanese: Language::English,
            other: Language::Japanese,
        }
    }
}

impl Targets {
    pub fn of(&self, kind: Kind) -> Language {
        match kind {
            Kind::None | Kind::Japanese => self.japanese,
            Kind::Other | Kind::Kanji => self.other,
        }
    }

    /// Takes what the user chose for a text of this kind, and says whether it did: where the
    /// kind is not known, it is for that text alone.
    pub fn choose(&mut self, kind: Kind, language: Language) -> bool {
        match kind {
            Kind::Japanese => self.japanese = language,
            Kind::Other => self.other = language,
            Kind::None | Kind::Kanji => return false,
        }
        true
    }
}

/// How much of a text in Japanese is kana at the least, in percent. An English word counts as
/// one letter, so that a few names in it change nothing.
const KANA: usize = 20;

pub fn kind_of(text: &str) -> Kind {
    let (mut kana, mut kanji, mut others) = (0, 0, 0);
    for word in without_addresses(text).split_whitespace() {
        let mut before = None;
        for letter in word.chars().map(script).chain(iter::once(None)) {
            match letter {
                Some(Script::Kana) => kana += 1,
                Some(Script::Kanji) => kanji += 1,
                Some(Script::Hangul) => others += 1,
                Some(Script::Word) if before != letter => others += 1,
                _ => {}
            }
            before = letter;
        }
    }
    let all = kana + kanji + others;
    match all {
        0 => Kind::None,
        _ if kana * 100 >= all * KANA => Kind::Japanese,
        _ if kanji == all => Kind::Kanji,
        _ => Kind::Other,
    }
}

/// Japanese has no space around an address.
fn without_addresses(text: &str) -> String {
    let mut parts = text.split("://");
    let mut rest = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let scheme = rest.trim_end_matches(|letter: char| letter.is_ascii_alphanumeric());
        rest.truncate(scheme.len());
        rest.push(' ');
        rest.push_str(part.trim_start_matches(|letter: char| letter.is_ascii_graphic()));
    }
    rest
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Kana,
    Kanji,
    Hangul,
    /// One that has more than one letter for a word.
    Word,
}

/// None for a sign or a digit.
fn script(letter: char) -> Option<Script> {
    match letter {
        '\u{3041}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9D}' => {
            (!"゛゜゠・".contains(letter)).then_some(Script::Kana)
        }
        '々'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{323AF}' => Some(Script::Kanji),
        '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}' => {
            Some(Script::Hangul)
        }
        '\'' | '’' => None,
        _ => letter.is_alphabetic().then_some(Script::Word),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_japanese_from_any_other_language() {
        for (text, kind) in [
            ("明日のリリースは延期します。", Kind::Japanese),
            // Names in English, and an address, change nothing.
            ("Claude Code を Mac に install する", Kind::Japanese),
            ("これ https://example.com/a/very/long/path", Kind::Japanese),
            (
                "詳細はhttps://example.com/docsを見てください Claude Code",
                Kind::Japanese,
            ),
            ("ｶﾀｶﾅ", Kind::Japanese),
            (
                "Please see the 絵文字 picker in the settings of the app",
                Kind::Other,
            ),
            (
                "The word です is a copula that ends a polite sentence",
                Kind::Other,
            ),
            ("내일 릴리스는 연기합니다.", Kind::Other),
            ("我们明天发布 Hako", Kind::Other),
            ("请看https://example.com/a", Kind::Kanji),
            ("了解", Kind::Kanji),
            ("明天的发布推迟了。", Kind::Kanji),
            ("", Kind::None),
            (" \n", Kind::None),
            ("123 → 456!", Kind::None),
            ("https://example.com", Kind::None),
        ] {
            assert_eq!(kind_of(text), kind, "{text}");
        }
    }

    #[test]
    fn goes_into_what_the_user_chose_last_for_that_kind() {
        let mut targets = Targets::default();
        assert_eq!(targets.of(Kind::Japanese), Language::English);
        assert_eq!(targets.of(Kind::Other), Language::Japanese);
        assert!(targets.choose(Kind::Japanese, Language::Korean));
        assert_eq!(targets.of(Kind::Japanese), Language::Korean);
        assert_eq!(targets.of(Kind::Other), Language::Japanese);
    }

    #[test]
    fn keeps_no_choice_for_a_text_of_kanji_alone() {
        let mut targets = Targets::default();
        assert!(!targets.choose(Kind::Kanji, Language::English));
        assert_eq!(targets, Targets::default());
    }

    /// The page and what is kept of the user have them by these names.
    #[test]
    fn each_has_its_name() {
        let names = serde_json::to_value([Language::Japanese, Language::ChineseSimplified]);
        assert_eq!(
            names.unwrap(),
            serde_json::json!(["japanese", "chineseSimplified"])
        );
    }
}
