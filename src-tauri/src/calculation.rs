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

use serde::Serialize;

use expression::{Calculation, Stop, parse};
use fend::Work;
use tokens::{Token, Word};
use units::{Dimension, UNITS, Unit};

/// How what was typed reads, as the webview gets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Reading {
    /// Not as a calculation, or as one that has no answer.
    Other,
    /// As one that may have an answer once more is typed: 128*
    Unfinished,
    Answer(Answer),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Answer {
    /// With commas: 3,840
    pub shown: String,
    /// Without them, as other apps may not read them: 3840
    pub copied: String,
}

/// The most work the calculation of what was typed may be, in steps of fend, once it
/// has taken `SHORT_TIME`. The search it is part of is on the main thread, which has
/// everything else of Hako wait: for up to 100 ms (measured on Linux). Five years of
/// interest by the day, (1+0.0105/365)^1825, are 38,000, and a root of them is a million.
const MOST_WORK: u32 = 400_000;

/// The work of a step of a calculation with a slow power, which takes up to about as
/// much longer than another: 1.05^(1/997) has 14,000 of them.
const SLOW_STEP: u32 = 12;

/// The time of the processor a calculation may take whatever its work is. Not all steps
/// take as long, so some with many are soon done, such as (1.02^365)^0.123 in 7 ms. On a
/// processor seven times as slow these have no answer, and what `MOST_WORK` is enough
/// for has it still.
const SHORT_TIME: Duration = Duration::from_millis(50);

/// The bytes of the longest text read.
const LONGEST: usize = 200;

/// The letters the longest answer has, for which there is room in its row.
const LONGEST_ANSWER: usize = 40;

/// How `typed` reads. While it goes on being typed, the answer is the one of what
/// can be calculated so far.
pub fn read(typed: &str) -> Reading {
    let work = Work::new(MOST_WORK, SHORT_TIME);
    let text = tokens::tidied(typed);
    let reading = read_tidied(&text, &work);
    // The s of "10いんちをs" is no kana yet, but the mm of "10インチは何mm" is done.
    let Some(before) = without_latin(&text) else {
        return reading;
    };
    match (reading, read_tidied(before, &work)) {
        (answer @ Reading::Answer(_), _) | (_, answer @ Reading::Answer(_)) => answer,
        (Reading::Other, reading) | (reading, _) => reading,
    }
}

fn read_tidied(text: &str, work: &Work) -> Reading {
    if text.is_empty() || text.len() > LONGEST || is_date(text) {
        return Reading::Other;
    }
    let Some(tokens) = tokens::tokens(text) else {
        return Reading::Other;
    };
    let starts_one = matches!(
        tokens.first(),
        Some(Token::Number(_) | Token::Half | Token::Root | Token::Symbol('(' | '-' | '+'))
    ) || matches!(&tokens[..], [Token::NumberBegun, ..] if text != ".");
    if !starts_one {
        return Reading::Other;
    }
    calculate(tokens, work)
}

/// `text` without the letters at its end that a Japanese input method may not have
/// made kana of yet, if it has any: those are one or two, right after kana or kanji,
/// such as the s of せ and the ts of つ. The ml of "8オンスは何ml" are what it asks for.
fn without_latin(text: &str) -> Option<&str> {
    let kept = text.trim_end_matches(|c: char| c.is_ascii_lowercase());
    let is_after_kana = kept
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_ascii() && c.is_alphabetic());
    let begins_kana = match &text.as_bytes()[kept.len()..] {
        [one] => !b"aiueo".contains(one),
        [_, second] => b"hsy".contains(second),
        _ => false,
    };
    (is_after_kana && begins_kana).then_some(kept)
}

/// Whether `text` is a day: 2026-12-23, 12/23/2026.
fn is_date(text: &str) -> bool {
    let text = text.replace(['ー', '−', '–'], "-").replace('・', "/");
    let is_year = |number: u32| (1900..2100).contains(&number);
    let is_day = |a: u32, b: u32| a.min(b) >= 1 && a.min(b) <= 12 && a.max(b) <= 31;
    // 26/1/5, but 60/12/2 is a calculation, and 26-1-5 more often is one.
    let is_short_year = |number: u32| (20..40).contains(&number);
    ['-', '/'].into_iter().any(|sign| {
        let is_year = |number| is_year(number) || sign == '/' && is_short_year(number);
        let parts: Vec<Option<u32>> = text
            .split(sign)
            .map(|part| part.trim().parse().ok())
            .collect();
        match parts[..] {
            [Some(a), Some(b), Some(c)] => is_year(a) && is_day(b, c) || is_year(c) && is_day(a, b),
            _ => false,
        }
    })
}

fn calculate(mut tokens: Vec<Token>, work: &Work) -> Reading {
    finish_unit(&mut tokens);
    // Once it may go on, it is a calculation, whether or not it has an answer yet.
    let mut reading = Reading::Other;
    let mut lost_number = false;
    loop {
        match parsed(&tokens) {
            // Without the 5 of "10 in + 5" it is another calculation.
            Ok(_) if lost_number => return reading,
            Ok(calculation) => return answer(&calculation, work),
            Err(Stop::Zero | Stop::Unclear) => return Reading::Unfinished,
            // What only a % would make small enough is too large as it is: 2^150.
            Err(Stop::Size) if matches!(tokens.last(), Some(Token::Number(_))) => return reading,
            Err(_) => {}
        }
        if !may_go_on(&tokens) {
            return reading;
        }
        reading = Reading::Unfinished;
        lost_number |= matches!(tokens.pop(), Some(Token::Number(_) | Token::NumberBegun));
    }
}

/// The calculation `tokens` are, unless they may be another one as well.
fn parsed(tokens: &[Token]) -> Result<Calculation, Stop> {
    let has_answer = |read: &Result<Calculation, Stop>| {
        read.as_ref().is_ok_and(|read| read.question().is_some())
    };
    let read = in_fitting_units(tokens);
    let Some(other) = in_feet_and_inches(tokens).map(|other| parse(&other)) else {
        return read;
    };
    match (has_answer(&read), has_answer(&other)) {
        (true, true) => Err(Stop::Unclear),
        (false, true) => other,
        _ => read,
    }
}

/// `tokens` with the ft2 of 5ft2 as 5 ft 2 in, where it may be a height as well as
/// an area, and the ft3 of 5ft3. Nobody is ten feet tall.
fn in_feet_and_inches(tokens: &[Token]) -> Option<Vec<Token>> {
    let mut other = tokens.to_vec();
    let (at, inches) = tokens.windows(2).enumerate().find_map(|(at, pair)| {
        let [Token::Number(feet), Token::Unit(_, typed)] = pair else {
            return None;
        };
        let inches = typed.to_lowercase().strip_prefix("ft")?.to_owned();
        (feet.len() == 1 && matches!(&*inches, "2" | "3")).then_some((at, inches))
    })?;
    let feet = Token::Unit(Unit::shown_as("ft"), "ft".to_owned());
    other.splice(at + 1..at + 2, [feet, Token::Number(inches)]);
    Some(other)
}

/// The calculation `tokens` are, in the units that give it an answer if any do.
fn in_fitting_units(tokens: &[Token]) -> Result<Calculation, Stop> {
    let has_answer = |read: &Calculation| read.question().is_some();
    let first = parse(tokens);
    if first.as_ref().is_ok_and(has_answer) {
        return first;
    }
    let mut others: Vec<Calculation> = in_other_units(tokens)
        .into_iter()
        .filter_map(|others| parse(&others).ok())
        .collect();
    match others.iter().position(has_answer) {
        Some(other) => Ok(others.swap_remove(other)),
        None if first.is_err() => others.pop().ok_or_else(|| first.err().unwrap()),
        None => first,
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
    // After a number alone, two letters may as well be of a name: 2FA.
    let enough = if typed.is_ascii() && tokens.len() == 2 {
        3
    } else {
        2
    };
    if typed.chars().count() < enough {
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

/// `tokens` with キロ as kilometres rather than kilograms and m as minutes, where
/// that changes them: first only the m of 1m30s, then every one beside another time.
fn in_other_units(tokens: &[Token]) -> Vec<Vec<Token>> {
    let is_time =
        |token: &Token| matches!(token, Token::Unit(unit, _) if unit.dimension == Dimension::TIME);
    let with_minutes = |is_minutes: &dyn Fn(usize) -> bool| -> Vec<Token> {
        let other = |(i, token): (usize, &Token)| match token {
            Token::Unit(_, typed) if typed == "キロ" => {
                Token::Unit(Unit::shown_as("km"), typed.clone())
            }
            Token::Unit(_, typed) if typed == "m" && is_minutes(i) => {
                Token::Unit(Unit::shown_as("分"), typed.clone())
            }
            token => token.clone(),
        };
        tokens.iter().enumerate().map(other).collect()
    };
    let goes_on_in_seconds =
        |i: usize| matches!(&tokens[i + 1..], [Token::Number(_), seconds, ..] if is_time(seconds));
    let has_time = tokens.iter().any(is_time);
    let mut others = vec![
        with_minutes(&goes_on_in_seconds),
        with_minutes(&|_| has_time),
    ];
    others.retain(|others| others != tokens);
    others
}

/// Whether `tokens`, which are no calculation, may be one once their last one is
/// typed to its end or followed by others. Only what is one then says so, so that
/// typing on finds an answer.
fn may_go_on(tokens: &[Token]) -> bool {
    let reads = |ending: &[Token]| {
        matches!(
            parsed(&ending_in(tokens, ending)),
            Ok(_) | Err(Stop::Zero | Stop::Unclear)
        )
    };
    let any_unit = |ending: &[Token]| {
        UNITS
            .iter()
            .any(|unit| reads(&[ending, &[Token::Unit(unit, String::new())]].concat()))
    };
    // The number the last token is, or one after it, may end so, or be a percentage,
    // of a unit, or the first part of a fraction of one.
    let number_goes_on = |number: &[Token]| {
        let half = [Token::Symbol('/'), Token::Number("2".to_owned())];
        reads(&[number, &[Token::Percent]].concat())
            || any_unit(number)
            || any_unit(&[number, &half].concat())
    };
    let one = Token::Number("1".to_owned());
    let leads_on = |last: &Token| {
        let next = [last.clone(), one.clone()];
        let last = std::slice::from_ref(last);
        reads(last) || reads(&next) || number_goes_on(&next) || any_unit(last)
    };
    let asks = |token: &Token| matches!(token, Token::Word(Word::To | Word::What));
    let asked = tokens.iter().rposition(|token| !asks(token));
    let before = &tokens[..asked.map_or(0, |last| last + 1)];
    let has_answer = |tokens: &[Token]| parsed(tokens).is_ok_and(|read| read.question().is_some());
    match tokens.last() {
        Some(Token::Unit(_, typed) | Token::WordBegun(typed)) => {
            tokens::units_begun(typed).any(|unit| reads(&[Token::Unit(unit, typed.clone())]))
                || tokens::words_begun(typed).any(|word| leads_on(&Token::Word(word)))
        }
        Some(number @ Token::Number(_)) => number_goes_on(std::slice::from_ref(number)),
        Some(Token::NumberBegun) => {
            reads(std::slice::from_ref(&one)) || number_goes_on(std::slice::from_ref(&one))
        }
        Some(Token::Symbol(')') | Token::Percent) | None => false,
        // 1+2は asks for no unit.
        Some(last @ Token::Word(Word::To | Word::What)) => leads_on(last) || has_answer(before),
        Some(last @ (Token::Symbol(_) | Token::Root | Token::Half | Token::Word(_))) => {
            leads_on(last)
        }
    }
}

fn answer(calculation: &Calculation, work: &Work) -> Reading {
    let Some((question, unit)) = calculation.question() else {
        return Reading::Unfinished;
    };
    let each = if calculation.has_slow_power {
        SLOW_STEP
    } else {
        1
    };
    let number = fend::ask(&question, work, each)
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

    fn shown(typed: &str) -> String {
        match read(typed) {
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
            assert_eq!(read(typed), *reading, "{typed}");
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
            ("12/23", "0.5217391304"),
            ("150-8510", "-8,360"),
            ("8x8", "64"),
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
            read("5 GB to MB"),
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
            ("5'10'' to cm", "177.8 cm"),
            ("5ft2in to cm", "157.48 cm"),
            ("1000 ft2 to m2", "92.90304 m²"),
            ("100mb/s to mbps", "800 Mbps"),
            ("500 KB/s to MB/s", "0.5 MB/s"),
            ("1 hour to m", "60 分"),
            ("1h 30m to min", "90 分"),
            ("1時間30を分に", "90 分"),
            ("1000 square feet to m2", "92.90304 m²"),
            ("5キロは何マイル", "3.106855961 mi"),
            ("5キロは何ポンド", "11.02311311 lb"),
        ]);
    }

    // A country's own units, which are read more often than converted from.
    #[test]
    fn converts_foreign_units_without_being_asked_to_what() {
        check(&[
            ("10 inch", "25.4 cm"),
            ("1/2 inch", "1.27 cm"),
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
            ("10 in * 3 in", "193.548 cm²"),
            ("10 m * 5 m", "50 m²"),
            ("100 km / 2 h", "50 km/h"),
            ("100km/h * 2h", "200 km"),
            ("100 km / 50 km/h", "2 時間"),
            ("100キロ/2時間", "50 km/h"),
            ("400m / 1m30s", "16 km/h"),
            ("100 m / 10 m/s", "10 秒"),
            ("10 m/s * 5 s", "50 m"),
            ("3mx4m", "12 m²"),
            ("59 km / (1 h - 1 min)", "60 km/h"),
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
            ("３²＋（１＋２）²", "18"),
            ("10⁶", "1,000,000"),
        ]);
    }

    #[test]
    fn reads_the_ways_people_say_how_long() {
        check(&[
            ("1時間半は何分", "90 分"),
            ("１時間半は何分？", "90 分"),
            ("1時間半って何分", "90 分"),
            ("1時間半を分に", "90 分"),
            ("1時間半 何分ですか", "90 分"),
            ("1時間30分は何分", "90 分"),
            ("2時間半は何秒", "9,000 秒"),
            ("2分半は何秒", "150 秒"),
            ("半日は何時間", "12 時間"),
            ("1日半は何時間", "36 時間"),
            ("1日は何分", "1,440 分"),
            ("1週間は何日", "7 日"),
            ("90分は何時間", "1.5 時間"),
            ("72時間は何日", "3 日"),
            ("1時間半 + 45分", "2.25 時間"),
            ("1時間半 * 3", "4.5 時間"),
            ("2坪半", "8.26446281 m²"),
        ]);
        check_typing("1時間半は何分", &[("1", ""), ("1時間半は何分", "90 分")]);
        check_all(&["1時間半", "半日", "1時間は何"], &Reading::Unfinished);
        // Its length differs, it is a time of the day, and it asks for two units.
        check_all(
            &["1ヶ月は何日", "1時半", "90分は何時間何分"],
            &Reading::Other,
        );
    }

    // An answer to what was not meant is worse than none.
    #[test]
    fn has_no_answer_to_what_may_mean_two_things() {
        check_all(
            &[
                "5ft2",
                "50x40x30cm",
                "50×40×30 cm",
                "180×90cm",
                "180cm×90",
                "50cm×40×30",
                "5ft3",
                "30C - 20C to F",
                "8 l / 100 km",
                "5x3cm",
                "6/2(1+2)",
                "20C + 5F",
                "10in + 5",
                "3 in 1",
                "1 lb + 5",
            ],
            &Reading::Unfinished,
        );
        check_all(
            &[
                "12/23/26",
                "26/12/23",
                "26/1/5",
                "1/5/26",
                "10 in 20 in",
                "3 in 1 ft",
            ],
            &Reading::Other,
        );
        // These mean one.
        check(&[
            ("5ft2 to cm", "157.48 cm"),
            ("5ft2 to m2", "0.4645152 m²"),
            ("1000ft2", "92.90304 m²"),
            ("3*10cm", "30 cm"),
            ("5ft²", "0.4645152 m²"),
            ("5ft3 to cm", "160.02 cm"),
            ("100ft3", "2.8316846592 m³"),
            ("5kg×3", "15 kg"),
            ("1980の10%引", "1,782"),
            ("60/12/2", "2.5"),
            ("10⁻³", "0.001"),
            ("5×10⁻³", "0.005"),
            ("5000の30%割引", "3,500"),
            ("5000の30%びき", "3,500"),
            ("1+2は", "3"),
            ("128×30は何", "3,840"),
            ("2時間は何分間", "120 分"),
            ("50cm x 40cm x 30cm", "60,000 cm³"),
            ("2(1+2)/6", "1"),
            ("20C + 5C", "25 °C"),
            ("30-10-15", "5"),
        ]);
    }

    #[test]
    fn has_no_answer_in_another_unit_than_it_is_asked_for() {
        check_all(
            &["8オンスは何ml", "10ガロンは何oz", "10インチは何px"],
            &Reading::Other,
        );
        // On the way to センチ.
        check(&[("10インチは何s", "25.4 cm")]);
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
            ("1 ft3 to L", "28.316846592"),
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
                "5m30s",
                "2FA",
                "36 km/hr to m",
            ],
            &Reading::Unfinished,
        );
    }

    /// Checks what shows as `typed` is typed a letter at a time, which is what is
    /// beside the last of the `steps` typed by then, or nothing as it begins.
    fn check_typing(typed: &str, steps: &[(&str, &str)]) {
        for (step, _) in steps {
            assert!(typed.starts_with(step), "{step} is on the way to {typed}");
        }
        for (end, letter) in typed.char_indices() {
            let so_far = &typed[..end + letter.len_utf8()];
            let step = steps.iter().rfind(|(step, _)| so_far.starts_with(step));
            let expected = step.map_or("", |(_, shown)| shown);
            let shows = match read(so_far) {
                Reading::Answer(answer) => answer.shown,
                Reading::Unfinished => String::new(),
                Reading::Other => panic!("{so_far} reads as no calculation"),
            };
            assert_eq!(shows, expected, "{so_far}");
        }
    }

    #[test]
    fn keeps_an_answer_while_it_is_typed_on() {
        check_typing(
            "(1+2)*30",
            &[("(1+2", "3"), ("(1+2)*3", "9"), ("(1+2)*30", "90")],
        );
        check_typing("10 inch to cm", &[("10 in", "25.4 cm")]);
        check_typing(
            "5 ft 10 in",
            &[
                ("5 ft", "1.524 m"),
                ("5 ft 1", "1.5494 m"),
                ("5 ft 10", "1.778 m"),
            ],
        );
        check_typing("10いんちをせんち", &[("10いん", "25.4 cm")]);
        check_typing("10いんちはなんせんち", &[("10いん", "25.4 cm")]);
        check_typing(
            "3980の30%おふ",
            &[
                ("3980の3", ""),
                ("3980の30%", "1,194"),
                ("3980の30%おふ", "2,786"),
            ],
        );
        check_typing("100平米は何坪", &[("100平米は何坪", "30.25 坪")]);
        check_typing(
            "20% off 80",
            &[("20%", "0.2"), ("20% off 8", "6.4"), ("20% off 80", "64")],
        );
        check_typing("5 1/2 inch", &[("5 1/2 in", "13.97 cm")]);
        check_typing("5キロは何マイル", &[("5キロは何マイル", "3.106855961 mi")]);
        check_typing(
            "100 km / 2 hours",
            &[("100 km / 2", "50 km"), ("100 km / 2 h", "50 km/h")],
        );
        check_typing("36 km/hr to m/s", &[("36 km/hr to m/", "10 m/s")]);
        check_typing("1000 square feet", &[("1000 square f", "92.90304 m²")]);
        check_typing("10平米は何坪ですか", &[("10平米は何坪", "3.025 坪")]);
    }

    // A number is not done, or the name of one unit begins that of another.
    #[test]
    fn takes_an_answer_back_where_it_would_be_another() {
        check_typing(
            "5000+1,000",
            &[
                ("5000+1", "5,001"),
                ("5000+1,", ""),
                ("5000+1,000", "6,000"),
            ],
        );
        check_typing(
            "10 minutes to h",
            &[
                ("10 mi", "16.09344 km"),
                ("10 min", ""),
                ("10 minutes to h", "0.1666666667 時間"),
            ],
        );
    }

    #[test]
    fn leaves_out_letters_that_are_no_kana_yet() {
        check(&[("10いんちw", "25.4 cm"), ("10いんちをs", "25.4 cm")]);
    }

    #[test]
    fn keeps_a_unit_that_comes_right_after_kana() {
        check(&[
            ("10インチは何mm", "254 mm"),
            ("10インチは何mmですか", "254 mm"),
            ("1マイルは何m", "1,609.344 m"),
            ("5ポンドは何g", "2,267.96185 g"),
            ("1.5リットルは何ml", "1,500 mL"),
            ("170センチは何ft", "5.577427822 ft"),
            ("90分は何h", "1.5 時間"),
            ("30度は何f", "86 °F"),
        ]);
    }

    // The parts of fend that read a calculation do not ask whether to stop, and
    // take twice as long for each parenthesis after a + or a -.
    #[test]
    fn answers_a_calculation_of_many_parentheses_at_once() {
        let nested = |part: &str| format!("{}1", part.repeat(12));
        check(&[
            (&nested("(1+"), "13"),
            (&nested("(1-"), "1"),
            (&nested("(1cm+").replace("+1", "+1cm"), "13 cm"),
        ]);
        for part in ["(1+", "(1-", "√(1+", "(", "-", "√", "2^"] {
            assert_eq!(
                read(&part.repeat(LONGEST / part.len())),
                Reading::Other,
                "{part}"
            );
        }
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
                "2e3",
                "10%3",
                "1M*2",
                "sin(30)",
                "2*pi",
                "1年は何日",
                "1,000円+500円",
                "s",
                "sqr",
                "sqrt(-1)",
                "0x10",
                "1.2.3",
                "09012345678",
                "2026-12-23",
                "2026ー12ー23",
                "12/23/2026",
                "2026・12・23",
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

    // Interest by the day and by the month, over years, and powers that take long.
    #[test]
    fn has_an_answer_to_a_large_power() {
        check(&[
            ("(1+0.0105/365)^1825", "1.053901766"),
            ("1000000*(1+0.0105/365)^(365*5)", "1,053,901.766"),
            ("1.001^3000", "20.05545124"),
            ("√(1.015^360)", "14.58436769"),
            ("1.05^2.333", "1.120558759"),
            ("7.25^3.333", "737.0663356"),
            ("√(1.02^365)", "37.11345163"),
            ("1.05^(1/365)", "1.000133681"),
        ]);
    }

    // The values are of Python's decimal, with 80 digits.
    #[test]
    fn has_an_answer_to_a_power_with_decimals() {
        check(&[
            ("1.05^0.08", "1.003910841"),
            ("1.5^3.333", "3.862888445"),
            ("123.45^2.333", "75,761.52761"),
            ("3.14159265358979^3.333", "45.39421661"),
            ("2^1.41421356237", "2.665144143"),
            ("2^40.123", "1,197,364,880,975"),
            ("1.05^-3.333", "0.8499161196"),
            ("1.05^123.25", "408.8661063"),
            ("(1+5%)^3.333", "1.176586697"),
            ("1.05^0.08333333333", "1.004074124"),
            ("16^0.25", "2"),
            ("1.0773^320.54", "23,184,244,433"),
            ("(0.1+0.2-0.3)^0.102", "0"),
            ("1^2.345", "1"),
            ("0^2.345", "0"),
        ]);
    }

    // What takes fend a few milliseconds, but more steps than others that take it long.
    #[test]
    fn has_an_answer_to_a_power_of_a_power() {
        check(&[
            ("(1.02^365)^0.5", "37.11345163"),
            ("1000*(1.02^365)^0.5", "37,113.45163"),
            ("1000*(1.02^365)^0.08", "1,782.891915"),
            ("√(1.02^365)*1.5^0.5", "45.45450954"),
            ("√(1.05^360)^0.5", "80.73036505"),
            ("√((1+0.0105/365)^365)*2^0.5", "1.4216576"),
            ("(1.02^365)^(30/365)", "1.811361584"),
            ("(2^0.123)^0.456", "1.039642848"),
            ("((2^.12)^.12)^.12", "1.001198476"),
        ]);
    }

    // It would take fend too much of the stack.
    #[test]
    fn has_no_answer_to_a_power_with_very_many_decimals() {
        check_all(
            &["2^0.123456789012345", "(2^0.12345678)^0.12345678"],
            &Reading::Other,
        );
    }

    #[test]
    fn has_no_answer_to_what_takes_too_long() {
        check_all(
            &[
                "1.05^(1/9973)",
                "√(√((1+0.0105/365)^1825))",
                "1.5^2.0000000000000001",
                "1.05^(2+1/10^17)",
            ],
            &Reading::Other,
        );
    }

    // Names of apps that Homebrew has. None that begins with a letter is read, and
    // the 8x8 of "8x8 Work" is as good a calculation.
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
                let reading = read(&name[..end]);
                assert!(!matches!(reading, Reading::Answer(_)), "{}", &name[..end]);
            }
            assert_eq!(read(name), Reading::Other, "{name}");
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
            let _ = read(&typed);
        }
    }
}
