//! Asks fend, the library that calculates.

use std::time::{Duration, Instant};

use fend_core::{Context, Interrupt, evaluate_with_interrupt};

/// More digits than an answer shows, so that what is rounded here is right.
const DIGITS: usize = 60;

struct Deadline(Instant);

impl Interrupt for Deadline {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.0
    }
}

/// The number `question` comes to, in plain digits, and whether it is exact.
/// Nothing if it takes longer than `limit` or is no plain number.
pub fn ask(question: &str, limit: Duration) -> Option<(String, bool)> {
    let question = format!("{question} to {DIGITS} sf");
    let deadline = Deadline(Instant::now() + limit);
    let answer = evaluate_with_interrupt(&question, &mut Context::new(), &deadline).ok()?;
    let answer = answer.get_main_result();
    let (answer, exact) = match answer.strip_prefix("approx. ") {
        Some(answer) => (answer, false),
        None => (answer, true),
    };
    // A unit follows it, but of a complex number the rest of it does.
    let (number, rest) = answer.split_once(' ').unwrap_or((answer, ""));
    let digits = number.strip_prefix('-').unwrap_or(number);
    let is_plain = digits.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    (is_plain && !rest.starts_with(['+', '-'])).then(|| (number.to_owned(), exact))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(10);

    #[test]
    fn says_whether_a_number_is_exact() {
        assert_eq!(ask("1/4", LONG), Some(("0.25".to_owned(), true)));
        let (number, is_exact) = ask("1/3", LONG).unwrap();
        assert!(number.starts_with("0.33333333333333333333"), "{number}");
        assert!(!is_exact);
    }

    #[test]
    fn leaves_the_unit_out() {
        assert_eq!(
            ask("(10 inch) to cm", LONG),
            Some(("25.4".to_owned(), true))
        );
    }

    #[test]
    fn has_no_answer_that_is_no_number() {
        assert_eq!(ask("(-1)^0.5", LONG), None);
        assert_eq!(ask("1/0", LONG), None);
    }

    #[test]
    fn stops_at_the_limit() {
        assert_eq!(ask("3^4000", Duration::ZERO), None);
    }
}
