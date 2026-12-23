//! How the number of an answer is written.

/// The digits an exact number may have to be written as it is.
const EXACT: usize = 15;

/// The digits of any other one.
const ROUNDED: usize = 10;

/// `number`, plain digits as fend writes them, with as many digits as an answer
/// shows, or nothing where it is not `exact` and its whole part is so long that
/// its last digits would be wrong. The whole part is never cut.
pub fn rounded(number: &str, exact: bool) -> Option<String> {
    let (sign, digits) = signed(number);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if !exact && whole.len() > EXACT {
        return None;
    }
    // The zeros a number below 1 begins with are not digits it is known by.
    let (known, zeros) = if whole == "0" {
        (0, fraction.len() - fraction.trim_start_matches('0').len())
    } else {
        (whole.len(), 0)
    };
    let kept = if exact && known + fraction.len() - zeros <= EXACT {
        fraction.len()
    } else {
        zeros + ROUNDED.saturating_sub(known)
    };
    let (whole, fraction) = match fraction.split_at_checked(kept) {
        Some((fraction, rest)) if rest.starts_with(|digit| digit >= '5') => up(whole, fraction),
        Some((fraction, _)) => (whole.to_owned(), fraction.to_owned()),
        None => (whole.to_owned(), fraction.to_owned()),
    };
    let fraction = fraction.trim_end_matches('0');
    Some(match (whole.as_str(), fraction) {
        ("0", "") => whole,
        (_, "") => format!("{sign}{whole}"),
        _ => format!("{sign}{whole}.{fraction}"),
    })
}

/// The number whose digits are these, with one more in its last place.
fn up(whole: &str, fraction: &str) -> (String, String) {
    let mut digits = format!("{whole}{fraction}").into_bytes();
    let nines = digits
        .iter()
        .rev()
        .take_while(|digit| **digit == b'9')
        .count();
    let turned = digits.len() - nines;
    digits[turned..].fill(b'0');
    match turned.checked_sub(1) {
        Some(last) => digits[last] += 1,
        None => digits.insert(0, b'1'),
    }
    let digits: String = digits.into_iter().map(char::from).collect();
    let (whole, fraction) = digits.split_at(digits.len() - fraction.len());
    (whole.to_owned(), fraction.to_owned())
}

/// `number` with a comma after every three digits of its whole part.
pub fn grouped(number: &str) -> String {
    let (sign, digits) = signed(number);
    let whole = digits.split_once('.').map_or(digits, |(whole, _)| whole);
    let mut grouped = sign.to_owned();
    for (i, digit) in digits.char_indices() {
        if i > 0 && i < whole.len() && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

fn signed(number: &str) -> (&str, &str) {
    number.split_at(usize::from(number.starts_with('-')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_an_exact_number_of_fifteen_digits_as_it_is() {
        assert_eq!(rounded("1234567891.55", true).unwrap(), "1234567891.55");
        assert_eq!(
            rounded("0.000123456789012345", true).unwrap(),
            "0.000123456789012345"
        );
    }

    #[test]
    fn writes_ten_digits_of_any_other() {
        assert_eq!(
            rounded("3.33333333333333333333", false).unwrap(),
            "3.333333333"
        );
        assert_eq!(
            rounded("1.62889462677744140625", true).unwrap(),
            "1.628894627"
        );
        assert_eq!(
            rounded("0.00066666666666666666", false).unwrap(),
            "0.0006666666667"
        );
    }

    #[test]
    fn carries_what_it_rounds_up() {
        assert_eq!(rounded("9.99999999999999999999", false).unwrap(), "10");
        assert_eq!(rounded("-1.99999999999999999999", false).unwrap(), "-2");
        assert_eq!(
            rounded("99999999999.9999999999", false).unwrap(),
            "100000000000"
        );
    }

    #[test]
    fn never_cuts_the_whole_part() {
        assert_eq!(
            rounded("123456789012.3456789", true).unwrap(),
            "123456789012"
        );
        let long = "1267650600228229401496703205376";
        assert_eq!(rounded(long, true).unwrap(), long);
    }

    #[test]
    fn writes_nothing_where_the_last_digits_would_be_wrong() {
        assert_eq!(rounded("1414213562373095048801.5", false), None);
    }

    #[test]
    fn has_no_zero_below_zero() {
        assert_eq!(rounded("-0.0", true).unwrap(), "0");
    }

    #[test]
    fn groups_the_whole_part_alone() {
        assert_eq!(grouped("384"), "384");
        assert_eq!(grouped("3840"), "3,840");
        assert_eq!(grouped("-1234567.12345"), "-1,234,567.12345");
        assert_eq!(grouped("0.1234567"), "0.1234567");
    }
}
