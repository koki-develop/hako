//! Matching what was typed against names, the way fzf does: the letters in
//! order, not necessarily next to each other (slk finds Slack). Pure, no Tauri
//! types.

use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use unicode_normalization::UnicodeNormalization;

/// Something a search can find.
pub trait Searchable {
    /// The name shown for it, which also breaks ties.
    fn name(&self) -> &str;
    /// The names it is found by, each made with [`key`].
    fn keys(&self) -> &[String];
}

/// Puts a name, or what was typed, in the form both are compared in.
///
/// NFKC joins voiced marks that macOS file names keep apart (ガ written as カ
/// and ゙), which the matcher would otherwise read as two letters, and turns
/// full-width letters into plain ones. Katakana becomes hiragana, so メモ is
/// found by めも, which is what a Japanese input method shows before it
/// converts.
pub fn key(text: &str) -> String {
    text.nfkc().map(hiragana).collect()
}

fn hiragana(c: char) -> char {
    match c {
        // Katakana from ァ to ヶ, and the marks ヽ ヾ, sit 0x60 above their
        // hiragana.
        'ァ'..='ヶ' | 'ヽ'..='ヾ' => char::from_u32(u32::from(c) - 0x60).unwrap_or(c),
        _ => c,
    }
}

/// The items `query` finds, all of them, best first. The items may come from
/// several lists joined into one.
///
/// The query is split into words at whitespace, and an item has to match
/// every word. Symbols such as `!`, `^` and `\` are letters like any other,
/// and case does not matter. Items with the same score come shortest name
/// first, then by name, then in the order they were given.
pub fn search<'a, T: Searchable + 'a>(
    items: impl IntoIterator<Item = &'a T>,
    query: &str,
) -> Vec<&'a T> {
    let pattern = words(&key(query));
    if pattern.atoms.is_empty() {
        return Vec::new();
    }
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();

    let mut hits: Vec<(u32, &T)> = items
        .into_iter()
        .filter_map(|item| {
            let score = item
                .keys()
                .iter()
                .filter_map(|key| pattern.score(Utf32Str::new(key, &mut buf), &mut matcher))
                .max()?;
            Some((score, item))
        })
        .collect();
    hits.sort_by(|(a_score, a), (b_score, b)| {
        b_score
            .cmp(a_score)
            .then_with(|| a.name().chars().count().cmp(&b.name().chars().count()))
            .then_with(|| a.name().cmp(b.name()))
    });
    hits.into_iter().map(|(_, item)| item).collect()
}

/// The words of a query, each to be found on its own.
///
/// They are split here and not by `Pattern::new`, which splits at spaces
/// alone and takes a backslash before one to join two words.
fn words(query: &str) -> Pattern {
    let word = |word| {
        // The `false` keeps a backslash a letter, where `true` makes it an
        // escape.
        Atom::new(
            word,
            CaseMatching::Ignore,
            Normalization::Smart,
            AtomKind::Fuzzy,
            false,
        )
    };
    let mut pattern = Pattern::default();
    pattern.atoms.extend(query.split_whitespace().map(word));
    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Item {
        name: String,
        keys: Vec<String>,
    }

    impl Searchable for Item {
        fn name(&self) -> &str {
            &self.name
        }
        fn keys(&self) -> &[String] {
            &self.keys
        }
    }

    /// An item shown as `name` and found by `name` and `others`.
    fn item(name: &str, others: &[&str]) -> Item {
        Item {
            name: name.to_owned(),
            keys: std::iter::once(name)
                .chain(others.iter().copied())
                .map(key)
                .collect(),
        }
    }

    fn names(items: &[Item], query: &str) -> Vec<String> {
        search(items, query)
            .into_iter()
            .map(|item| item.name.clone())
            .collect()
    }

    fn apps() -> Vec<Item> {
        vec![
            item("Slack", &[]),
            item("Safari", &[]),
            item("メモ", &["Notes"]),
            item("システム設定", &["System Settings"]),
            item("ターミナル", &["Terminal"]),
            item("Hako!^", &[]),
        ]
    }

    #[test]
    fn finds_by_either_name_and_shows_the_first() {
        assert_eq!(names(&apps(), "notes"), ["メモ"]);
        assert_eq!(names(&apps(), "メモ"), ["メモ"]);
    }

    #[test]
    fn finds_letters_that_are_not_next_to_each_other() {
        assert_eq!(names(&apps(), "slk"), ["Slack"]);
    }

    #[test]
    fn ignores_case() {
        assert_eq!(names(&apps(), "SLK"), ["Slack"]);
    }

    #[test]
    fn matches_each_word_on_its_own() {
        // Out of order, so only words matched one by one find it.
        assert_eq!(names(&apps(), "set sys"), ["システム設定"]);
    }

    #[test]
    fn treats_symbols_as_letters() {
        assert_eq!(names(&apps(), "!"), ["Hako!^"]);
        assert_eq!(names(&apps(), "^"), ["Hako!^"]);
    }

    #[test]
    fn splits_words_at_a_space_after_a_backslash() {
        // One word, "c: tools", would not find it: the name has no space.
        let items = vec![item("C:\\Tools", &[])];
        assert_eq!(names(&items, "c:\\ tools"), ["C:\\Tools"]);
    }

    #[test]
    fn finds_nothing_for_a_backslash_no_name_has() {
        // One word, "system set", would find システム設定.
        assert!(names(&apps(), "system\\ set").is_empty());
    }

    #[test]
    fn finds_a_backslash_next_to_japanese_letters() {
        let items = vec![item("メモ\\帳", &[])];
        assert_eq!(names(&items, "メモ\\帳"), ["メモ\\帳"]);
    }

    #[test]
    fn splits_words_at_tabs_and_line_breaks() {
        assert_eq!(names(&apps(), "set\tsys"), ["システム設定"]);
        assert_eq!(names(&apps(), "set\nsys"), ["システム設定"]);
        assert_eq!(names(&apps(), "set\r\nsys"), ["システム設定"]);
    }

    #[test]
    fn finds_names_whose_voiced_marks_are_kept_apart() {
        // ガレージバンド with ガ written as カ and ゙.
        let decomposed = "\u{30AB}\u{3099}レージバンド";
        let items = vec![item(decomposed, &[])];
        assert_eq!(names(&items, "ガレ"), [decomposed]);
        assert_eq!(names(&items, "\u{30AB}\u{3099}レ"), [decomposed]);
    }

    #[test]
    fn finds_full_width_letters() {
        assert_eq!(names(&apps(), "Ｓｌａｃｋ"), ["Slack"]);
    }

    #[test]
    fn finds_katakana_by_hiragana_and_half_width_katakana() {
        assert_eq!(names(&apps(), "めも"), ["メモ"]);
        assert_eq!(names(&apps(), "ﾒﾓ"), ["メモ"]);
        assert_eq!(names(&apps(), "たーみなる"), ["ターミナル"]);
    }

    #[test]
    fn finds_nothing_for_letters_no_name_has() {
        assert!(names(&apps(), "xyz").is_empty());
    }

    #[test]
    fn finds_nothing_for_an_empty_query() {
        assert!(names(&apps(), "").is_empty());
        assert!(names(&apps(), "  \u{3000}").is_empty());
    }

    #[test]
    fn puts_the_closer_match_before_the_shorter_name() {
        let items = vec![item("Sol", &[]), item("Slack", &[])];
        assert_eq!(names(&items, "sl"), ["Slack", "Sol"]);
    }

    #[test]
    fn finds_nothing_when_one_of_the_words_matches_no_name() {
        assert!(names(&apps(), "set xyz").is_empty());
    }

    #[test]
    fn ignores_spaces_around_the_words() {
        assert_eq!(names(&apps(), " slk\u{3000}"), ["Slack"]);
    }

    #[test]
    fn breaks_ties_by_length_then_by_name() {
        let items = vec![item("Xb", &[]), item("Abc", &[]), item("Ab", &[])];
        assert_eq!(names(&items, "b"), ["Ab", "Xb", "Abc"]);
    }

    #[test]
    fn orders_lists_joined_together_as_one_list() {
        let first = [item("Sol", &[]), item("Xb", &[])];
        let second = [item("Slack", &[]), item("Ab", &[])];
        let joined: Vec<String> = search(first.iter().chain(&second), "s")
            .into_iter()
            .map(|item| item.name.clone())
            .collect();
        let together = vec![
            item("Sol", &[]),
            item("Xb", &[]),
            item("Slack", &[]),
            item("Ab", &[]),
        ];

        assert_eq!(joined, names(&together, "s"));
        assert_eq!(joined, ["Sol", "Slack"]);
    }

    #[test]
    fn returns_every_match_in_order() {
        let items: Vec<Item> = (0..12)
            .rev()
            .map(|i| item(&format!("App {i:02}"), &[]))
            .collect();
        assert_eq!(
            names(&items, "app"),
            [
                "App 00", "App 01", "App 02", "App 03", "App 04", "App 05", "App 06", "App 07",
                "App 08", "App 09", "App 10", "App 11"
            ]
        );
    }
}
