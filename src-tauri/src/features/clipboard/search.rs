//! Finding text in what was copied, and what a row of the list shows of it.
//! Pure, no Tauri types.
//!
//! A text is found by the words that stand in it, letter after letter. The
//! launcher's matching (`crate::support::search`), which takes letters with others
//! between them, finds nearly every long text by nearly every word.

use std::ops::Range;

use serde::Serialize;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::support::search::key;

/// The most of a text a row shows, in characters: more than fits in one.
const LINE_CHARS: usize = 200;

/// How far into its line the end of what was found can be for the row to start
/// where the line does, in characters. Beyond it the row starts this many before
/// what was found, or what was found could be out of sight.
const SEEN: usize = 16;
const BEFORE: usize = 6;

/// Puts a text, or what was typed, in the form both are compared in: as the
/// launcher does, and with no case and no accents on Latin letters.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for (_, letter) in letters(text) {
        push_folded(letter, &mut folded);
    }
    folded
}

/// Folds one of the [`letters`] of a text.
fn push_folded(letter: &str, folded: &mut String) {
    if letter.is_ascii() {
        folded.extend(letter.chars().map(|c| c.to_ascii_lowercase()));
        return;
    }
    if is_folded(letter) {
        folded.push_str(letter);
        return;
    }
    push_folded_slowly(letter, folded);
}

/// Whether a letter is one of those most of a Japanese text is made of that fold
/// to themselves. Told apart, three months of texts are ready for a search before
/// someone has typed.
fn is_folded(letter: &str) -> bool {
    let mut chars = letter.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some('ぁ'..='ん' | '一'..='\u{9fff}' | '、'..='。'), None)
    )
}

fn push_folded_slowly(letter: &str, folded: &mut String) {
    for c in key(letter).chars().flat_map(char::to_lowercase) {
        let mut parts = std::iter::once(c).nfd();
        match parts.next() {
            Some(plain) if plain.is_ascii_alphabetic() => folded.push(plain),
            // An accent that came apart from its letter.
            _ if folded.ends_with(|last: char| last.is_ascii_alphabetic())
                && is_combining_mark(c) => {}
            _ => folded.push(c),
        }
    }
}

/// A text letter by letter, each with where it starts: a character with the
/// marks that join it. Folding a text is folding each of them, so that what is
/// found in the folded text can be told in the text as it was copied.
fn letters(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let start = text.len() - rest.len();
        let mut chars = rest.char_indices();
        chars.next()?;
        let end = chars
            .find(|&(_, c)| !joins_the_letter_before(c))
            .map_or(rest.len(), |(end, _)| end);
        let letter = &rest[..end];
        rest = &rest[end..];
        Some((start, letter))
    })
}

fn joins_the_letter_before(c: char) -> bool {
    match c {
        // The voiced marks of half-width katakana, and the vowels and the last
        // consonants of Korean written apart.
        '\u{ff9e}' | '\u{ff9f}' | '\u{1160}'..='\u{11ff}' => true,
        _ => !c.is_ascii() && is_combining_mark(c),
    }
}

/// The words of what was typed. A text has to have each of them.
pub struct Words(Vec<String>);

/// A part of a text, counted in UTF-16 units, as the page counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Mark {
    pub start: usize,
    pub end: usize,
}

impl Words {
    pub fn new(query: &str) -> Words {
        Words(
            fold(query)
                .split_whitespace()
                .map(ToOwned::to_owned)
                .collect(),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether a text has all the words. `folded` is the text made with
    /// [`fold`].
    pub fn are_in(&self, folded: &str) -> bool {
        self.0.iter().all(|word| folded.contains(word.as_str()))
    }

    /// How many of the words a text, made with [`fold`], has.
    pub fn how_many_are_in(&self, folded: &str) -> usize {
        let is_in = |word: &&String| folded.contains(word.as_str());
        self.0.iter().filter(is_in).count()
    }

    /// Where the words are in a text, in order and apart from each other.
    pub fn marks(&self, text: &str) -> Vec<Mark> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut folded = String::with_capacity(text.len());
        // Where each letter ends, in the folded text and in the text.
        let mut ends = Vec::new();
        let mut units = 0;
        for (_, letter) in letters(text) {
            push_folded(letter, &mut folded);
            units += letter.encode_utf16().count();
            ends.push((folded.len(), units));
        }
        let mut marks: Vec<Mark> = self
            .0
            .iter()
            .flat_map(|word| places(&folded, word))
            .map(|place| {
                let first = ends.partition_point(|&(end, _)| end <= place.start);
                let last = ends.partition_point(|&(end, _)| end < place.end);
                Mark {
                    start: first.checked_sub(1).map_or(0, |before| ends[before].1),
                    end: ends[last].1,
                }
            })
            .collect();
        marks.sort_unstable_by_key(|mark| mark.start);
        marks.dedup_by(|next, mark| {
            let joined = next.start <= mark.end;
            if joined {
                mark.end = mark.end.max(next.end);
            }
            joined
        });
        marks
    }

    /// The line of a text that the list shows: the first with something in it,
    /// or the one with the first of the words found. `folded` is the text made
    /// with [`fold`].
    pub fn line(&self, text: &str, folded: &str) -> String {
        let first = self
            .0
            .iter()
            .filter_map(|word| folded.find(word.as_str()).map(|at| at..at + word.len()))
            .min_by_key(|place| place.start);
        let Some(place) = first else {
            let line = text.lines().find(|line| !line.trim().is_empty());
            return cut(line.unwrap_or_default().trim());
        };
        // Folding keeps the ends of lines.
        let before = &folded[..place.start];
        let number = before.matches('\n').count();
        let start = before.rfind('\n').map_or(0, |end| end + 1);
        let line = text.lines().nth(number).unwrap_or_default();
        line_from(line, place.start - start..place.end - start)
    }
}

/// Every place a word is at in a folded text, also where two overlap.
fn places(folded: &str, word: &str) -> impl Iterator<Item = Range<usize>> {
    let step = word.chars().next().map_or(1, char::len_utf8);
    let mut from = 0;
    std::iter::from_fn(move || {
        let start = from + folded[from..].find(word)?;
        from = start + step;
        Some(start..start + word.len())
    })
}

/// The line as a row shows it, given where in it, folded, something was found.
fn line_from(line: &str, place: Range<usize>) -> String {
    let blank = line.len() - line.trim_start().len();
    let mut folded = String::new();
    let mut found = None;
    let mut end = line.len();
    for (start, letter) in letters(line) {
        push_folded(letter, &mut folded);
        if found.is_none() && folded.len() > place.start {
            found = Some(start);
        }
        if folded.len() >= place.end {
            end = start + letter.len();
            break;
        }
    }
    let found = found.unwrap_or(blank);
    let line_start = &line[blank..];
    if line[blank..end].chars().count() <= SEEN {
        return cut(line_start);
    }
    let start = line[blank..found]
        .char_indices()
        .rev()
        .nth(BEFORE - 1)
        .map_or(0, |(start, _)| start);
    if start == 0 {
        return cut(line_start);
    }
    cut(&format!("…{}", &line_start[start..]))
}

fn cut(line: &str) -> String {
    line.chars().take(LINE_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finds(query: &str, text: &str) -> bool {
        Words::new(query).are_in(&fold(text))
    }

    /// The parts of the text that are marked.
    fn marked(query: &str, text: &str) -> Vec<String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        Words::new(query)
            .marks(text)
            .into_iter()
            .map(|mark| String::from_utf16(&units[mark.start..mark.end]).expect("whole letters"))
            .collect()
    }

    fn line(query: &str, text: &str) -> String {
        Words::new(query).line(text, &fold(text))
    }

    #[test]
    fn finds_a_text_however_its_letters_are_written() {
        for (query, text) in [
            ("めも", "会議のメモ"),
            ("ＡＰＩ", "the api of Hako"),
            ("api", "ＡＰＩ の仕様"),
            ("ｶﾞｲﾄﾞ", "ガイド"),
            ("ガイド", "カ\u{3099}イト\u{3099}"),
            ("cafe", "Café"),
            ("CAFÉ", "cafe\u{301}"),
            ("株", "㈱はこ"),
        ] {
            assert!(finds(query, text), "{query} in {text}");
        }
    }

    #[test]
    fn takes_as_folded_only_letters_that_fold_to_themselves() {
        let letters = ('\u{80}'..=char::MAX).map(String::from);
        for letter in letters.filter(|letter| is_folded(letter)) {
            let mut folded = String::new();
            push_folded_slowly(&letter, &mut folded);
            assert_eq!(folded, letter);
        }
        assert!(!is_folded("か\u{3099}"));
    }

    #[test]
    fn tells_a_voiced_kana_from_a_plain_one() {
        assert!(!finds("か", "がいど"));
        assert!(!finds("か", "か\u{3099}いと\u{3099}"));
        assert!(!finds("は", "パン"));
    }

    #[test]
    fn finds_only_letters_that_stand_together() {
        assert!(finds("lac", "Slack"));
        assert!(!finds("slk", "Slack"));
    }

    #[test]
    fn finds_a_text_that_has_every_word() {
        assert!(finds("見積 24", "数量は 24 です。見積を送ります"));
        assert!(finds("見積　24", "数量は 24 です。見積を送ります"));
        assert!(!finds("見積 25", "数量は 24 です。見積を送ります"));
    }

    #[test]
    fn has_no_words_when_only_spaces_are_typed() {
        for query in ["", " ", "\u{3000} \t"] {
            assert!(Words::new(query).is_empty(), "{query:?}");
        }
        assert!(finds(" ", "anything"));
    }

    #[test]
    fn marks_what_was_found_in_the_letters_as_they_were_copied() {
        assert_eq!(marked("api", "the API and ＡＰＩ"), ["API", "ＡＰＩ"]);
        assert_eq!(
            marked("がいど", "😀ｶﾞｲﾄﾞ と カ\u{3099}イト\u{3099}"),
            ["ｶﾞｲﾄﾞ", "カ\u{3099}イト\u{3099}"]
        );
        assert_eq!(marked("cafe", "👨‍👩‍👧 cafe\u{301}s"), ["cafe\u{301}"]);
        // One letter that reads as three is marked whole.
        assert_eq!(marked("株", "😀㈱はこ"), ["㈱"]);
        assert_eq!(marked("はこ", "㈱はこ"), ["はこ"]);
    }

    #[test]
    fn marks_each_place_once() {
        assert_eq!(marked("abc bcd", "abcd"), ["abcd"]);
        assert_eq!(marked("aa", "aaaa"), ["aaaa"]);
        assert_eq!(marked("b a", "a b a"), ["a", "b", "a"]);
        assert_eq!(marked("", "abc"), [""; 0]);
    }

    #[test]
    fn shows_the_first_line_that_has_something_in_it() {
        assert_eq!(line("", "\n \u{3000}\r\n  二つ目\r\n三つ目"), "二つ目");
        assert_eq!(line("", " \n "), "");
        assert_eq!(line("", "一つ目"), "一つ目");
    }

    #[test]
    fn shows_the_line_with_what_was_found() {
        let text = "一つ目\r\n二つ目\r\n三つ目 ﾒﾓ\r\n四つ目 メモ";
        assert_eq!(line("めも", text), "三つ目 ﾒﾓ");
        // The first of the words that comes in the text.
        assert_eq!(line("四つ 二つ", text), "二つ目");
    }

    #[test]
    fn starts_the_line_a_little_before_what_was_found_far_into_it() {
        let text = format!("{}あいうえおかきくけこ見積です", "ー".repeat(500));
        assert_eq!(line("見積", &text), "…おかきくけこ見積です");
        // Near the start the line is as it is.
        assert_eq!(line("見積", "先ほどの見積です"), "先ほどの見積です");
        let text = format!("one\n12345678invoice{}", "x".repeat(500));
        assert!(line("invoice", &text).starts_with("12345678invoice"));
        // In a line that is not the first.
        let text = format!("one\ntwo\n{}1234567890invoice", "x".repeat(500));
        assert_eq!(line("invoice", &text), "…567890invoice");
    }

    #[test]
    fn cuts_a_long_line() {
        let long = "あ".repeat(1_000_000);
        assert_eq!(line("", &long).chars().count(), LINE_CHARS);
        assert_eq!(line("あ", &long).chars().count(), LINE_CHARS);
    }
}
