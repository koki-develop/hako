//! What the page lists: every emoji and symbol by its kind, under those that are used most,
//! or those that were found. No Tauri types.

use std::cmp::Reverse;
use std::collections::HashMap;

use serde::Serialize;

use super::data::{Emoji, Kind};
use super::search::{Hit, search};
use super::tone::Tone;

/// How many of those used most are listed, which are two rows of the page.
const MOST_USED: usize = 24;

/// The emoji under one heading.
#[derive(Debug, PartialEq, Serialize)]
pub struct Section {
    /// Nothing when all that was found are of one sort, which needs no heading.
    pub heading: Option<Heading>,
    pub emoji: Vec<Shown>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Heading {
    Used,
    /// Those that were found and are no symbols.
    Emoji,
    #[serde(untagged)]
    Of(Kind),
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Shown {
    /// With the color of the skin the user chose.
    pub text: String,
    pub name: String,
    /// Whether it is drawn as a letter is.
    pub symbol: bool,
}

impl Shown {
    fn of(emoji: &Emoji, tone: Tone) -> Shown {
        Shown {
            text: emoji.with(tone).to_owned(),
            name: emoji.name.to_string(),
            symbol: emoji.is_symbol(),
        }
    }
}

/// What is listed for `query`, given how much each counts that was used, by its text
/// without the color of a skin.
pub fn listed(
    emoji: &[Emoji],
    query: &str,
    weights: &HashMap<String, f64>,
    tone: Tone,
) -> Vec<Section> {
    let weight = |emoji: &Emoji| weights.get(&*emoji.text).copied().unwrap_or(0.0);
    match search(emoji, query) {
        None => everything(emoji, weight, tone),
        Some(hits) => {
            let hits = hits.into_iter().map(|hit| (&emoji[hit.at], hit)).collect();
            found(hits, weight, tone)
        }
    }
}

fn everything(emoji: &[Emoji], weight: impl Fn(&Emoji) -> f64, tone: Tone) -> Vec<Section> {
    let mut used: Vec<&Emoji> = emoji.iter().filter(|emoji| weight(emoji) > 0.0).collect();
    used.sort_by(|one, other| weight(other).total_cmp(&weight(one)));
    used.truncate(MOST_USED);
    let used = (!used.is_empty()).then(|| Section {
        heading: Some(Heading::Used),
        emoji: used
            .into_iter()
            .map(|emoji| Shown::of(emoji, tone))
            .collect(),
    });
    let kinds = emoji
        .chunk_by(|one, other| one.kind == other.kind)
        .map(|chunk| Section {
            heading: Some(Heading::Of(chunk[0].kind)),
            emoji: chunk.iter().map(|emoji| Shown::of(emoji, tone)).collect(),
        });
    used.into_iter().chain(kinds).collect()
}

/// The emoji, then the symbols, or the other way around when the user takes one of the
/// symbols more than any of the emoji. The closest come first, of those the ones the user
/// takes most, and then those that people send most. What one thinks of first comes before
/// them all, but for those as close that the user takes more.
fn found(mut hits: Vec<(&Emoji, Hit)>, weight: impl Fn(&Emoji) -> f64, tone: Tone) -> Vec<Section> {
    let place = |emoji: &Emoji| emoji.often.unwrap_or(usize::MAX);
    hits.sort_by(|(one, hit), (other, than)| {
        hit.closeness
            .cmp(&than.closeness)
            .then_with(|| weight(other).total_cmp(&weight(one)))
            .then(place(one).cmp(&place(other)))
    });
    if let Some(at) = hits.iter().position(|(_, hit)| hit.is_first) {
        let (first, hit) = hits.remove(at);
        let (mut ahead, after): (Vec<_>, Vec<_>) = hits.into_iter().partition(|(emoji, one)| {
            emoji.is_symbol() == first.is_symbol()
                && one.closeness <= hit.closeness
                && weight(emoji) > weight(first)
        });
        ahead.push((first, hit));
        ahead.extend(after);
        hits = ahead;
    }
    let most = |symbols: bool| {
        hits.iter()
            .filter(|(emoji, _)| emoji.is_symbol() == symbols)
            .map(|(emoji, _)| weight(emoji))
            .fold(0.0, f64::max)
    };
    let symbols_first = most(true) > most(false);
    let mut sorts = [(Heading::Emoji, false), (Heading::Of(Kind::Symbols), true)];
    sorts.sort_by_key(|(_, symbols)| Reverse(*symbols == symbols_first));
    let mut sections: Vec<Section> = sorts
        .into_iter()
        .map(|(heading, symbols)| Section {
            heading: Some(heading),
            emoji: hits
                .iter()
                .filter(|(emoji, _)| emoji.is_symbol() == symbols)
                .map(|(emoji, _)| Shown::of(emoji, tone))
                .collect(),
        })
        .filter(|section| !section.emoji.is_empty())
        .collect();
    if let [alone] = &mut sections[..] {
        alone.heading = None;
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::emoji::data::{read, tests::all};

    fn weights(used: &[(&str, f64)]) -> HashMap<String, f64> {
        used.iter()
            .map(|(text, weight)| ((*text).to_owned(), *weight))
            .collect()
    }

    /// The headings with the texts under them.
    fn shown(sections: &[Section]) -> Vec<(Option<Heading>, Vec<&str>)> {
        sections
            .iter()
            .map(|section| {
                let texts = section.emoji.iter().map(|shown| &*shown.text).collect();
                (section.heading, texts)
            })
            .collect()
    }

    fn hearts() -> Vec<Emoji> {
        read(
            r#"[
                {"text":"💔","group":"people","names":["割れたハート","broken heart"],"words":["ハート"]},
                {"text":"💙","group":"people","names":["青いハート","blue heart"],"words":["ハート"]},
                {"text":"♡","group":"symbols","names":["白いハート","white heart"],"words":["ハート"]},
                {"text":"♥","group":"symbols","names":["ハート","heart"],"words":[]}
            ]"#
            .as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn lists_every_one_by_its_kind() {
        let all = all();
        for query in ["", "　 "] {
            let sections = listed(&all, query, &HashMap::new(), Tone::None);
            assert_eq!(sections.len(), 9);
            assert_eq!(sections[0].heading, Some(Heading::Of(Kind::People)));
            assert_eq!(sections[8].heading, Some(Heading::Of(Kind::Symbols)));
            let count: usize = sections.iter().map(|section| section.emoji.len()).sum();
            assert_eq!(count, all.len());
        }
    }

    #[test]
    fn those_used_most_come_first_and_stay_where_they_are() {
        let hearts = hearts();
        let used = weights(&[("♥", 1.0), ("💙", 2.5)]);
        assert_eq!(
            shown(&listed(&hearts, "", &used, Tone::None)),
            [
                (Some(Heading::Used), vec!["💙", "♥"]),
                (Some(Heading::Of(Kind::People)), vec!["💔", "💙"]),
                (Some(Heading::Of(Kind::Symbols)), vec!["♡", "♥"]),
            ]
        );
    }

    #[test]
    fn two_rows_of_those_used_most_are_listed() {
        let all = all();
        let used: HashMap<_, _> = all[..40]
            .iter()
            .map(|emoji| (emoji.text.to_string(), 1.0))
            .collect();
        let sections = listed(&all, "", &used, Tone::None);
        assert_eq!(sections[0].heading, Some(Heading::Used));
        assert_eq!(sections[0].emoji.len(), 24);
        assert_eq!(sections[0].emoji[0].text, *all[0].text);
    }

    /// As when a later Hako has it under another text, or this macOS cannot draw it.
    #[test]
    fn one_that_was_used_and_is_not_there_leaves_its_place_to_the_next() {
        let used = weights(&[("🫥🫥", 9.0), ("💙", 1.0)]);
        let hearts = hearts();
        let sections = listed(&hearts, "", &used, Tone::None);
        assert_eq!(shown(&sections)[0], (Some(Heading::Used), vec!["💙"]));
        let used = weights(&[("🫥🫥", 9.0)]);
        let sections = listed(&hearts, "", &used, Tone::None);
        assert_eq!(sections[0].heading, Some(Heading::Of(Kind::People)));
    }

    #[test]
    fn the_closest_come_first_then_those_used_most() {
        let hearts = hearts();
        let none = HashMap::new();
        assert_eq!(
            shown(&listed(&hearts, "ハート", &none, Tone::None)),
            [
                (Some(Heading::Emoji), vec!["💔", "💙"]),
                (Some(Heading::Of(Kind::Symbols)), vec!["♥", "♡"]),
            ]
        );
        let used = weights(&[("💙", 1.0), ("♡", 0.5)]);
        assert_eq!(
            shown(&listed(&hearts, "ハート", &used, Tone::None)),
            [
                (Some(Heading::Emoji), vec!["💙", "💔"]),
                (Some(Heading::Of(Kind::Symbols)), vec!["♥", "♡"]),
            ]
        );
    }

    /// Return pastes the first right away.
    #[test]
    fn the_first_is_the_one_people_think_of() {
        let all = all();
        for (query, text) in [
            ("ハート", "❤️"),
            ("heart", "❤️"),
            ("star", "⭐"),
            ("ほし", "⭐"),
            ("笑", "😂"),
            ("わらう", "😂"),
            ("泣", "😭"),
            ("ok", "👌"),
            ("いいね", "👍"),
            ("good", "👍"),
            ("ありがとう", "🙏"),
            ("おめでとう", "🎉"),
            ("火", "🔥"),
            ("怒", "😡"),
            ("花", "🌸"),
            ("水", "💧"),
            ("チョコ", "🍫"),
            ("milk", "🥛"),
            ("car", "🚗"),
            ("矢印", "➡️"),
        ] {
            let sections = listed(&all, query, &HashMap::new(), Tone::None);
            assert_eq!(sections[0].emoji[0].text, text, "{query}");
        }
        for emoji in &all {
            for word in emoji.firsts() {
                let sections = listed(&all, word, &HashMap::new(), Tone::None);
                assert_eq!(sections[0].emoji[0].text, *emoji.text, "{word}");
            }
        }
        let first = |query: &str, used: &str| {
            let sections = listed(&all, query, &weights(&[(used, 9.0)]), Tone::None);
            sections[0].emoji[0].text.clone()
        };
        // What the user takes comes before what people send most.
        assert_eq!(first("party", "🥳"), "🥳");
        assert_eq!(first("おめでとう", "🥳"), "🥳");
        assert_eq!(first("ハート", "💙"), "💙");
        // But not before one that is closer.
        assert_eq!(first("star", "🤩"), "⭐");
    }

    #[test]
    fn the_symbols_come_first_when_the_user_takes_one_of_them_more() {
        let used = weights(&[("💙", 1.0), ("♡", 2.0)]);
        let hearts = hearts();
        let sections = listed(&hearts, "ハート", &used, Tone::None);
        assert_eq!(sections[0].heading, Some(Heading::Of(Kind::Symbols)));
        assert_eq!(sections[1].heading, Some(Heading::Emoji));
    }

    #[test]
    fn those_of_one_sort_have_no_heading() {
        let hearts = hearts();
        let of = |query| listed(&hearts, query, &HashMap::new(), Tone::None);
        assert_eq!(shown(&of("blue")), [(None, vec!["💙"])]);
        assert_eq!(shown(&of("white")), [(None, vec!["♡"])]);
        assert!(of("ない").is_empty());
    }

    /// It counts as the same one, whichever color the user had then.
    #[test]
    fn has_the_color_of_the_skin_the_user_chose() {
        let all = all();
        let used = weights(&[("👍", 1.0), ("🎉", 0.5)]);
        let sections = listed(&all, "", &used, Tone::Medium);
        assert_eq!(shown(&sections)[0], (Some(Heading::Used), vec!["👍🏽", "🎉"]));
        let sections = listed(&all, "👍", &used, Tone::Medium);
        assert_eq!(shown(&sections), [(None, vec!["👍🏽"])]);
    }

    /// As `src/launcher/backend.ts` has them.
    #[test]
    fn the_page_knows_each_heading() {
        for (heading, name) in [
            (Heading::Used, "used"),
            (Heading::Emoji, "emoji"),
            (Heading::Of(Kind::People), "people"),
            (Heading::Of(Kind::Symbols), "symbols"),
        ] {
            assert_eq!(serde_json::to_value(heading).unwrap(), name);
        }
    }
}
