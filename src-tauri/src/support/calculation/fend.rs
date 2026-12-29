//! Asks fend, the library that calculates.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use fend_core::{Context, Interrupt, evaluate_with_interrupt};

use crate::support::system::used_by_this_thread;

/// More digits than an answer shows, so that what is rounded here is right.
const DIGITS: usize = 60;

/// The time fend may take: that of the processor and not of the clock, so that a question
/// has the same answer on a Mac that is busy with something else.
pub struct Limit {
    /// What this thread will have used once it is over.
    over_at: Duration,
    steps: AtomicU32,
}

/// The steps of fend between two looks at the time, which takes longer than most of them.
const BETWEEN_LOOKS: u32 = 50;

impl Limit {
    pub fn new(time: Duration) -> Limit {
        Limit {
            over_at: used_by_this_thread() + time,
            steps: AtomicU32::new(0),
        }
    }
}

impl Interrupt for Limit {
    fn should_interrupt(&self) -> bool {
        self.steps
            .fetch_add(1, Ordering::Relaxed)
            .is_multiple_of(BETWEEN_LOOKS)
            && used_by_this_thread() >= self.over_at
    }
}

/// The number `question` comes to, in plain digits, and whether it is exact.
/// Nothing if it takes longer than `limit`, or is no plain number.
pub fn ask(question: &str, limit: &Limit) -> Option<(String, bool)> {
    let question = format!("{question} to {DIGITS} sf");
    let answer = evaluate_with_interrupt(&question, &mut Context::new(), limit).ok()?;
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

    fn answer(question: &str) -> Option<(String, bool)> {
        ask(question, &Limit::new(Duration::from_secs(10)))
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
    fn stops_once_the_time_is_over() {
        assert_eq!(ask("1+1", &Limit::new(Duration::ZERO)), None);

        let limit = Limit::new(Duration::from_millis(20));
        let before = used_by_this_thread();
        assert_eq!(ask("1.05^(1/99991)", &limit), None);
        let took = used_by_this_thread() - before;
        assert!(took >= Duration::from_millis(20), "{took:?}");
        assert!(took < Duration::from_millis(60), "{took:?}");

        // What was typed may be asked in two ways, which share the time.
        let before = used_by_this_thread();
        assert_eq!(ask("1.05^(1/99991)", &limit), None);
        let took = used_by_this_thread() - before;
        assert!(took < Duration::from_millis(20), "{took:?}");
    }

    #[test]
    fn has_an_answer_whatever_else_the_thread_waited_for() {
        let limit = Limit::new(Duration::from_millis(50));
        std::thread::sleep(Duration::from_millis(100));
        assert!(ask("1+1", &limit).is_some());
    }
}
