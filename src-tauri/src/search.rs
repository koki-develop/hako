//! Matching what was typed against names, the way fzf does: the letters in
//! order, not necessarily next to each other (slk finds Slack). Pure, no Tauri
//! types.

use nucleo_matcher::chars::{normalize, to_lower_case};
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
    /// Words it is found by besides its names, each made with [`key`]: when one
    /// starts with what was typed. It then comes after what a name found.
    fn words(&self) -> &[String] {
        &[]
    }
    fn rank(&self) -> Rank {
        Rank::default()
    }
}

/// How far down the list an item comes, before how well it matches is asked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Rank {
    /// With the apps. Found by letters that are not next to each other too.
    #[default]
    First,
    /// With the apps too, but found only by words that are in a name just as they were
    /// typed. For an item with all its names in one, which almost any letters would find.
    AsTyped,
    /// After those, for the many items inside something of the first rank. Found
    /// only by words that are in a name just as they were typed, or it would come
    /// for almost any letters.
    Inside,
    /// The same, after the other ones inside: for a crowd that would bury them.
    FarInside,
}

impl Rank {
    /// Whether the item is inside something that is listed too.
    pub fn is_inside(self) -> bool {
        matches!(self, Rank::Inside | Rank::FarInside)
    }
}

/// Where an item found comes, by its rank and what found it. The ones above all
/// come before the ones below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    First,
    Inside,
    FarInside,
    ByWord,
    FarByWord,
}

/// Puts a name, or what was typed, in the form both are compared in.
///
/// NFKC joins voiced marks that macOS file names keep apart (ガ written as カ
/// and ゙), which the matcher would otherwise read as two letters, and turns
/// full-width letters into plain ones. Katakana becomes hiragana, so メモ is
/// found by めも, which is what a Japanese input method shows before it
/// converts. The hyphen that keeps a word on one line, which macOS writes Wi‑Fi
/// with, becomes the one people type.
pub fn key(text: &str) -> String {
    text.nfkc().map(typed).collect()
}

fn typed(c: char) -> char {
    match c {
        // NFKC makes this of U+2011, the hyphen that does not break.
        '\u{2010}' => '-',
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

/// The items of `lists` that `query` finds, in one order, best first, given how
/// much each was used lately (`weight`, 0 for an item never opened).
///
/// The query is split into words at whitespace, and an item has to match
/// every word. Symbols such as `!`, `^` and `\` are letters like any other,
/// and case does not matter. Items come by their [`Rank`], then by how well they
/// match, plus a little for use; then one with a name typed in full, then those
/// of an earlier list first, then shortest name shown first, then shortest of the
/// names that matched, then by name, then in the order they were given. One of a
/// lower rank that a name finds comes with the first ones while it was used
/// lately ([`FREQUENT`]).
///
/// With no words, every item comes, whatever its rank: the ones used lately
/// first, most used first, then the rest by name.
pub fn search<'a, T, L>(
    lists: impl IntoIterator<Item = L>,
    query: &str,
    weight: impl Fn(&T) -> f64,
) -> Vec<&'a T>
where
    T: Searchable + 'a,
    L: IntoIterator<Item = &'a T>,
{
    let Some(mut words) = Words::new(query) else {
        return everything(lists.into_iter().flatten(), weight);
    };
    let mut hits: Vec<(Tier, u64, Best, usize, &T)> = Vec::new();
    for (list, items) in lists.into_iter().enumerate() {
        for item in items {
            let weight = weight(item);
            if let Some((tier, best)) = words.find(item, weight >= FREQUENT) {
                let points = u64::from(best.score) * STEPS + added(weight);
                hits.push((tier, points, best, list, item));
            }
        }
    }
    hits.sort_by_cached_key(|(tier, points, best, list, item)| {
        (
            *tier,
            Reverse((*points, best.in_full)),
            *list,
            item.name().chars().count(),
            Reverse(best.length),
            NameOrder::of(*item),
        )
    });
    hits.into_iter().map(|(_, _, _, _, item)| item).collect()
}

/// How the name of an item that matches best does: the shortest of them when
/// several match as well. None does when only the words of the item match.
#[derive(Default, PartialEq, Eq, PartialOrd, Ord)]
struct Best {
    score: u32,
    /// Whether the whole name was typed, which adds nothing to the score.
    in_full: bool,
    length: Reverse<usize>,
}

/// Whether `query` has no words to find, as when nothing is typed: then
/// [`search`] lists every item.
pub fn is_blank(query: &str) -> bool {
    Words::new(query).is_none()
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

/// The words of a query, each to be found on its own: by its letters in order,
/// not necessarily next to each other, or as it is.
struct Words {
    /// All that was typed, in lower case.
    typed: String,
    letters: Pattern,
    /// Each word, in lower case. The matcher has a way to find one as it is, but
    /// it misses one that ends a name with other than ASCII letters.
    whole: Vec<Vec<char>>,
    matcher: Matcher,
    buf: Vec<char>,
}

impl Words {
    /// The words of `query`, or nothing when it has none.
    fn new(query: &str) -> Option<Words> {
        let query = key(query);
        let letters = pattern(&query);
        if letters.atoms.is_empty() {
            return None;
        }
        Some(Words {
            typed: query.trim().to_lowercase(),
            letters,
            whole: query.split_whitespace().map(letters_of).collect(),
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::new(),
        })
    }

    /// Where `item` comes and how well it matches, if it does. `used` says
    /// whether it was used lately.
    fn find(&mut self, item: &impl Searchable, used: bool) -> Option<(Tier, Best)> {
        let (as_it_is, tier, by_word) = match item.rank() {
            Rank::First => (false, Tier::First, Tier::ByWord),
            Rank::AsTyped => (true, Tier::First, Tier::ByWord),
            Rank::Inside => (true, Tier::Inside, Tier::ByWord),
            Rank::FarInside => (true, Tier::FarInside, Tier::FarByWord),
        };
        let best = item
            .keys()
            .iter()
            .filter(|key| !as_it_is || self.whole.iter().all(|word| contains(key, word)))
            .filter_map(|key| {
                let letters = Utf32Str::new(key, &mut self.buf);
                Some(Best {
                    score: self.letters.score(letters, &mut self.matcher)?,
                    in_full: key.to_lowercase() == self.typed,
                    // Many names in one, whose length says nothing.
                    length: Reverse(match item.rank() {
                        Rank::AsTyped => 0,
                        _ => key.chars().count(),
                    }),
                })
            })
            .max();
        if let Some(best) = best {
            return Some((if used { Tier::First } else { tier }, best));
        }
        self.found_by_words(item)
            .then(|| (by_word, Best::default()))
    }

    /// Whether each word is in a name of `item` or starts one of its words. No
    /// score tells such items apart: they come by use and by name.
    fn found_by_words(&self, item: &impl Searchable) -> bool {
        !item.words().is_empty()
            && self.whole.iter().all(|word| {
                item.words().iter().any(|text| starts_with(text, word))
                    || item.keys().iter().any(|key| contains(key, word))
            })
    }
}

/// The letters of `word`, a key, as [`contains`] and [`starts_with`] take them.
pub fn letters_of(word: &str) -> Vec<char> {
    word.chars().map(to_lower_case).collect()
}

/// Whether `word` is somewhere in `text`, a key, letter by letter.
pub fn contains(text: &str, word: &[char]) -> bool {
    text.char_indices()
        .any(|(start, _)| starts_with(&text[start..], word))
}

/// Whether `text`, a key, starts with `word`. Case does not matter, and an accent
/// matters only when it was typed, as for the matcher.
pub fn starts_with(text: &str, word: &[char]) -> bool {
    let mut letters = text.chars().map(to_lower_case);
    word.iter().all(|&typed| {
        letters
            .next()
            .is_some_and(|letter| letter == typed || normalize(letter) == typed)
    })
}

/// The words of `query`, a key, each to be found by its letters.
///
/// They are split here and not by `Pattern::new`, which splits at spaces
/// alone and takes a backslash before one to join two words.
fn pattern(query: &str) -> Pattern {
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
        words: Vec<String>,
        rank: Rank,
    }

    impl Searchable for Item {
        fn name(&self) -> &str {
            &self.name
        }
        fn keys(&self) -> &[String] {
            &self.keys
        }
        fn words(&self) -> &[String] {
            &self.words
        }
        fn rank(&self) -> Rank {
            self.rank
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
            words: Vec::new(),
            rank: Rank::First,
        }
    }

    /// The same, of a rank, and found by `words` too.
    fn ranked(rank: Rank, name: &str, words: &[&str]) -> Item {
        Item {
            words: words.iter().copied().map(key).collect(),
            rank,
            ..item(name, &[])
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
        search([items], query, weight)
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
    fn puts_a_name_typed_in_full_before_those_of_an_earlier_list() {
        let panes = [item("ログイン項目と機能拡張", &["Login Items"])];
        let commands = [item("ログの書き出し", &["ログ", "Log"])];
        for query in ["ログ", "log"] {
            assert_eq!(
                listed(&[&panes, &commands], query)[0],
                "ログの書き出し",
                "{query}"
            );
        }
        // What is inside a pane stays below, even so.
        let panes = [ranked(Rank::Inside, "ログ", &[])];
        assert_eq!(
            listed(&[&panes, &commands], "ログ"),
            ["ログの書き出し", "ログ"]
        );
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
    fn orders_the_items_of_several_lists_as_one() {
        let first = [item("Sol", &[]), item("Xb", &[])];
        let second = [item("Slack", &[]), item("Ab", &[])];
        assert_eq!(listed(&[&first, &second], "sl"), ["Slack", "Sol"]);
    }

    /// The names of what `query` finds in `lists`.
    fn listed(lists: &[&[Item]], query: &str) -> Vec<String> {
        search(lists.iter().copied(), query, |_| 0.0)
            .into_iter()
            .map(|item| item.name.clone())
            .collect()
    }

    #[test]
    fn puts_an_earlier_list_first_where_items_match_as_well() {
        let apps = [item("Slack", &[]), item("Safari", &[])];
        let panes = [item("共有", &["Sharing"]), item("Siri", &[])];
        // Each starts with s, and the panes have the shorter names.
        assert_eq!(
            listed(&[&apps, &panes], "s"),
            ["Slack", "Safari", "共有", "Siri"]
        );
        // One that matches better still comes first.
        assert_eq!(listed(&[&apps, &panes], "si")[0], "Siri");
    }

    #[test]
    fn finds_a_name_with_a_hyphen_that_does_not_break() {
        let items = vec![item("Wi\u{2011}Fi", &[])];
        for query in ["wi-fi", "wifi", "Wi\u{2011}Fi", "Wi\u{2010}Fi"] {
            assert_eq!(names(&items, query), ["Wi\u{2011}Fi"], "{query}");
        }
    }

    #[test]
    fn finds_what_is_inside_by_a_word_wherever_it_is_in_the_name() {
        for name in [
            "Bluetooth共有",
            "共有プリンタ",
            "画面共有の設定",
            "共有",
            "Night Shiftのオプション",
            "ダークノイズ",
            "Use 802.1X",
            "Wi‑Fi",
            "Café",
        ] {
            for rank in [Rank::First, Rank::Inside, Rank::FarInside] {
                let items = [ranked(rank, name, &[])];
                let letters: Vec<char> = name.chars().collect();
                for start in 0..letters.len() {
                    for end in start + 1..=letters.len() {
                        let part: String = letters[start..end].iter().collect();
                        if part.trim().is_empty() {
                            continue;
                        }
                        for query in [part.to_lowercase(), part.to_uppercase(), key(&part)] {
                            assert_eq!(names(&items, &query), [name], "{query} {rank:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn finds_accents_by_plain_letters_and_not_the_other_way() {
        for rank in [Rank::First, Rank::Inside] {
            let items = [ranked(rank, "Café", &[]), ranked(rank, "Cafe", &[])];
            assert_eq!(names(&items, "cafe").len(), 2, "{rank:?}");
            assert_eq!(names(&items, "CAFÉ"), ["Café"], "{rank:?}");
        }
    }

    #[test]
    fn puts_what_is_inside_after_the_first_ones_however_well_it_matches() {
        let items = vec![
            ranked(Rank::FarInside, "ズーム機能", &[]),
            ranked(Rank::Inside, "ズーム", &[]),
            ranked(Rank::Inside, "拡大", &["ズーム"]),
            ranked(Rank::FarInside, "虫眼鏡", &["ズーム"]),
            item("ズの字とームの字", &[]),
        ];
        assert_eq!(
            names(&items, "ズーム"),
            ["ズの字とームの字", "ズーム", "ズーム機能", "拡大", "虫眼鏡"]
        );
    }

    #[test]
    fn puts_what_is_found_as_typed_with_the_first_ones() {
        let items = [
            item("Night Owl", &[]),
            ranked(Rank::Inside, "Right Click", &[]),
            ranked(Rank::AsTyped, "Right Half", &[]),
        ];
        assert_eq!(names(&items, "right"), ["Right Half", "Right Click"]);
        // Its letters are in it, but not as a word.
        assert_eq!(names(&items, "ight owl"), ["Night Owl"]);
        assert!(names(&items, "rgt").is_empty());
        assert_eq!(names(&items, "half right"), ["Right Half"]);
    }

    #[test]
    fn finds_what_is_inside_only_by_words_as_they_were_typed() {
        for rank in [Rank::Inside, Rank::FarInside] {
            let items = vec![ranked(rank, "Night Shift", &[])];
            for query in ["night", "SHIFT", "ight", "shift night"] {
                assert_eq!(names(&items, query), ["Night Shift"], "{query}");
            }
            for query in ["nsh", "nights", "night x"] {
                assert!(names(&items, query).is_empty(), "{query}");
            }
        }
    }

    #[test]
    fn finds_an_item_by_the_start_of_one_of_its_words() {
        for rank in [Rank::First, Rank::Inside, Rank::FarInside] {
            let items = vec![ranked(rank, "ウォレットとApple Pay", &["クレカ", "card"])];
            // The last has a word in the name and one among the words.
            for query in ["クレ", "くれか", "Card", "apple クレ"] {
                assert_eq!(names(&items, query).len(), 1, "{query}");
            }
            for query in ["レカ", "ard", "クレカx"] {
                assert!(names(&items, query).is_empty(), "{query}");
            }
        }
    }

    #[test]
    fn puts_what_a_word_finds_after_what_a_name_finds() {
        let items = vec![
            ranked(Rank::First, "ディスプレイ", &["明るさ"]),
            ranked(Rank::Inside, "画面の明るさを自動で調節", &[]),
        ];
        assert_eq!(
            names(&items, "明るさ"),
            ["画面の明るさを自動で調節", "ディスプレイ"]
        );
    }

    #[test]
    fn lists_what_is_inside_with_the_first_ones_while_its_name_finds_it_and_it_was_used_lately() {
        let items = vec![
            item("Nightly", &[]),
            ranked(Rank::Inside, "Night Shift", &["blue"]),
            item("Blurb", &[]),
            ranked(Rank::Inside, "Bluer", &[]),
        ];
        let lately = [("Night Shift", FREQUENT)];
        assert_eq!(names(&items, "night"), ["Nightly", "Night Shift"]);
        assert_eq!(used(&items, "night", &lately), ["Night Shift", "Nightly"]);
        // A word of it does not lift it, but use still orders those a word finds.
        assert_eq!(
            used(&items, "blu", &lately),
            ["Blurb", "Bluer", "Night Shift"]
        );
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
