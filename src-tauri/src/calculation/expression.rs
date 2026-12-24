//! Reads the parts of a calculation as one expression, written again for fend
//! with every parenthesis and in the words fend has. What is no calculation, or
//! one too large to try, never gets to fend.

use super::tokens::{Token, Word};
use super::units::{Dimension, Unit};

/// Why there is nothing to calculate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop {
    /// The parts do not come in an order that means something, or end too soon.
    Order,
    /// The units do not go together, or a unit is where none can be.
    Units,
    /// It divides by zero.
    Zero,
    /// It may mean two things that come to different answers.
    Unclear,
    /// The answer, or a number on the way to it, is too long.
    Size,
}

/// What a number counts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Counts {
    Nothing,
    Unit(&'static Unit),
    /// Something no unit is known for on its own, such as a data over a speed.
    Unnamed(Dimension),
}

impl Counts {
    fn dimension(self) -> Dimension {
        match self {
            Counts::Nothing => Dimension::NONE,
            Counts::Unit(unit) => unit.dimension,
            Counts::Unnamed(dimension) => dimension,
        }
    }
}

struct Expression {
    /// As fend reads it.
    text: String,
    counts: Counts,
    /// About what it comes to, without its units.
    near: f64,
    /// About how many digits fend has to work with.
    digits: f64,
    is_percent: bool,
    /// Whether it is more than a number or a measurement on its own.
    is_calculated: bool,
}

/// The digits an expression may work with, which keeps fend from what it takes
/// long over: it asks whether to stop only between the steps of its work, and
/// one with numbers this long takes a few milliseconds.
const MOST_DIGITS: f64 = 20_000.0;

/// About how many more digits a root has than what it is of, which fend works
/// out as far as a computer's own numbers go.
const ROOT_DIGITS: f64 = 20.0;

/// With more digits than this in what is raised to a power with decimals, each step of
/// fend takes long.
const SHORT_DIGITS: f64 = 100.0;

/// How many times the digits of a power that is not whole count: a root is found by
/// trying, over and over.
const ROOT_WORK: f64 = 10.0;

/// The largest power. Compound interest over thirty years of months is 360.
const LARGEST_POWER: f64 = 4_000.0;

/// How many parentheses, signs, roots and powers may be in each other, each of
/// which takes some of the stack to read.
const DEEPEST: usize = 12;

/// The digits of a power that is calculated, as in 2^(1/365), and is not whole. Each
/// more takes fend about forty times as long.
const MOST_ROOT_DIGITS: f64 = 5.0;

/// The largest root fend finds soon, and the most digits of what it finds it of.
const SMALL_ROOT: f64 = 50.0;
const SMALL_POWER: f64 = 10_000.0;

/// The digits a computer's own numbers have for sure.
const KNOWN_DIGITS: f64 = 15.0;

/// How many parentheses may be in each other in a power with decimals, which has one
/// for each decimal. A twelfth as Hako answers it, 0.08333333333, has eleven.
const DEEPEST_POWER: usize = 14;

/// About the largest number, past what an answer has room for.
const LARGEST: f64 = 1e45;

impl Expression {
    fn calculated(text: String, counts: Counts, near: f64, digits: f64) -> Result<Self, Stop> {
        if digits > MOST_DIGITS || !near.is_finite() || near.abs() > LARGEST {
            return Err(Stop::Size);
        }
        Ok(Expression {
            text,
            counts,
            near,
            digits,
            is_percent: false,
            is_calculated: true,
        })
    }

    /// Adds `more` of `unit`, which is the smaller part of the same measurement.
    fn add(&mut self, unit: &Unit, more: &str) {
        self.text = format!("({}+{})", self.text, unit.of(more));
        self.digits += more.len() as f64;
    }

    /// This with `percent` of it added, or taken off.
    fn changed_by(self, percent: Expression, adds: bool) -> Result<Self, Stop> {
        let by = if adds { percent.near } else { -percent.near };
        Expression::calculated(
            format!("({}*{})", self.text, summed("1", &percent.text, adds)),
            self.counts,
            self.near * (1.0 + by),
            self.digits + percent.digits,
        )
    }

    fn times(self, other: Expression) -> Result<Self, Stop> {
        let counts = match (self.counts, other.counts) {
            (counts, Counts::Nothing) | (Counts::Nothing, counts) => counts,
            (one, two) => named(one.dimension().times(two.dimension()), one, two),
        };
        Expression::calculated(
            format!("({}*{})", self.text, other.text),
            counts,
            self.near * other.near,
            self.digits + other.digits,
        )
    }

    fn over(self, other: Expression) -> Result<Self, Stop> {
        if other.near == 0.0 {
            return Err(Stop::Zero);
        }
        let counts = match (self.counts, other.counts) {
            (counts, Counts::Nothing) => counts,
            (one, two) => named(one.dimension().over(two.dimension()), one, two),
        };
        Expression::calculated(
            format!("({}/{})", self.text, other.text),
            counts,
            self.near / other.near,
            self.digits + other.digits,
        )
    }
}

/// `one` with `other` added, or taken off. The longer comes first: fend reads what
/// follows a + or a - twice, and so sixteen times what is four parentheses deep
/// there, without asking whether to stop.
fn summed(one: &str, other: &str, adds: bool) -> String {
    match (adds, one.len() >= other.len()) {
        (true, true) => format!("({one}+{other})"),
        (true, false) => format!("({other}+{one})"),
        (false, true) => format!("({one}-{other})"),
        (false, false) => format!("((-{other})+{one})"),
    }
}

/// How many parentheses of `text` are in each other.
fn depth(text: &str) -> usize {
    let mut open = 0;
    let depths = text.bytes().map(|b| {
        match b {
            b'(' => open += 1,
            b')' => open -= 1,
            _ => {}
        }
        open
    });
    depths.max().unwrap_or(0)
}

/// What comes before and after the point of `power` where it is a number as it was typed:
/// 1 and 234 of (-1.2340).
fn decimals(power: &str) -> Option<(&str, &str)> {
    let typed = match power.strip_prefix("(-") {
        Some(typed) => typed.strip_suffix(')')?,
        None => power,
    };
    let (whole, decimals) = typed.split_once('.').unwrap_or((typed, ""));
    let is_number = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    (is_number(whole) && is_number(decimals)).then(|| (whole, decimals.trim_end_matches('0')))
}

/// Which root a power with these decimals is to fend: the 4th for 75, as it is 3/4.
/// Nothing for one with more than five, as it is the 64th at least.
fn root(decimals: &str) -> Option<u32> {
    if decimals.len() > 5 {
        return None;
    }
    let under = 10_u32.pow(decimals.len() as u32);
    let (mut shared, mut rest) = (under, format!("0{decimals}").parse().ok()?);
    while rest != 0 {
        (shared, rest) = (rest, shared % rest);
    }
    Some(under / shared)
}

/// `base` to a power with these digits, and about the digits it takes. Fend finds
/// 2^1.234 as the 500th root of 2^617, which takes it a hundred times as long as the
/// tenth roots in 2^1*(2^2*(2^3*(2^4)^0.1)^0.1)^0.1.
fn by_tenth_roots(base: &Expression, whole: &str, decimals: &str) -> String {
    let to = |digits: &str| match digits.trim_start_matches('0') {
        "" => "1".to_owned(),
        digits => format!("{}^{digits}", base.text),
    };
    let mut roots = String::new();
    for place in (0..decimals.len()).rev() {
        roots = format!("*({}{roots})^0.1", to(&decimals[place..=place]));
    }
    format!("({}{roots})", to(whole))
}

/// The unit an answer of `dimension` is shown in when what was typed names none,
/// as in 10 cm * 3 cm. `first` and `second` are what the two of them counted.
fn named(dimension: Dimension, first: Counts, second: Counts) -> Counts {
    let is_by_second = [first, second]
        .iter()
        .any(|counts| matches!(counts, Counts::Unit(unit) if unit.shown == "m/s"));
    let is_first = |dimensions: &[Dimension]| dimensions.contains(&first.dimension());
    let is_small = matches!(first, Counts::Unit(unit)
        if matches!(unit.shown, "mm" | "cm" | "in" | "cm²" | "cm³"));
    let shown = match dimension {
        Dimension::NONE => return Counts::Nothing,
        Dimension::LENGTH if is_by_second => "m",
        Dimension::LENGTH if is_first(&[Dimension::SPEED, Dimension::TIME]) => "km",
        Dimension::LENGTH if is_small => "cm",
        Dimension::LENGTH => "m",
        // 8 L / 100 km is what a car uses, and nothing is that small an area.
        Dimension::AREA if is_first(&[Dimension::VOLUME]) => return Counts::Unnamed(dimension),
        Dimension::AREA if is_small => "cm²",
        Dimension::AREA => "m²",
        Dimension::VOLUME if is_small => "cm³",
        Dimension::VOLUME => "m³",
        Dimension::TIME if is_by_second => "秒",
        Dimension::TIME if is_first(&[Dimension::DATA]) => "分",
        Dimension::TIME => "時間",
        Dimension::DATA => "GB",
        Dimension::SPEED => "km/h",
        Dimension::RATE => "MB/s",
        _ => return Counts::Unnamed(dimension),
    };
    Counts::Unit(Unit::shown_as(shown))
}

/// The unit of a number typed without one after a measurement in `unit`: the 10
/// of 5'10 is in inches.
fn below(unit: &Unit) -> Option<&'static Unit> {
    let shown = match unit.shown {
        "ft" => "in",
        "lb" => "oz",
        "時間" => "分",
        "分" => "秒",
        _ => return None,
    };
    Some(Unit::shown_as(shown))
}

/// A calculation read to its end.
pub struct Calculation {
    expression: Expression,
    target: Option<&'static Unit>,
    /// Whether it has a power of which each step takes fend long.
    pub has_slow_power: bool,
}

impl Calculation {
    /// What to ask fend, and the unit its answer is in. Nothing where there is
    /// nothing to calculate: a number, or a measurement in a unit people use.
    pub fn question(&self) -> Option<(String, Option<&'static Unit>)> {
        let Expression {
            text,
            counts,
            is_calculated,
            ..
        } = &self.expression;
        let unit = match (self.target, counts) {
            (Some(target), _) => target,
            (None, Counts::Nothing) => return is_calculated.then(|| (text.clone(), None)),
            (None, Counts::Unit(unit)) if *is_calculated => unit,
            (None, Counts::Unit(unit)) => Unit::shown_as(unit.alone?),
            (None, Counts::Unnamed(_)) => return None,
        };
        Some((unit.convert(text), Some(unit)))
    }
}

pub fn parse(tokens: &[Token]) -> Result<Calculation, Stop> {
    let mut parser = Parser {
        left: tokens,
        depth: 0,
        has_slow_power: false,
    };
    let expression = parser.sum()?;
    if parser.left.is_empty() {
        return Ok(Calculation {
            expression,
            target: None,
            has_slow_power: parser.has_slow_power,
        });
    }
    let says_to = parser.takes(&Token::Word(Word::To));
    parser.takes(&Token::Word(Word::What));
    let [Token::Unit(target, typed)] = parser.left else {
        return Err(Stop::Order);
    };
    // "10 inch cm" converts too. A t may be the first letter of "to".
    let is_target = says_to || expression.counts != Counts::Nothing && typed != "t";
    if !is_target {
        Err(Stop::Order)
    } else if expression.counts.dimension() != target.dimension {
        Err(Stop::Units)
    } else if target.dimension == Dimension::TEMPERATURE
        && expression.is_calculated
        && expression.counts != Counts::Unit(target)
    {
        // The 10 °C of 30C - 20C are 50 °F as a temperature, and 18 as a difference.
        Err(Stop::Unclear)
    } else {
        Ok(Calculation {
            expression,
            target: Some(target),
            has_slow_power: parser.has_slow_power,
        })
    }
}

struct Parser<'a> {
    left: &'a [Token],
    /// How many parts of the calculation what is left is in.
    depth: usize,
    has_slow_power: bool,
}

impl Parser<'_> {
    fn takes(&mut self, token: &Token) -> bool {
        match self.left.split_first() {
            Some((first, left)) if first == token => {
                self.left = left;
                true
            }
            _ => false,
        }
    }

    fn takes_symbol(&mut self, symbol: char) -> bool {
        self.takes(&Token::Symbol(symbol))
    }

    /// Reads a part inside another one.
    fn inside(
        &mut self,
        part: fn(&mut Self) -> Result<Expression, Stop>,
    ) -> Result<Expression, Stop> {
        if self.depth == DEEPEST {
            return Err(Stop::Size);
        }
        self.depth += 1;
        let read = part(self);
        self.depth -= 1;
        read
    }

    fn sum(&mut self) -> Result<Expression, Stop> {
        let mut sum = self.product()?;
        loop {
            let adds = self.takes_symbol('+');
            if !adds && !self.takes_symbol('-') {
                return Ok(sum);
            }
            let other = self.product()?;
            sum = if other.is_percent && !sum.is_percent {
                sum.changed_by(other, adds)?
            } else if sum.counts.dimension() != other.counts.dimension() {
                return Err(Stop::Units);
            } else if sum.counts != other.counts && sum.counts.dimension() == Dimension::TEMPERATURE
            {
                // 5 °F may be a temperature or a difference, and -15 °C is only the first.
                return Err(Stop::Unclear);
            } else {
                let near = if sum.counts != other.counts {
                    // 1 h - 1 min is not zero.
                    sum.near.abs() + other.near.abs()
                } else if adds {
                    sum.near + other.near
                } else {
                    sum.near - other.near
                };
                Expression::calculated(
                    summed(&sum.text, &other.text, adds),
                    sum.counts,
                    near,
                    sum.digits + other.digits,
                )?
            };
        }
    }

    fn product(&mut self) -> Result<Expression, Stop> {
        let mut product = self.signed()?;
        let mut is_divided = false;
        loop {
            let of = Token::Word(Word::Of);
            product = if product.is_percent && self.takes(&Token::Word(Word::Off)) {
                // 20% off 80
                self.signed()?.changed_by(product, false)?
            } else if product.is_percent && self.takes(&of) {
                // 20% of 80
                self.signed()?.times(product)?
            } else if self.takes(&of) {
                // 80の20%
                let percent = self.signed()?;
                if !percent.is_percent {
                    return Err(Stop::Order);
                }
                self.share(product, percent)?
            } else if self.is_before_parenthesis(&product) {
                if is_divided {
                    // 6/2(1+2) is 9 to some and 1 to others.
                    return Err(Stop::Unclear);
                }
                product.times(self.signed()?)?
            } else if self.takes_symbol('*') {
                let other = self.signed()?;
                self.share(product, other)?
            } else if self.takes_symbol('x') {
                let other = self.signed()?;
                let counted = [product.counts.dimension(), other.counts.dimension()];
                if counted == [Dimension::NONE, Dimension::LENGTH]
                    || counted == [Dimension::LENGTH, Dimension::NONE]
                {
                    // 180×90cm is the size of a desk, and not 16,200 cm.
                    return Err(Stop::Unclear);
                }
                self.share(product, other)?
            } else if self.takes_symbol('/') {
                is_divided = true;
                product.over(self.signed()?)?
            } else {
                return Ok(product);
            };
        }
    }

    /// 2(3+4)
    fn is_before_parenthesis(&self, product: &Expression) -> bool {
        product.counts == Counts::Nothing && self.left.first() == Some(&Token::Symbol('('))
    }

    /// `part` of `whole`, or what is left of it without that part: 80の20%オフ.
    fn share(&mut self, whole: Expression, part: Expression) -> Result<Expression, Stop> {
        if part.is_percent && !whole.is_percent && self.takes(&Token::Word(Word::Off)) {
            whole.changed_by(part, false)
        } else {
            whole.times(part)
        }
    }

    fn signed(&mut self) -> Result<Expression, Stop> {
        if self.takes_symbol('-') {
            let positive = self.inside(Self::signed)?;
            return Ok(Expression {
                text: format!("(-{})", positive.text),
                near: -positive.near,
                ..positive
            });
        }
        if self.takes_symbol('+') {
            return self.inside(Self::signed);
        }
        self.power()
    }

    fn power(&mut self) -> Result<Expression, Stop> {
        let base = self.percent()?;
        if !self.takes_symbol('^') {
            return Ok(base);
        }
        let power = self.inside(Self::signed)?;
        if base.counts != Counts::Nothing || power.counts != Counts::Nothing {
            return Err(Stop::Units);
        }
        if base.near == 0.0 && power.near < 0.0 {
            return Err(Stop::Zero);
        }
        let is_whole = power.near.fract() == 0.0;
        if base.near < 0.0 && !is_whole {
            return Err(Stop::Units);
        }
        if power.near.abs() > LARGEST_POWER {
            return Err(Stop::Size);
        }
        let near = base.near.powf(power.near);
        let mut digits = base.digits * power.near.abs().max(1.0);
        let typed = decimals(&power.text);
        let has_root = typed.map_or(!is_whole, |(_, decimals)| !decimals.is_empty());
        if has_root {
            digits *= ROOT_WORK;
        }
        // Fend raises the base to the 3 of 3/4 before it finds the root.
        let is_easy = |decimals: &str| {
            root(decimals).map(f64::from).is_some_and(|root| {
                root <= SMALL_ROOT && base.digits * power.near.abs() * root <= SMALL_POWER
            })
        };
        let is_easy = typed.is_some_and(|(_, decimals)| is_easy(decimals));
        if let Some((whole, decimals)) = typed
            && has_root
            && !is_easy
            && decimals.len() + depth(&base.text) <= DEEPEST_POWER
        {
            self.has_slow_power |= base.digits > SHORT_DIGITS;
            let text = by_tenth_roots(&base, whole, decimals);
            let text = if power.near < 0.0 {
                format!("(1/{text})")
            } else {
                text
            };
            // The base is written once more for each decimal.
            digits *= decimals.len().saturating_sub(2).max(1) as f64;
            return Expression::calculated(text, Counts::Nothing, near, digits);
        }
        if has_root && !is_easy && power.digits > MOST_ROOT_DIGITS {
            return Err(Stop::Size);
        }
        // One this long may be no whole number and `near` be one all the same.
        let may_have_root = typed.is_none() && power.digits > KNOWN_DIGITS;
        self.has_slow_power |=
            may_have_root || has_root && !is_easy && power.digits >= MOST_ROOT_DIGITS;
        Expression::calculated(
            format!("({}^{})", base.text, power.text),
            Counts::Nothing,
            near,
            digits,
        )
    }

    fn percent(&mut self) -> Result<Expression, Stop> {
        let number = self.value()?;
        if !self.takes(&Token::Percent) {
            return Ok(number);
        }
        if number.counts != Counts::Nothing {
            return Err(Stop::Units);
        }
        Ok(Expression {
            text: format!("({}/100)", number.text),
            near: number.near / 100.0,
            digits: number.digits + 2.0,
            is_percent: true,
            is_calculated: true,
            ..number
        })
    }

    fn value(&mut self) -> Result<Expression, Stop> {
        let (first, left) = self.left.split_first().ok_or(Stop::Order)?;
        self.left = left;
        match first {
            Token::Number(number) => self.number(number),
            Token::Half if matches!(left.first(), Some(Token::Unit(..))) => self.number("0.5"),
            Token::Symbol('(') => self.parenthesis(),
            Token::Root => {
                let number = self.inside(Self::value)?;
                if number.counts != Counts::Nothing || number.near < 0.0 {
                    return Err(Stop::Units);
                }
                Expression::calculated(
                    format!("(sqrt({}))", number.text),
                    Counts::Nothing,
                    number.near.sqrt(),
                    number.digits + ROOT_DIGITS,
                )
            }
            _ => Err(Stop::Order),
        }
    }

    /// What is in a parenthesis, which may be left open at the end.
    fn parenthesis(&mut self) -> Result<Expression, Stop> {
        let mut inside = self.inside(Self::sum)?;
        if !self.takes_symbol(')') && !self.left.is_empty() {
            return Err(Stop::Order);
        }
        inside.is_percent = false;
        // (3+4) cm
        if inside.counts == Counts::Nothing
            && let [Token::Unit(unit, _), left @ ..] = self.left
        {
            self.left = left;
            inside.text = unit.of(&inside.text);
            inside.counts = Counts::Unit(unit);
        }
        Ok(inside)
    }

    /// A number and its unit, if it has one, after its first digits.
    fn number(&mut self, first: &str) -> Result<Expression, Stop> {
        let mut number = Expression {
            text: first.to_owned(),
            counts: Counts::Nothing,
            near: first.parse().map_err(|_| Stop::Size)?,
            digits: first.len() as f64,
            is_percent: false,
            is_calculated: false,
        };
        self.fraction(&mut number)?;
        let [Token::Unit(unit, _), left @ ..] = self.left else {
            return Ok(number);
        };
        self.left = left;
        number.text = unit.of(&number.text);
        number.counts = Counts::Unit(unit);
        // 5 ft 10 in
        let mut last = *unit;
        while let [Token::Number(more), Token::Unit(unit, _), left @ ..] = self.left {
            if !unit.is_part_of(last) {
                return Err(Stop::Units);
            }
            self.left = left;
            last = unit;
            number.add(unit, more);
        }
        // 1時間半
        if self.takes(&Token::Half) {
            number.add(last, "0.5");
            return Ok(number);
        }
        // 5'10
        if let [Token::Number(more), left @ ..] = self.left
            && let Some(unit) = below(last)
        {
            self.left = left;
            number.add(unit, more);
        }
        Ok(number)
    }

    /// Makes `number` the whole fraction where it begins one of a unit: 1/2 inch
    /// and 5 1/2 inch, but not 100 km / 2 h.
    fn fraction(&mut self, number: &mut Expression) -> Result<(), Stop> {
        let (whole, over, under, left) = match self.left {
            [Token::Symbol('/'), Token::Number(under), left @ ..] => {
                (None, number.text.clone(), under, left)
            }
            [
                Token::Number(over),
                Token::Symbol('/'),
                Token::Number(under),
                left @ ..,
            ] => (Some(number.near), over.clone(), under, left),
            _ => return Ok(()),
        };
        let is_of_unit = matches!(left.first(), Some(Token::Unit(..)));
        if !is_of_unit || over.contains('.') || under.contains('.') {
            return Ok(());
        }
        let near = |digits: &str| digits.parse::<f64>().map_err(|_| Stop::Size);
        let part = near(&over)? / near(under)?;
        if !part.is_finite() {
            return Err(Stop::Zero);
        }
        self.left = left;
        number.text = match whole {
            Some(_) => format!("({}+{over}/{under})", number.text),
            None => format!("({over}/{under})"),
        };
        number.near = whole.unwrap_or(0.0) + part;
        number.digits += (over.len() + under.len()) as f64;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_longer_side_of_a_sum_first() {
        assert_eq!(summed("(2*3)", "4", true), "((2*3)+4)");
        assert_eq!(summed("4", "(2*3)", true), "((2*3)+4)");
        assert_eq!(summed("(2*3)", "4", false), "((2*3)-4)");
        assert_eq!(summed("4", "(2*3)", false), "((-(2*3))+4)");
    }
}
