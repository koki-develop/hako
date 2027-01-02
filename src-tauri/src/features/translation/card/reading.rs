//! What the app in front has selected, and where that is from then on. The app answers itself
//! and can take its time, so all of it is on a thread of its own, which ends with the card.

mod platform;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use super::following::Following;
use super::showing::Text;
use crate::support::placement::{Frame, Point};
pub use platform::app_in_front;

/// How often the text is looked at while the app is in front, for what nobody tells of: the
/// keys scroll too, and another tab can come.
const LOOKS_EVERY: Duration = Duration::from_millis(250);

/// How often while it may move, which is as often as most displays draw.
const LOOKS_AT_ONCE: Duration = Duration::from_millis(16);

/// How long it may move on after the wheel was turned.
const MOVES_ON: Duration = Duration::from_millis(600);

/// A text that is selected in an app.
#[derive(Clone, Debug, PartialEq)]
pub struct Selected {
    /// The number of the process of the app.
    pub process: i32,
    pub text: String,
    /// Where it is on the displays, as much of it as is in sight, or where the user is when
    /// the app does not tell.
    pub at: Frame,
}

/// What the thread tells.
#[derive(Debug, PartialEq)]
pub enum Told {
    /// What is selected, once. Nothing when there is no text to translate.
    Found(Option<Selected>),
    /// Where the text is now.
    Text(Text),
    /// Whether the app has the keyboard, and not one that is over it, as Spotlight.
    HasKeyboard(bool),
    /// A key was pressed in an app that does not tell of what is selected in it.
    Typed,
    /// The text, and the card with it, is that far from where it was at first.
    Moved(Point),
    /// Whether the text is where the user can write, once the app says so.
    InField(bool),
    /// How replacing it ended.
    Replaced(Replaced),
    /// The user pressed something outside the card, which neither scrolled nor moved the text.
    Pressed,
}

/// What came of replacing the text.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Replaced {
    /// The other one is there, and ends in the frame, where the app tells. Its field begins
    /// that much higher than before: that of a chat grows up.
    With {
        end: Option<Frame>,
        went_up: f64,
    },
    Not,
    /// Something else is selected by then, and nothing was pasted.
    Gone,
}

/// What the thread is asked.
enum Ask {
    /// The app went out of sight, or came back.
    Rest(bool),
    Down(Point),
    Up,
    Typed,
    /// The wheel was turned at the point, by that many points.
    Turned(Point, f64),
    Replace(String),
    TakeBack,
}

/// The app in front, whose text a card is on.
trait App {
    /// What is selected in it. It can take seconds the first time.
    fn find(&mut self) -> Option<Selected>;

    /// Whether it gets the keys. An app over it can, without being in front.
    fn has_keyboard(&self) -> bool;

    /// What became of the text since.
    fn look(&mut self) -> Look;

    /// Whether what moves the text on is at the point, such as a scroll bar.
    fn scrolls_at(&self, point: Point) -> bool;

    /// Whether the wheel scrolls the text there, in an app that tells of that late.
    fn is_late_at(&self, point: Point) -> bool;

    /// Whether the user can write where the text is. None while the app does not say.
    fn is_in_field(&self) -> Option<bool>;

    /// Puts another text in the place of what is selected. Once the app was to paste it, what
    /// is looked at is the field that it is in, whether it got there or not.
    fn replace(&mut self, with: &str) -> Replaced;

    /// Has the app undo that, if the keys are still for the field.
    fn take_back(&mut self);
}

/// What became of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Look {
    /// It is there, in the frame, as far as the app tells of what is out of sight. None of it
    /// is in sight when there is no frame.
    At(Option<Frame>),
    /// Something else is selected, or nothing.
    Gone,
    /// The app does not tell of what is selected in it.
    Untold,
}

/// Whether they are the same text, which an app can copy with other spaces and lines than
/// it says it with.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn is_same(one: &str, other: &str) -> bool {
    let letters = |text: &str| text.split_whitespace().collect::<String>();
    letters(one) == letters(other)
}

/// Tells of the text, and ends once it is dropped.
pub struct Reader(Sender<Ask>);

impl Reader {
    /// Whether the text is not to be looked at, as its app is not in front.
    pub fn rest(&self, rests: bool) {
        self.ask(Ask::Rest(rests));
    }

    /// The user holds down what is at the point.
    pub fn pressed(&self, at: Point) {
        self.ask(Ask::Down(at));
    }

    pub fn let_go(&self) {
        self.ask(Ask::Up);
    }

    /// The user pressed a key in the app.
    pub fn typed(&self) {
        self.ask(Ask::Typed);
    }

    pub fn turned(&self, at: Point, by: f64) {
        self.ask(Ask::Turned(at, by));
    }

    pub fn replace(&self, with: String) {
        self.ask(Ask::Replace(with));
    }

    /// The last that is asked of it.
    pub fn take_back(&self) {
        self.ask(Ask::TakeBack);
    }

    fn ask(&self, ask: Ask) {
        // The text is gone when it fails, and the card about to go.
        let _ = self.0.send(ask);
    }
}

/// Finds what is selected in the app, and tells of it from then on.
pub fn start(app: &AppHandle, process: i32, tell: impl Fn(Told) + Send + 'static) -> Reader {
    let (ask, asked) = channel();
    let app = app.clone();
    thread::spawn(move || follow(&mut platform::Front::new(app, process), &asked, &tell));
    Reader(ask)
}

fn follow(app: &mut impl App, asked: &Receiver<Ask>, tell: &impl Fn(Told)) {
    let found = app.find();
    let is_found = found.is_some();
    tell(Told::Found(found));
    if !is_found {
        return;
    }
    let mut rests = false;
    // What the user holds down, with where the text was then.
    let mut held: Option<(Look, bool)> = None;
    let mut last = Text::InSight;
    let mut going = Going::default();
    // Whether the user had the text replaced, or that failed.
    let mut is_over = false;
    // It can go on while the card is made.
    going.saw(app.look());
    let mut has_keyboard = true;
    let mut in_field = app.is_in_field();
    if let Some(is) = in_field {
        tell(Told::InField(is));
    }
    loop {
        let ask = if rests {
            asked.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            asked.recv_timeout(if held.is_some() || going.is_on() {
                LOOKS_AT_ONCE
            } else {
                LOOKS_EVERY
            })
        };
        let ask = match ask {
            Ok(ask) => Some(ask),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let mut is_pressed = false;
        match ask {
            Some(Ask::Rest(now)) => rests = now,
            Some(Ask::Down(at)) => {
                held = Some((app.look(), app.scrolls_at(at)));
                continue;
            }
            Some(Ask::Up) => is_pressed = held.is_some(),
            // They are for another app.
            Some(Ask::Typed | Ask::Turned(..)) if rests => continue,
            Some(Ask::Replace(with)) => {
                let replaced = app.replace(&with);
                tell(Told::Replaced(replaced));
                match replaced {
                    Replaced::Gone => return,
                    Replaced::Not | Replaced::With { .. } => {}
                }
                is_over = true;
                going = Going::default();
            }
            Some(Ask::TakeBack) => {
                app.take_back();
                return;
            }
            // The user is done with the button that takes it back, or knows that it failed.
            Some(Ask::Typed) if is_over => {
                tell(Told::Text(Text::Gone));
                return;
            }
            Some(Ask::Typed) if app.look() == Look::Untold => {
                tell(Told::Typed);
                continue;
            }
            Some(Ask::Turned(at, by)) => {
                going.turned(app, at, by);
                // They come faster than an app answers.
                if going.looked.is_some_and(|at| at.elapsed() < LOOKS_AT_ONCE) {
                    going.tell(tell);
                    continue;
                }
            }
            Some(Ask::Typed) | None => {}
        }
        if rests && !is_pressed {
            continue;
        }
        if !going.is_on() && app.has_keyboard() != has_keyboard {
            has_keyboard = !has_keyboard;
            tell(Told::HasKeyboard(has_keyboard));
        }
        let look = app.look();
        going.saw(look);
        if in_field.is_none() {
            in_field = app.is_in_field();
            if let Some(is) = in_field {
                tell(Told::InField(is));
            }
        }
        if is_pressed
            && let Some((before, scrolled)) = held.take()
            && !scrolled
            && look == before
        {
            tell(Told::Pressed);
            continue;
        }
        going.tell(tell);
        let text = match look {
            Look::At(Some(_)) | Look::Untold => Text::InSight,
            Look::At(None) => Text::OutOfSight,
            Look::Gone => Text::Gone,
        };
        if text != last {
            tell(Told::Text(text));
            last = text;
        }
        if text == Text::Gone {
            return;
        }
    }
}

/// The card going with the text.
#[derive(Default)]
struct Going {
    following: Option<Following>,
    told: Point,
    looked: Option<Instant>,
    /// When the wheel was turned last, and where, with whether the app tells of that late.
    turned: Option<(Instant, Point, bool)>,
}

impl Going {
    fn is_on(&self) -> bool {
        self.turned.is_some_and(|(at, ..)| at.elapsed() < MOVES_ON)
    }

    fn turned(&mut self, app: &impl App, point: Point, by: f64) {
        // Asked once for all the turns that are one to the user.
        let is_late = match self.turned {
            Some((_, before, is_late)) if before == point && self.is_on() => is_late,
            _ => app.is_late_at(point),
        };
        let now = Instant::now();
        self.turned = Some((now, point, is_late));
        if is_late && let Some(following) = &mut self.following {
            following.turned(by, now);
        }
    }

    fn saw(&mut self, look: Look) {
        self.looked = Some(Instant::now());
        if let Look::At(Some(at)) = look {
            let following = self.following.get_or_insert_with(|| Following::new(at));
            following.is_at(at);
        }
    }

    fn tell(&mut self, tell: &impl Fn(Told)) {
        let Some(following) = &mut self.following else {
            return;
        };
        let by = following.by(Instant::now());
        if by != self.told {
            self.told = by;
            tell(Told::Moved(by));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    const AT: Frame = Frame {
        x: 10.0,
        y: 20.0,
        width: 300.0,
        height: 40.0,
    };
    const BAR: Point = Point { x: 900.0, y: 1.0 };
    const ELSEWHERE: Point = Point { x: 5.0, y: 1.0 };

    /// An app whose text is where each look finds it, in turn.
    struct Fake {
        looks: Vec<Look>,
        in_field: Option<bool>,
        has_keyboard: bool,
        replaced: Replaced,
        is_taken_back: bool,
    }

    impl App for Fake {
        fn find(&mut self) -> Option<Selected> {
            Some(Selected {
                process: 1,
                text: "See you.".into(),
                at: AT,
            })
        }

        fn has_keyboard(&self) -> bool {
            self.has_keyboard
        }

        fn look(&mut self) -> Look {
            self.looks.remove(0)
        }

        fn scrolls_at(&self, point: Point) -> bool {
            point == BAR
        }

        fn is_late_at(&self, _: Point) -> bool {
            true
        }

        fn is_in_field(&self) -> Option<bool> {
            self.in_field
        }

        fn replace(&mut self, _with: &str) -> Replaced {
            self.replaced
        }

        fn take_back(&mut self) {
            self.is_taken_back = true;
        }
    }

    /// What is told when this is asked, one after another, until the card is closed.
    fn told(looks: &[Look], asks: Vec<Ask>) -> Vec<Told> {
        told_of(true, None, looks, asks)
    }

    fn told_of(
        has_keyboard: bool,
        in_field: Option<bool>,
        looks: &[Look],
        asks: Vec<Ask>,
    ) -> Vec<Told> {
        told_by(&mut fake(has_keyboard, in_field, looks), asks)
    }

    fn fake(has_keyboard: bool, in_field: Option<bool>, looks: &[Look]) -> Fake {
        Fake {
            // The first look is at once.
            looks: [&[THERE], looks].concat(),
            in_field,
            has_keyboard,
            replaced: Replaced::Not,
            is_taken_back: false,
        }
    }

    fn told_by(app: &mut Fake, asks: Vec<Ask>) -> Vec<Told> {
        let (ask, asked) = channel();
        for one in asks {
            ask.send(one).unwrap();
        }
        let told = RefCell::<Vec<Told>>::default();
        let left = Cell::new(Some(ask));
        let tell = |one| {
            // All was asked already.
            left.take();
            told.borrow_mut().push(one);
        };
        follow(app, &asked, &tell);
        let mut told = told.into_inner();
        assert!(matches!(told.remove(0), Told::Found(Some(_))));
        told
    }

    const THERE: Look = Look::At(Some(AT));
    const HIDDEN: Look = Look::At(None);

    fn moved() -> Look {
        Look::At(Some(Frame { y: 90.0, ..AT }))
    }

    #[test]
    fn a_press_that_moves_nothing_is_outside() {
        let press = |at| vec![Ask::Down(at), Ask::Up];
        assert_eq!(told(&[THERE, THERE], press(ELSEWHERE)), [Told::Pressed]);
        // The window was moved, or the text scrolled.
        assert_eq!(told(&[moved(), THERE], press(ELSEWHERE)), []);
        assert_eq!(told(&[THERE, THERE], press(BAR)), []);
        assert_eq!(
            told(&[THERE, Look::Gone], press(ELSEWHERE)),
            [Told::Text(Text::Gone)]
        );
        assert_eq!(
            told(&[Look::Untold, Look::Untold], press(ELSEWHERE)),
            [Told::Pressed]
        );
    }

    #[test]
    fn tells_when_the_text_goes_out_of_sight_and_comes_back() {
        let looks = [HIDDEN, HIDDEN, HIDDEN, HIDDEN, THERE, THERE];
        let asks = vec![Ask::Typed, Ask::Typed, Ask::Typed];
        assert_eq!(
            told(&looks, asks),
            [Told::Text(Text::OutOfSight), Told::Text(Text::InSight)]
        );
    }

    #[test]
    fn tells_how_far_the_text_went() {
        let down = Told::Moved(Point { x: 0.0, y: 70.0 });
        assert_eq!(
            told(
                &[THERE, THERE, moved(), moved()],
                vec![Ask::Typed, Ask::Typed]
            ),
            [down]
        );
        let ahead = Told::Moved(Point { x: 0.0, y: -6.0 });
        assert_eq!(
            told(
                &[THERE, THERE],
                vec![Ask::Typed, Ask::Turned(ELSEWHERE, -6.0)]
            ),
            [ahead]
        );
    }

    fn replace() -> Ask {
        Ask::Replace("Bis morgen.".into())
    }

    /// An app in which the text is replaced, and the other one is where each look finds it.
    fn replacing(replaced: Replaced, looks: &[Look]) -> Fake {
        Fake {
            replaced,
            ..fake(true, Some(true), looks)
        }
    }

    const REPLACED: Replaced = Replaced::With {
        end: Some(AT),
        went_up: 0.0,
    };

    #[test]
    fn goes_by_the_field_once_another_text_is_there_until_a_key_is_pressed() {
        let mut app = replacing(REPLACED, &[THERE, THERE, moved()]);
        assert_eq!(
            told_by(&mut app, vec![Ask::Typed, replace(), Ask::Typed]),
            [
                Told::InField(true),
                Told::Replaced(REPLACED),
                Told::Text(Text::Gone)
            ]
        );
        assert!(!app.is_taken_back);
    }

    #[test]
    fn has_the_app_take_it_back_and_ends() {
        let mut app = replacing(REPLACED, &[THERE]);
        assert_eq!(
            told_by(&mut app, vec![replace(), Ask::TakeBack]),
            [Told::InField(true), Told::Replaced(REPLACED)]
        );
        assert!(app.is_taken_back);
    }

    #[test]
    fn stays_after_a_failure_until_a_key_is_pressed_but_not_once_something_else_is_selected() {
        let mut app = replacing(Replaced::Not, &[THERE]);
        assert_eq!(
            told_by(&mut app, vec![replace(), Ask::Typed]),
            [
                Told::InField(true),
                Told::Replaced(Replaced::Not),
                Told::Text(Text::Gone)
            ]
        );
        let mut app = replacing(Replaced::Gone, &[]);
        assert_eq!(
            told_by(&mut app, vec![replace(), Ask::Typed]),
            [Told::InField(true), Told::Replaced(Replaced::Gone)]
        );
    }

    #[test]
    fn a_key_ends_it_only_in_an_app_that_does_not_tell_of_its_text() {
        assert_eq!(told(&[Look::Untold], vec![Ask::Typed]), [Told::Typed]);
        assert_eq!(told(&[THERE, THERE], vec![Ask::Typed]), []);
    }

    #[test]
    fn tells_once_that_another_app_has_the_keys() {
        assert_eq!(
            told_of(false, None, &[THERE; 4], vec![Ask::Typed, Ask::Typed]),
            [Told::HasKeyboard(false)]
        );
    }

    #[test]
    fn a_text_is_the_same_whatever_is_between_its_words() {
        assert!(is_same("See you.\n\nKoki", "See you.\u{a0}Koki\n"));
        assert!(!is_same("See you.", "See you"));
    }

    #[test]
    fn hears_nothing_of_the_keys_of_another_app() {
        let asks = vec![Ask::Rest(true), Ask::Typed, Ask::Turned(ELSEWHERE, -6.0)];
        assert_eq!(told(&[], asks), []);
    }

    /// The press that brought another app to the front is over once the app rests.
    #[test]
    fn hears_of_the_end_of_a_press_while_it_rests() {
        let asks = vec![Ask::Down(ELSEWHERE), Ask::Rest(true), Ask::Up];
        assert_eq!(told(&[THERE, THERE], asks), [Told::Pressed]);
    }
}
