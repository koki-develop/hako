//! Splits what was typed into the parts a calculation is made of. Text with
//! anything else in it is no calculation: that is what keeps the names of apps
//! from being read as one.

use unicode_normalization::UnicodeNormalization;

use super::units::{Dimension, UNITS, Unit};

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    /// Digits, without the commas they were typed with.
    Number(String),
    /// A number not typed to its end: "1,2" of 1,234.
    NumberBegun,
    /// One of + - * / ^ ( ), or x for a × or an x, which people also write between the
    /// sides of something.
    Symbol(char),
    Root,
    Percent,
    /// 半, of the unit before it or after it: 1時間半, 半日.
    Half,
    /// A unit, and what it was typed as.
    Unit(&'static Unit, String),
    Word(Word),
    /// The last word, which only begins one that is known.
    WordBegun(String),
}

/// The words between numbers and units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Word {
    /// Before the unit to convert to.
    To,
    Of,
    Off,
    /// "何", before that unit: 10インチは何センチ.
    What,
}

/// As they are in what was typed once its hiragana is katakana.
const WORDS: &[(&str, Word)] = &[
    ("to", Word::To),
    ("in", Word::To),
    ("as", Word::To),
    ("->", Word::To),
    ("→", Word::To),
    ("ヲ", Word::To),
    ("ハ", Word::To),
    ("ッテ", Word::To),
    ("of", Word::Of),
    ("ノ", Word::Of),
    ("off", Word::Off),
    ("オフ", Word::Off),
    ("引キ", Word::Off),
    ("引", Word::Off),
    ("ヒキ", Word::Off),
    ("ビキ", Word::Off),
    ("割引キ", Word::Off),
    ("割引", Word::Off),
    ("何", Word::What),
    ("ナン", Word::What),
];

/// The digits a number may have.
const LONGEST: usize = 40;

/// The words that `typed` begins, and is not all of.
pub fn words_begun(typed: &str) -> impl Iterator<Item = Word> {
    WORDS
        .iter()
        .filter(move |(name, _)| begins_any(typed, std::iter::once(*name)))
        .map(|(_, word)| *word)
}

/// The units that `typed` begins a name of, and is not all of it.
pub fn units_begun(typed: &str) -> impl Iterator<Item = &'static Unit> {
    UNITS
        .iter()
        .filter(move |unit| begins_any(typed, unit.names.iter().copied()))
}

fn begins_any<'a>(typed: &str, mut names: impl Iterator<Item = &'a str>) -> bool {
    let typed = typed.to_lowercase();
    names.any(|name| name.len() > typed.len() && name.to_lowercase().starts_with(&typed))
}

/// What was typed, with one way to write what has several: full-width letters,
/// the signs a Japanese input method makes of the keys of a calculation, and the
/// quotes of 5′10″. What asks at the end says nothing.
pub fn tidied(text: &str) -> String {
    let mut marked = String::with_capacity(text.len());
    let mut before = None;
    for c in text.trim().chars() {
        match c {
            // NFKC would make 32 of 3², and 10-3 of 10⁻³.
            '⁰' | '¹' | '²' | '³' | '⁴'..='⁹' | '⁺' | '⁻' if before.is_some_and(has_power) =>
            {
                marked.push('^');
                marked.push(c);
            }
            '’' | '′' => marked.push('\''),
            '”' | '″' => marked.push('"'),
            _ => marked.push(c),
        }
        before = Some(c);
    }
    let marked = marked.replace("''", "\"");
    let letters: Vec<char> = marked.nfkc().collect();
    let is_digit = |i: usize| letters.get(i).is_some_and(char::is_ascii_digit);
    let tidied: String = letters
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let in_number = i > 0 && is_digit(i - 1) && (is_digit(i + 1) || i + 1 == letters.len());
            match c {
                '。' if in_number => '.',
                '、' if in_number => ',',
                c => *c,
            }
        })
        .collect();
    let asked = tidied.strip_prefix('=').unwrap_or(&tidied);
    let asked = asked.trim_end_matches(['?', '=']).trim();
    let politely = ["ですか", "です", "で"];
    let asked = politely
        .iter()
        .find_map(|end| asked.strip_suffix(end))
        .unwrap_or(asked);
    degrees_first(asked)
}

/// Whether a small digit after `c` is a power, or a part of a unit, as in cm².
fn has_power(c: char) -> bool {
    matches!(c, '0'..='9' | '０'..='９' | ')' | '）' | 'a'..='z' | 'A'..='Z' | 'ａ'..='ｚ' | 'Ａ'..='Ｚ')
}

/// "華氏100度" as "100°F", as every other unit comes after its number.
fn degrees_first(text: &str) -> String {
    for (scale, unit) in [("華氏", "°F"), ("摂氏", "°C")] {
        let after = text.strip_prefix(scale);
        if let Some((number, rest)) = after.and_then(|after| after.split_once('度')) {
            return format!("{number}{unit}{rest}");
        }
    }
    text.to_owned()
}

/// The parts of `text`, which is [`tidied`], or nothing where one is not known.
/// The last one may be only begun.
pub fn tokens(text: &str) -> Option<Vec<Token>> {
    // Hiragana as katakana, which the names of units are in. Each is as many
    // bytes as the other, so a place in one is the same place in the other.
    let kana: String = text.chars().map(katakana).collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    loop {
        at += text[at..].len() - text[at..].trim_start().len();
        if at == text.len() {
            return Some(tokens);
        }
        let (token, length) = next(&text[at..], &kana[at..], &tokens)?;
        tokens.push(token);
        at += length;
    }
}

fn katakana(c: char) -> char {
    match c {
        'ぁ'..='ゖ' => char::from_u32(u32::from(c) + 0x60).unwrap_or(c),
        _ => c,
    }
}

/// The part `text` starts with and how many bytes of it that is, after `before`.
/// `kana` is the same text in katakana.
fn next(text: &str, kana: &str, before: &[Token]) -> Option<(Token, usize)> {
    let first = text.chars().next()?;
    if first.is_ascii_digit() || first == '.' {
        return number(text);
    }
    if text.starts_with("**") {
        return Some((Token::Symbol('^'), 2));
    }
    if text.starts_with("->") {
        return Some((Token::Word(Word::To), 2));
    }
    let symbol = match first {
        '+' | '-' | '*' | '/' | '^' | '(' | ')' => Some(first),
        '×' | '✕' => Some('x'),
        '÷' | '・' => Some('/'),
        '−' | '–' | 'ー' => Some('-'),
        'x' | 'X' if is_times(text, before) => Some('x'),
        _ => None,
    };
    if let Some(symbol) = symbol {
        return Some((Token::Symbol(symbol), first.len_utf8()));
    }
    match first {
        '%' => return Some((Token::Percent, 1)),
        '半' => return Some((Token::Half, first.len_utf8())),
        '√' => return Some((Token::Root, first.len_utf8())),
        _ => {}
    }
    let word = WORDS
        .iter()
        .find(|(name, _)| starts_with(kana, name, false))
        .map(|(name, word)| (Token::Word(*word), name.len()));
    // "in" is inches after a number, and as what to convert to.
    let unit_goes_first = matches!(
        before.last(),
        Some(Token::Number(_) | Token::Word(Word::To | Word::What))
    );
    if (unit_goes_first || word.is_none())
        && let Some(found) = unit(kana, before)
    {
        return Some(found);
    }
    if word.is_some() {
        return word;
    }
    let root = "sqrt";
    if starts_with(text, root, false) {
        return Some((Token::Root, root.len()));
    }
    // "square f" is on its way to one name.
    let begun = if units_begun(kana).next().is_some() {
        kana
    } else {
        letters(kana)
    };
    let is_last = begun.len() == kana.len();
    (is_last && !begun.is_empty() && !before.is_empty())
        .then(|| (Token::WordBegun(begun.to_owned()), begun.len()))
}

/// Whether the x that `text` starts with is a multiplication: 1920x1080.
fn is_times(text: &str, before: &[Token]) -> bool {
    let after = text[1..].trim_start();
    let follows = match before.last() {
        // The one of 0x10 is not.
        Some(Token::Number(number)) => number != "0",
        Some(Token::Unit(..) | Token::Symbol(')')) => true,
        _ => false,
    };
    follows && (after.is_empty() || after.starts_with(|c: char| c.is_ascii_digit() || c == '('))
}

/// The unit `kana` starts with, by the longest of the names that fit.
fn unit(kana: &str, before: &[Token]) -> Option<(Token, usize)> {
    let longest = |exact: bool| {
        let mut longest: Option<(&'static Unit, &'static str)> = None;
        for unit in UNITS {
            for name in unit.names {
                let fits = (exact || name.len() > 1 || matches!(*name, "C" | "F"))
                    && starts_with(kana, name, exact);
                if fits && longest.is_none_or(|(_, longest)| name.len() > longest.len()) {
                    longest = Some((unit, name));
                }
            }
        }
        longest
    };
    // Mb is a megabit and MB a megabyte, but mb is a megabyte too.
    let (mut unit, name) = longest(true).or_else(|| longest(false))?;
    let typed = &kana[..name.len()];
    // "キロメ" is on its way to キロメートル, though キロ is a name as well. So is the
    // "m/" of "to m/" to m/s, but "10 m/" may go on to another number.
    let is_target = before.contains(&Token::Word(Word::To));
    let word = if is_target { kana } else { letters(kana) };
    if word.len() > typed.len()
        && word.len() == kana.len()
        && (is_target || !word.is_ascii())
        && units_begun(word).next().is_some()
    {
        return Some((Token::WordBegun(word.to_owned()), word.len()));
    }
    // The m of 1h 30m.
    if typed == "m"
        && let [.., Token::Unit(hours, _), Token::Number(_)] = before
        && hours.dimension == Dimension::TIME
    {
        unit = Unit::shown_as("分");
    }
    // The に of "10センチをインチに" says nothing more.
    let rest = &kana[typed.len()..];
    let length = if is_target && matches!(rest.trim(), "ニ" | "デ") {
        kana.len()
    } else {
        typed.len()
    };
    Some((Token::Unit(unit, typed.to_owned()), length))
}

/// Whether `text` starts with `name` as a whole word, in either case unless
/// `exact`. A digit may come right after a letter, as in 5ft10in, and so may the
/// x of 10cmx20cm. The 2 of 5ft2in begins the next number, though ft2 is a unit.
fn starts_with(text: &str, name: &str, exact: bool) -> bool {
    let Some((found, rest)) = text.split_at_checked(name.len()) else {
        return false;
    };
    if !(found == name || !exact && found.eq_ignore_ascii_case(name)) {
        return false;
    }
    let mut after = rest.chars();
    let next = after.next();
    let is_times =
        matches!(next, Some('x' | 'X')) && after.next().is_none_or(|c| c.is_ascii_digit());
    let ends_in_digit = name.len() > 1 && name.ends_with(|c: char| c.is_ascii_digit());
    if ends_in_digit && !is_times && next.is_some_and(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    let goes_on = |is: fn(&char) -> bool| {
        name.chars().next_back().is_some_and(|c| is(&c)) && next.is_some_and(|c| is(&c))
    };
    is_times || !(goes_on(char::is_ascii_alphabetic) || goes_on(char::is_ascii_digit))
}

/// The letters `text` starts with.
fn letters(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_alphabetic() && c != 'ー');
    &text[..end.unwrap_or(text.len())]
}

/// The number `text` starts with, nothing if it is written as none is: 090, as in
/// a telephone number, 1.2.3 and 12,34.
fn number(text: &str) -> Option<(Token, usize)> {
    let digits = |at: usize| {
        let rest = &text[at..];
        rest.find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len())
    };
    let is_next = |at: usize, c: char| text[at..].starts_with(c);
    let is_end = |at: usize| at == text.len();

    let first = digits(0);
    if first > 1 && is_next(0, '0') {
        return None;
    }
    let mut end = first;
    while is_next(end, ',') {
        let group = digits(end + 1);
        let next = end + 1 + group;
        if !(1..=3).contains(&first) || group > 3 {
            return None;
        }
        if group < 3 {
            return is_end(next).then_some((Token::NumberBegun, next));
        }
        end = next;
    }
    let mut length = end;
    if is_next(end, '.') {
        let fraction = digits(end + 1);
        length = end + 1 + fraction;
        match fraction {
            0 if !is_end(length) => return None,
            0 if end == 0 => return Some((Token::NumberBegun, length)),
            0 => {}
            _ if is_next(length, '.') => return None,
            _ => end = length,
        }
    }
    let mut number = text[..end].replace(',', "");
    if number.starts_with('.') {
        number.insert(0, '0');
    }
    (number.len() <= LONGEST).then_some((Token::Number(number), length))
}
