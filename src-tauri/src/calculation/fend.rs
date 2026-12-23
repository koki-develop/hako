//! Asks fend, the library that calculates.

use std::sync::atomic::{AtomicU32, Ordering};

use fend_core::{Context, Interrupt, evaluate_with_interrupt};

/// More digits than an answer shows, so that what is rounded here is right.
const DIGITS: usize = 60;

/// The steps fend may still take. It asks before each whether to stop. They are
/// counted, not timed, so that a question has the same answer on a busy Mac.
pub struct Steps(AtomicU32);

impl Steps {
    pub fn new(most: u32) -> Steps {
        Steps(AtomicU32::new(most))
    }

    #[cfg(test)]
    fn left(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
}

impl Interrupt for Steps {
    fn should_interrupt(&self) -> bool {
        let one_less = |left: u32| left.checked_sub(1);
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, one_less)
            .is_err()
    }
}

/// The number `question` comes to, in plain digits, and whether it is exact.
/// Nothing if it takes more than the steps left or is no plain number.
pub fn ask(question: &str, steps: &Steps) -> Option<(String, bool)> {
    let question = format!("{question} to {DIGITS} sf");
    let answer = evaluate_with_interrupt(&question, &mut Context::new(), steps).ok()?;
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

    const MANY: u32 = 100_000;

    fn answer(question: &str) -> Option<(String, bool)> {
        ask(question, &Steps::new(MANY))
    }

    #[test]
    fn says_whether_a_number_is_exact() {
        assert_eq!(answer("1/4"), Some(("0.25".to_owned(), true)));
        let (number, is_exact) = answer("1/3").unwrap();
        assert!(number.starts_with("0.33333333333333333333"), "{number}");
        assert!(!is_exact);
    }

    #[test]
    fn leaves_the_unit_out() {
        assert_eq!(answer("(10 inch) to cm"), Some(("25.4".to_owned(), true)));
    }

    #[test]
    fn has_no_answer_that_is_no_number() {
        assert_eq!(answer("(-1)^0.5"), None);
        assert_eq!(answer("1/0"), None);
    }

    #[test]
    fn stops_once_no_step_is_left() {
        let steps = Steps::new(MANY);
        let whole = ask("1.05^10", &steps);
        assert!(whole.is_some());
        let taken = MANY - steps.left();

        assert_eq!(ask("1.05^10", &Steps::new(taken)), whole);
        assert_eq!(ask("1.05^10", &Steps::new(taken - 1)), None);
    }

    #[test]
    fn counts_the_steps_of_every_question() {
        let steps = Steps::new(MANY);
        ask("1.05^10", &steps);
        let taken = MANY - steps.left();

        let steps = Steps::new(taken * 2 - 1);
        assert!(ask("1.05^10", &steps).is_some());
        assert_eq!(ask("1.05^10", &steps), None);
    }
}
