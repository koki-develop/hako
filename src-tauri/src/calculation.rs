//! Reads what is typed in the launcher as a calculation or a conversion of
//! units: 128*3, 10 inch to cm, 100平米は何坪. Pure, no Tauri types.
//!
//! Hako reads the text itself (`tokens.rs`, `expression.rs`) and only what it
//! understood goes to fend, a library that calculates (`fend.rs`), as fend
//! takes much that is no calculation for one, and does not take some of what
//! people type. Another library would change `fend.rs` and the words for it in
//! `units.rs`.

mod expression;
mod fend;
mod number;
mod tokens;
mod units;

use std::time::Duration;

use expression::{Calculation, Stop, parse};
use tokens::Token;
use units::{Dimension, UNITS, Unit};

/// How what was typed reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Not as a calculation, or as one that has no answer.
    Other,
    /// As one that may have an answer once more is typed: 128*
    Unfinished,
    Answer(Answer),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// With commas: 3,840
    pub shown: String,
    /// Without them, as other apps may not read them: 3840
    pub copied: String,
}

/// How long one calculation may take. The search it is part of is on the main
/// thread, which has everything else of Hako wait.
pub const LIMIT: Duration = Duration::from_millis(20);

/// The bytes of the longest text read.
const LONGEST: usize = 200;

/// The letters the longest answer has, for which there is room in its row.
const LONGEST_ANSWER: usize = 40;

/// How `typed` reads. While it goes on being typed, the answer is the one of what
/// can be calculated so far.
pub fn read(typed: &str, limit: Duration) -> Reading {
    let text = tokens::tidied(typed);
    let text = without_latin(&text);
    if text.is_empty() || text.len() > LONGEST || is_date(text) {
        return Reading::Other;
    }
    let Some(tokens) = tokens::tokens(text) else {
        return Reading::Other;
    };
    let starts_one = matches!(
        tokens.first(),
        Some(Token::Number(_) | Token::Root | Token::Symbol('(' | '-' | '+'))
    ) || matches!(&tokens[..], [Token::NumberBegun, ..] if text != ".");
    if !starts_one {
        return Reading::Other;
    }
    calculate(tokens, limit)
}

/// `text` without the letters a Japanese input method has not made kana of yet:
/// the s of "10いんちをs".
fn without_latin(text: &str) -> &str {
    let kept = text.trim_end_matches(|c: char| c.is_ascii_lowercase());
    let is_after_kana = kept
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_ascii() && c.is_alphabetic());
    let letters = text.len() - kept.len();
    if is_after_kana && (1..=2).contains(&letters) {
        kept
    } else {
        text
    }
}

/// Whether `text` is a day: 2026-12-23, 12/23/2026.
fn is_date(text: &str) -> bool {
    let text = text.replace(['ー', '−'], "-");
    let is_year = |number: u32| (1900..2100).contains(&number);
    let is_day = |a: u32, b: u32| a.min(b) >= 1 && a.min(b) <= 12 && a.max(b) <= 31;
    ['-', '/'].into_iter().any(|sign| {
        let parts: Vec<Option<u32>> = text.split(sign).map(|part| part.parse().ok()).collect();
        match parts[..] {
            [Some(a), Some(b), Some(c)] => is_year(a) && is_day(b, c) || is_year(c) && is_day(a, b),
            _ => false,
        }
    })
}

fn calculate(mut tokens: Vec<Token>, limit: Duration) -> Reading {
    finish_unit(&mut tokens);
    loop {
        let stop = match parse(&tokens) {
            Ok(calculation) => return answer(&calculation, limit),
            Err(Stop::Zero) => return Reading::Unfinished,
            Err(stop) => stop,
        };
        if stop == Stop::Units
            && let Some(calculation) = in_other_units(&tokens)
        {
            return answer(&calculation, limit);
        }
        if tokens.is_empty() {
            return Reading::Unfinished;
        }
        if !may_go_on(&tokens, stop) {
            return Reading::Other;
        }
        tokens.pop();
    }
}

/// Puts the only unit the last word can become in its place, so that "10 inc"
/// has the answer "10 in" had. A letter on its own says too little: the f of
/// "5 f" is more likely the one of ft than degrees, unless it is an F.
fn finish_unit(tokens: &mut Vec<Token>) {
    if let [.., before, Token::Unit(unit, typed)] = &tokens[..]
        && typed.len() == 1
        && !unit.names.contains(&typed.as_str())
        && !matches!(before, Token::Word(_))
    {
        let typed = typed.clone();
        tokens.pop();
        tokens.push(Token::WordBegun(typed));
    }
    let Some(Token::WordBegun(typed)) = tokens.last() else {
        return;
    };
    if typed.chars().count() < 2 {
        return;
    }
    let mut fitting = tokens::units_begun(typed)
        .map(|unit| ending_in(tokens, &[Token::Unit(unit, typed.clone())]))
        .filter(|finished| parse(finished).is_ok());
    if let (Some(finished), None) = (fitting.next(), fitting.next()) {
        drop(fitting);
        *tokens = finished;
    }
}

/// `tokens` with `ending` in the place of the last one.
fn ending_in(tokens: &[Token], ending: &[Token]) -> Vec<Token> {
    let before = tokens.len().saturating_sub(1);
    [&tokens[..before], ending].concat()
}

/// The calculation when キロ is kilometres rather than kilograms, and m minutes
/// where another time is.
fn in_other_units(tokens: &[Token]) -> Option<Calculation> {
    let has_time = tokens
        .iter()
        .any(|token| matches!(token, Token::Unit(unit, _) if unit.dimension == Dimension::TIME));
    let others: Vec<Token> = tokens
        .iter()
        .map(|token| match token {
            Token::Unit(_, typed) if typed == "キロ" => {
                Token::Unit(Unit::shown_as("km"), typed.clone())
            }
            Token::Unit(_, typed) if typed == "m" && has_time => {
                Token::Unit(Unit::shown_as("分"), typed.clone())
            }
            token => token.clone(),
        })
        .collect();
    (others != tokens).then(|| parse(&others).ok()).flatten()
}

/// Whether `tokens`, which `stop` kept from being read, may be read once their
/// last one is typed to its end or followed by another.
fn may_go_on(tokens: &[Token], stop: Stop) -> bool {
    let reads = |ending: &[Token]| parse(&ending_in(tokens, ending)).is_ok();
    let becomes_unit = |typed: &String| {
        tokens::units_begun(typed).any(|unit| reads(&[Token::Unit(unit, typed.clone())]))
    };
    let becomes_word = |typed: &String| tokens::begins_word(typed) && reads(&[]);
    match tokens.last() {
        Some(Token::Unit(_, typed) | Token::WordBegun(typed)) => {
            becomes_unit(typed) || becomes_word(typed)
        }
        Some(number @ Token::Number(_)) if stop != Stop::Size => {
            let followed_by = |next: Token| reads(&[number.clone(), next]);
            followed_by(Token::Percent)
                || UNITS
                    .iter()
                    .any(|unit| followed_by(Token::Unit(unit, String::new())))
        }
        Some(Token::Symbol(')') | Token::Percent | Token::Number(_)) | None => false,
        Some(Token::Symbol(_) | Token::NumberBegun | Token::Root | Token::Word(_)) => {
            stop == Stop::Order
        }
    }
}

fn answer(calculation: &Calculation, limit: Duration) -> Reading {
    let Some((question, unit)) = calculation.question() else {
        return Reading::Unfinished;
    };
    let number = fend::ask(&question, limit)
        .and_then(|(number, is_exact)| number::rounded(&number, is_exact));
    let Some(number) = number else {
        return Reading::Other;
    };
    let unit = unit.map_or(String::new(), |unit| format!(" {}", unit.shown));
    let copied = format!("{number}{unit}");
    if copied.chars().count() > LONGEST_ANSWER {
        return Reading::Other;
    }
    Reading::Answer(Answer {
        shown: format!("{}{unit}", number::grouped(&number)),
        copied,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Long enough for a busy computer to finish any calculation in.
    const LONG: Duration = Duration::from_secs(10);

    fn shown(typed: &str) -> String {
        match read(typed, LONG) {
            Reading::Answer(answer) => answer.shown,
            reading => panic!("{typed} reads as {reading:?}"),
        }
    }

    /// Checks what is shown for each of `cases`.
    fn check(cases: &[(&str, &str)]) {
        for (typed, answer) in cases {
            assert_eq!(shown(typed), *answer, "{typed}");
        }
    }

    fn check_all(typed: &[&str], reading: &Reading) {
        for typed in typed {
            assert_eq!(read(typed, LONG), *reading, "{typed}");
        }
    }

    #[test]
    fn calculates() {
        check(&[
            ("128*3+5", "389"),
            ("1,234*2", "2,468"),
            ("(1+2)*3", "9"),
            ("-5+3", "-2"),
            ("5000-1000-500", "3,500"),
            ("50/5/2", "5"),
            ("-2^2", "-4"),
            ("2^-3", "0.125"),
            ("2**10", "1,024"),
            ("128*.5", "64"),
            ("2(3+4)", "14"),
            ("√16", "4"),
            ("sqrt(2)*10", "14.14213562"),
            ("0.1+0.2", "0.3"),
            ("1/3", "0.3333333333"),
            ("1.05^10", "1.628894627"),
            ("1234567890.55+1", "1,234,567,891.55"),
            ("2^100", "1,267,650,600,228,229,401,496,703,205,376"),
            // The payment of a loan, and what a year of months adds up to.
            (
                "35000000*(0.0105/12)*(1+0.0105/12)^420/((1+0.0105/12)^420-1)",
                "99,617.66528",
            ),
        ]);
    }

    #[test]
    fn takes_percent_as_people_write_it() {
        check(&[
            ("100+10%", "110"),
            ("100-10%", "90"),
            ("20% of 80", "16"),
            ("20% off 80", "64"),
            ("80の20%", "16"),
            ("3980の30%オフ", "2,786"),
            ("3980の30%引き", "2,786"),
            ("20%オフ 5000", "4,000"),
            ("2000*20%off", "1,600"),
        ]);
    }

    #[test]
    fn copies_the_answer_without_commas() {
        assert_eq!(
            read("5 GB to MB", LONG),
            Reading::Answer(Answer {
                shown: "5,000 MB".to_owned(),
                copied: "5000 MB".to_owned(),
            })
        );
    }

    #[test]
    fn converts_units() {
        check(&[
            ("10 inch to cm", "25.4 cm"),
            ("30 cm in inches", "11.81102362 in"),
            ("30 cm in in", "11.81102362 in"),
            ("10 inch cm", "25.4 cm"),
            ("100平米は何坪", "30.25 坪"),
            ("10センチをインチに", "3.937007874 in"),
            ("10インチは何センチですか", "25.4 cm"),
            ("1時間30分を分に", "90 分"),
            ("72F to c", "22.22222222 °C"),
            ("華氏100度は摂氏何度", "37.77777778 °C"),
            ("36.5度は華氏何度", "97.7 °F"),
            ("(3+4) cm to in", "2.755905512 in"),
            ("5 1/2 inch to cm", "13.97 cm"),
            ("5'10 to cm", "177.8 cm"),
            ("5’10” to cm", "177.8 cm"),
            ("1 hour to m", "60 分"),
            ("5キロは何マイル", "3.106855961 mi"),
            ("5キロは何ポンド", "11.02311311 lb"),
        ]);
    }

    // A country's own units, which are read more often than converted from.
    #[test]
    fn converts_foreign_units_without_being_asked_to_what() {
        check(&[
            ("10 inch", "25.4 cm"),
            ("5 lb", "2.26796185 kg"),
            ("60 miles", "96.56064 km"),
            ("5 ft 10 in", "1.778 m"),
            ("5 ft 10", "1.778 m"),
            ("3坪", "9.917355372 m²"),
            ("10いんち", "25.4 cm"),
        ]);
    }

    #[test]
    fn calculates_with_units() {
        check(&[
            ("10 kg + 5 g", "10.005 kg"),
            ("45m + 1h", "105 分"),
            ("10 cm * 3 cm", "30 cm²"),
            ("10 m * 5 m", "50 m²"),
            ("100 km / 2 h", "50 km/h"),
            ("100km/h * 2h", "200 km"),
            ("100 km / 50 km/h", "2 時間"),
            ("10 km / 500 m", "20"),
            ("8 GB / 100 Mbps", "10.66666667 分"),
        ]);
    }

    #[test]
    fn reads_what_a_japanese_input_method_types() {
        check(&[
            ("１２８×３", "384"),
            ("5ー3", "2"),
            ("10÷4", "2.5"),
            ("10・4", "2.5"),
            ("3。5*2", "7"),
            ("1、234*2", "2,468"),
            ("＝1+2", "3"),
            ("1+2=", "3"),
            ("3²*2", "18"),
        ]);
    }

    // The definition of each unit, by the one it is defined with.
    #[test]
    fn knows_what_each_unit_is() {
        let cases = [
            ("1 in to mm", "25.4"),
            ("1 ft to mm", "304.8"),
            ("1 yd to mm", "914.4"),
            ("1 mi to m", "1609.344"),
            ("1 km to m", "1000"),
            ("1 cm to mm", "10"),
            ("1 oz to mg", "28349.523125"),
            ("1 lb to g", "453.59237"),
            ("1 kg to g", "1000"),
            ("1 t to kg", "1000"),
            ("1 mg to g", "0.001"),
            ("0 C to F", "32"),
            ("100 C to F", "212"),
            ("0 C to K", "273.15"),
            ("1 KB to B", "1000"),
            ("1 MB to KB", "1000"),
            ("1 GB to MB", "1000"),
            ("1 TB to GB", "1000"),
            ("1 KiB to B", "1024"),
            ("1 MiB to KiB", "1024"),
            ("1 GiB to MiB", "1024"),
            ("1 TiB to GiB", "1024"),
            ("1 B to bit", "8"),
            ("1 Mbit to bit", "1000000"),
            ("1 Gbit to Mbit", "1000"),
            ("1 Gbps to Mbps", "1000"),
            ("8 Mbps to MB/s", "1"),
            ("1 GB/s to MB/s", "1000"),
            ("1 s to ms", "1000"),
            ("1 min to s", "60"),
            ("1 h to min", "60"),
            ("1 day to h", "24"),
            ("1 week to day", "7"),
            ("1 m2 to cm2", "10000"),
            ("1 km2 to m2", "1000000"),
            ("1 ha to m2", "10000"),
            ("1 acre to m2", "4046.8564224"),
            ("1 ft2 to m2", "0.09290304"),
            ("121 坪 to m2", "400"),
            ("1 L to mL", "1000"),
            ("1 m3 to L", "1000"),
            ("1 gal to L", "3.785411784"),
            ("1 m/s to km/h", "3.6"),
            ("1 mph to km/h", "1.609344"),
        ];
        for (typed, defined) in cases {
            let answer = shown(typed).replace(',', "");
            let number = answer.split(' ').next().unwrap();
            assert_eq!(number, defined, "{typed}");
        }
    }

    #[test]
    fn converts_between_all_units_of_a_kind_by_all_their_names() {
        for (from, to) in UNITS
            .iter()
            .flat_map(|from| UNITS.iter().map(move |to| (from, to)))
        {
            if from.dimension != to.dimension {
                continue;
            }
            for name in to.names {
                let typed = format!("7 {} to {name}", from.names[0]);
                let answer = shown(&typed);
                assert!(
                    answer.ends_with(&format!(" {}", to.shown)),
                    "{typed}: {answer}"
                );
            }
        }
    }

    #[test]
    fn has_no_answer_yet_where_typing_on_may_give_one() {
        check_all(
            &[
                "2048",
                "128*",
                "128*.",
                "(",
                "-",
                "-5",
                "5+1,2",
                "sqrt(",
                "100 k",
                "100 kg",
                "10いn",
                "100メーター",
                "10 kg + 5",
                "72f",
                "1.5時間",
                "1/0",
            ],
            &Reading::Unfinished,
        );
    }

    #[test]
    fn keeps_the_answer_while_it_is_typed_on() {
        check(&[
            ("10 inch t", "25.4 cm"),
            ("10 inch to", "25.4 cm"),
            ("10 inch to c", "25.4 cm"),
            ("10いんちをs", "25.4 cm"),
            ("5マイルをキロメ", "8.04672 km"),
            ("128*3+", "384"),
        ]);
    }

    #[test]
    fn takes_nothing_else_for_a_calculation() {
        check_all(
            &[
                "",
                ".",
                "safari",
                "3万*2",
                "100円",
                "100 USD to JPY",
                "10 cm to kg",
                "1+2 to cm",
                "sqrt(-1)",
                "0x10",
                "1.2.3",
                "09012345678",
                "2026-12-23",
                "2026ー12ー23",
                "12/23/2026",
            ],
            &Reading::Other,
        );
    }

    #[test]
    fn has_no_answer_to_what_is_too_long() {
        let long = format!("1{}", "+1".repeat(LONGEST));
        check_all(
            &["9^9^9", "1.05^99999", "2^150", "sqrt(2)*10^30", &long],
            &Reading::Other,
        );
    }

    // Names of apps that Homebrew has.
    #[test]
    fn has_no_answer_to_a_name_that_begins_with_a_number() {
        let names = [
            "0 A.D.",
            "010 Editor",
            "0xProto",
            "0xProto Nerd Font (0xProto)",
            "115Browser",
            "1Password",
            "1Password CLI",
            "1Password Nightly",
            "3270 Nerd Font (IBM 3270)",
            "3D Slicer",
            "3DGence Slicer",
            "42dot Sans",
            "4K Image Compressor",
            "4K Slideshow Maker",
            "4K Stogram",
            "4K Tokkit",
            "4K Video Downloader",
            "4K Video Downloader Plus",
            "4K Video Downloader+",
            "4K Video to MP3",
            "4K YouTube to MP3",
            "4Peaks",
            "5KPlayer",
            "5ire",
            "86Box",
            "8BitDo Firmware Updater",
            "8BitDo Ultimate Software",
            "8BitDo Ultimate Software V2",
        ];
        for name in names {
            for (end, _) in name.char_indices().skip(1) {
                let reading = read(&name[..end], LONG);
                assert!(!matches!(reading, Reading::Answer(_)), "{}", &name[..end]);
            }
            assert_eq!(read(name, LONG), Reading::Other, "{name}");
        }
    }

    // None of these may panic, which would end Hako.
    #[test]
    fn reads_any_order_of_parts() {
        let parts = [
            "0",
            "1",
            "7",
            "999",
            ".5",
            "1,234",
            "+",
            "-",
            "*",
            "/",
            "^",
            "(",
            ")",
            "%",
            "√",
            " ",
            "in",
            "ft",
            " to ",
            "kg",
            "°F",
            "c",
            "km/h",
            "坪",
            "²",
            "ー",
            "を",
            "、",
            "½",
            "é",
            " of ",
            " off ",
            "m",
            "h",
            "キロ",
            "は何",
            "'",
            "いんち",
            "s",
            "オフ",
        ];
        // The same ones each time (a linear congruential generator).
        let mut seed: u32 = 399;
        let mut below = |end: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % end
        };
        for _ in 0..5_000 {
            let typed: String = (0..=below(8)).map(|_| parts[below(parts.len())]).collect();
            let _ = read(&typed, LIMIT);
        }
    }
}
