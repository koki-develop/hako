//! What the app in front has selected, and where that is from then on. The app answers itself
//! and can take its time, so all of it is on a thread of its own, which ends with the card.

mod platform;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use tauri::AppHandle;

use super::showing::Text;
use crate::support::placement::{Frame, Point};
pub use platform::app_in_front;

/// How often the text is looked at while the app is in front, for what nobody tells of: the
/// keys scroll too, and another tab can come.
const LOOKS_EVERY: Duration = Duration::from_millis(250);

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
    /// The user pressed something outside the card, which neither scrolled nor moved the text.
    Pressed,
}

/// What the thread is asked.
enum Ask {
    /// The app went out of sight, or came back.
    Rest(bool),
    Down(Point),
    Up,
    Typed,
}

/// The app in front, whose text a card is on.
trait App {
    /// What is selected in it. It can take seconds the first time.
    fn find(&mut self) -> Option<Selected>;

    /// What became of the text since.
    fn look(&mut self) -> Look;

    /// Whether what moves the text on is at the point, such as a scroll bar.
    fn scrolls_at(&self, point: Point) -> bool;
}

/// What became of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Look {
    /// It is there, and all of it that is in sight is in the frame. None of it is when there
    /// is no frame.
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
    loop {
        let ask = if rests {
            asked.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            asked.recv_timeout(LOOKS_EVERY)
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
            // What was selected gives way to what is typed, which such an app does not tell.
            Some(Ask::Typed) if app.look() == Look::Untold => {
                tell(Told::Text(Text::Gone));
                return;
            }
            Some(Ask::Typed) | None => {}
        }
        if rests && !is_pressed {
            continue;
        }
        let look = app.look();
        if is_pressed
            && let Some((before, scrolled)) = held.take()
            && !scrolled
            && look == before
        {
            tell(Told::Pressed);
            continue;
        }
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
    }

    impl App for Fake {
        fn find(&mut self) -> Option<Selected> {
            Some(Selected {
                process: 1,
                text: "See you.".into(),
                at: AT,
            })
        }

        fn look(&mut self) -> Look {
            self.looks.remove(0)
        }

        fn scrolls_at(&self, point: Point) -> bool {
            point == BAR
        }
    }

    /// What is told when this is asked, one after another, until the card is closed.
    fn told(looks: &[Look], asks: Vec<Ask>) -> Vec<Told> {
        let (ask, asked) = channel();
        for one in asks {
            ask.send(one).unwrap();
        }
        let told = RefCell::<Vec<Told>>::default();
        let left = Cell::new(Some(ask));
        let mut app = Fake {
            looks: looks.to_vec(),
        };
        let tell = |one| {
            // All was asked already.
            left.take();
            told.borrow_mut().push(one);
        };
        follow(&mut app, &asked, &tell);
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
        assert_eq!(told(&[THERE, moved()], press(ELSEWHERE)), []);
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
    fn a_key_ends_it_only_in_an_app_that_does_not_tell_of_its_text() {
        assert_eq!(
            told(&[Look::Untold], vec![Ask::Typed]),
            [Told::Text(Text::Gone)]
        );
        assert_eq!(told(&[THERE, THERE], vec![Ask::Typed]), []);
    }

    #[test]
    fn a_text_is_the_same_whatever_is_between_its_words() {
        assert!(is_same("See you.\n\nKoki", "See you.\u{a0}Koki\n"));
        assert!(!is_same("See you.", "See you"));
    }

    /// The press that brought another app to the front is over once the app rests.
    #[test]
    fn hears_of_the_end_of_a_press_while_it_rests() {
        let asks = vec![Ask::Down(ELSEWHERE), Ask::Rest(true), Ask::Up];
        assert_eq!(told(&[THERE, THERE], asks), [Told::Pressed]);
    }
}
