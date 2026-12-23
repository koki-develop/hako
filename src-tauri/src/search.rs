//! Matching what was typed against names, the way fzf does: the letters in
//! order, not necessarily next to each other (slk finds Slack). Pure, no Tauri
//! types.

use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization, Pattern};
use std::cmp::Reverse;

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

/// Items opened at least this much lately are put first when nothing is
/// typed: about once in the last 60 days. See usage.rs for the weights.
pub const FREQUENT: f64 = 0.25;

/// How many points use can add to how well an item matches, at most: less
/// than half of what one matched letter scores (16), so use only reorders
/// items that match about as well, and never passes one that clearly matches
/// better.
const MOST_ADDED: f64 = 8.0;

/// The weight of use that adds half of [`MOST_ADDED`]: about two openings
/// lately.
const HALF_ADDED_AT: f64 = 2.0;

/// The points are compared in steps of 1/1024, as whole numbers, so that
/// what use adds stays below [`MOST_ADDED`] however it rounds.
const STEPS: u64 = 1024;

/// The items `query` finds, best first, given how much each was used lately
/// (`weight`, 0 for an item never opened). The items may come from several
/// lists joined into one.
///
/// The query is split into words at whitespace, and an item has to match
/// every word. Symbols such as `!`, `^` and `\` are letters like any other,
/// and case does not matter. Items come by how well they match, plus a little
/// for use; then one with a name typed in full, then shortest name shown first,
/// then shortest of the names that matched, then by name, then in the order they
/// were given.
///
/// With no words, every item comes: the ones used lately ([`FREQUENT`]) first,
/// most used first, then the rest by name.
pub fn search<'a, T: Searchable + 'a>(
    items: impl IntoIterator<Item = &'a T>,
    query: &str,
    weight: impl Fn(&T) -> f64,
) -> Vec<&'a T> {
    let typed = key(query);
    let pattern = words(&typed);
    if pattern.atoms.is_empty() {
        return everything(items, weight);
    }
    let typed = typed.trim().to_lowercase();
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();

    let mut hits: Vec<(u64, Best, &T)> = items
        .into_iter()
        .filter_map(|item| {
            let best = item
                .keys()
                .iter()
                .filter_map(|key| {
                    let score = pattern.score(Utf32Str::new(key, &mut buf), &mut matcher)?;
                    Some(Best {
                        score,
                        in_full: key.to_lowercase() == typed,
                        length: Reverse(key.chars().count()),
                    })
                })
                .max()?;
            let points = u64::from(best.score) * STEPS + added(weight(item));
            Some((points, best, item))
        })
        .collect();
    hits.sort_by_cached_key(|(points, best, item)| {
        (
            Reverse((*points, best.in_full)),
            item.name().chars().count(),
            Reverse(best.length),
            NameOrder::of(*item),
        )
    });
    hits.into_iter().map(|(_, _, item)| item).collect()
}

/// How the name of an item that matches best does: the shortest of them when
/// several match as well.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Best {
    score: u32,
    /// Whether the whole name was typed, which adds nothing to the score.
    in_full: bool,
    length: Reverse<usize>,
}

/// Whether `query` has no words to find, as when nothing is typed: then
/// [`search`] lists every item.
pub fn is_blank(query: &str) -> bool {
    words(&key(query)).atoms.is_empty()
}

/// Every item: the ones used lately first, most used first, then the rest by
/// name.
fn everything<'a, T: Searchable + 'a>(
    items: impl IntoIterator<Item = &'a T>,
    weight: impl Fn(&T) -> f64,
) -> Vec<&'a T> {
    let mut all: Vec<(f64, &T)> = items.into_iter().map(|item| (weight(item), item)).collect();
    all.sort_by_cached_key(|&(weight, item)| {
        let used = weight >= FREQUENT;
        // Weights are never negative or NaN, so their bits order as they do.
        let most_used = if used {
            Reverse(weight.to_bits())
        } else {
            Reverse(0)
        };
        (!used, most_used, NameOrder::of(item))
    });
    all.into_iter().map(|(_, item)| item).collect()
}

/// The points use adds for `weight`, in steps: up to [`MOST_ADDED`], never
/// reaching it.
fn added(weight: f64) -> u64 {
    if weight <= 0.0 {
        return 0;
    }
    let most = MOST_ADDED as u64 * STEPS - 1;
    let added = MOST_ADDED * weight / (weight + HALF_ADDED_AT) * STEPS as f64;
    (added as u64).min(most)
}

/// The order of names: as they are found (full and half width alike, katakana
/// as hiragana), ignoring case, then as written.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct NameOrder(String, String);

impl NameOrder {
    fn of(item: &impl Searchable) -> NameOrder {
        NameOrder(key(item.name()).to_lowercase(), item.name().to_owned())
    }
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
        used(items, query, &[])
    }

    /// The names `query` finds, with the items named in `weights` used that
    /// much lately and the rest never.
    fn used(items: &[Item], query: &str, weights: &[(&str, f64)]) -> Vec<String> {
        let weight = |item: &Item| {
            weights
                .iter()
                .find(|(name, _)| *name == item.name)
                .map_or(0.0, |(_, weight)| *weight)
        };
        search(items, query, weight)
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
    fn lists_every_item_by_name_for_an_empty_query() {
        let all = [
            "Hako!^",
            "Safari",
            "Slack",
            "システム設定",
            "ターミナル",
            "メモ",
        ];
        assert_eq!(names(&apps(), ""), all);
        assert_eq!(names(&apps(), "  \u{3000}"), all);
    }

    #[test]
    fn says_a_query_of_spaces_alone_is_blank() {
        assert!(is_blank(""));
        assert!(is_blank(" \u{3000}\t\n"));
        assert!(!is_blank(" s "));
    }

    #[test]
    fn lists_the_items_used_lately_first_for_an_empty_query() {
        let weights = [("メモ", 0.25), ("Slack", 3.0), ("ターミナル", 0.2)];
        assert_eq!(
            used(&apps(), "", &weights),
            // ターミナル was used too little lately, and goes by its name.
            [
                "Slack",
                "メモ",
                "Hako!^",
                "Safari",
                "システム設定",
                "ターミナル"
            ]
        );
        assert_eq!(used(&apps(), " ", &weights)[..2], ["Slack", "メモ"]);
    }

    #[test]
    fn orders_names_ignoring_case_and_width_and_kana() {
        let items = vec![
            item("Zoom", &[]),
            item("iMovie", &[]),
            item("ｶﾒﾗ", &[]),
            item("あいうえお", &[]),
            item("カメラ", &[]),
            item("計算機", &[]),
            item("Image Capture", &[]),
        ];
        assert_eq!(
            names(&items, ""),
            [
                "Image Capture",
                "iMovie",
                "Zoom",
                "あいうえお",
                // The same name either way: then as written.
                "カメラ",
                "ｶﾒﾗ",
                "計算機",
            ]
        );
    }

    #[test]
    fn puts_a_name_typed_in_full_first() {
        // Both start with what is typed.
        let items = vec![
            item("Login Items", &["ログイン項目"]),
            item("The Record of Hako", &["ログ", "Log", "Hako Logs"]),
        ];
        for query in ["ログ", "ろぐ", "log", "LOG", "ｌｏｇ", "log "] {
            assert_eq!(
                names(&items, query),
                ["The Record of Hako", "Login Items"],
                "{query}"
            );
        }
    }

    #[test]
    fn puts_the_shorter_of_the_names_that_matched_first_when_those_shown_are_as_long() {
        let items = vec![item("Hako A", &[]), item("Hako B", &["Hako"])];
        assert_eq!(names(&items, "ha"), ["Hako B", "Hako A"]);
        // The name shown goes first.
        let items = vec![item("Hako A", &["Settings"]), item("Mac", &["Settings B"])];
        assert_eq!(names(&items, "set"), ["Mac", "Hako A"]);
    }

    #[test]
    fn puts_the_more_used_of_items_that_match_as_well_first() {
        // Each starts with s: 36 points each.
        let items = vec![
            item("Slack", &[]),
            item("Safari", &[]),
            item("Spotify", &[]),
        ];
        assert_eq!(names(&items, "s"), ["Slack", "Safari", "Spotify"]);
        assert_eq!(
            used(&items, "s", &[("Spotify", 1.0), ("Safari", 4.0)]),
            ["Safari", "Spotify", "Slack"]
        );
    }

    #[test]
    fn lets_an_item_used_a_few_times_lately_pass_one_that_matches_a_little_better() {
        // ms: Messages 49 points, Microsoft Teams 46.
        let items = vec![item("Messages", &[]), item("Microsoft Teams", &[])];
        assert_eq!(names(&items, "ms"), ["Messages", "Microsoft Teams"]);
        // Once lately adds 8/3 points, short of the 3 between them.
        assert_eq!(
            used(&items, "ms", &[("Microsoft Teams", 1.0)]),
            ["Messages", "Microsoft Teams"]
        );
        assert_eq!(
            used(&items, "ms", &[("Microsoft Teams", 3.0)]),
            ["Microsoft Teams", "Messages"]
        );
    }

    #[test]
    fn never_lets_use_pass_an_item_that_clearly_matches_better() {
        // sa: Safari 62 points, Slack 49.
        let items = vec![item("Slack", &[]), item("Safari", &[])];
        assert_eq!(used(&items, "sa", &[("Slack", 1e6)]), ["Safari", "Slack"]);
    }

    #[test]
    fn never_lets_use_pass_an_item_that_matches_eight_points_better() {
        let most = added(f64::MAX);
        assert!(most < 8 * STEPS, "{most}");
        assert!(most > 8 * STEPS - 8, "{most}");
        assert_eq!(added(1e300), most);
    }

    #[test]
    fn adds_nothing_for_an_item_never_used() {
        assert_eq!(added(0.0), 0);
        assert_eq!(added(2.0), 4 * STEPS);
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
        let joined: Vec<String> = search(first.iter().chain(&second), "s", |_| 0.0)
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
