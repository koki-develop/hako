//! From the press of the hotkey to the switch: which window is chosen, whether
//! the list shows, and when it is over. The windows and their order are those of
//! the press, whatever macOS tells meanwhile, or the list would move under the
//! user. Keys come in the order they were pressed. Pure, no Tauri types.

use super::layout::{Direction, Layout, step};
use super::order::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub id: Id,
    pub in_the_dock: bool,
}

/// What macOS or the user did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The key of the hotkey again, back with Shift. `held_down` when it was not
    /// let go since.
    Tab {
        back: bool,
        held_down: bool,
    },
    Arrow {
        direction: Direction,
        held_down: bool,
    },
    /// The modifiers of the hotkey are no longer held.
    LetGo,
    Return,
    Escape,
    Click(Id),
    /// The time to let go without seeing the list is over.
    Waited,
    /// The page has drawn the windows, out of sight.
    Drawn,
    /// The window is gone.
    Closed(Id),
    /// The user went elsewhere: a click outside, another app that comes to the
    /// front by itself, a locked screen.
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Nothing,
    Show,
    /// The page draws it as chosen.
    Choose(Id),
    /// The page draws the windows anew, with that one chosen.
    Draw(Id),
    /// It is over, and the window comes to the front.
    SwitchTo(Id),
    /// It is over, and nothing changes.
    Stop,
}

#[derive(Debug)]
pub struct Session {
    windows: Vec<Id>,
    chosen: usize,
    /// Whether letting go of the modifiers switches. It does not without any, as
    /// when the launcher opened the list.
    held: bool,
    waited: bool,
    drawn: bool,
    shown: bool,
}

impl Session {
    /// The windows are in order, the last one used first. `None` without any.
    /// `in_none` is whether what the user is in is none of them, such as a panel
    /// of an app that has no other window.
    pub fn new(windows: &[Window], in_none: bool, held: bool) -> Option<Session> {
        Some(Session {
            chosen: first_choice(windows, in_none)?,
            windows: windows.iter().map(|window| window.id).collect(),
            held,
            // There is no letting go to wait for.
            waited: !held,
            drawn: false,
            shown: false,
        })
    }

    pub fn windows(&self) -> &[Id] {
        &self.windows
    }

    pub fn chosen(&self) -> Id {
        self.windows[self.chosen]
    }

    /// Whether the list shows.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// `layout` is that of [`Session::windows`]. After [`Do::SwitchTo`] and
    /// [`Do::Stop`] the session is to be dropped.
    pub fn on(&mut self, input: Input, layout: &Layout) -> Do {
        match input {
            Input::Tab { back, held_down } => {
                self.choose(step(self.chosen, self.windows.len(), !back, held_down))
            }
            Input::Arrow {
                direction,
                held_down,
            } => self.choose(layout.neighbour(self.chosen, direction, held_down)),
            Input::LetGo if self.held => Do::SwitchTo(self.chosen()),
            Input::LetGo => Do::Nothing,
            // The key that chose the switcher in the launcher, pressed twice, is not to
            // go to a window nobody has seen.
            Input::Return if self.held || self.shown => Do::SwitchTo(self.chosen()),
            Input::Return => Do::Nothing,
            // It can have closed since the click.
            Input::Click(id) if self.windows.contains(&id) => Do::SwitchTo(id),
            Input::Click(_) => Do::Nothing,
            Input::Escape | Input::Left => Do::Stop,
            Input::Waited => {
                self.waited = true;
                self.show()
            }
            Input::Drawn => {
                self.drawn = true;
                self.show()
            }
            Input::Closed(id) => self.closed(id),
        }
    }

    fn choose(&mut self, to: Option<usize>) -> Do {
        match to {
            Some(to) if to != self.chosen => {
                self.chosen = to;
                Do::Choose(self.chosen())
            }
            _ => Do::Nothing,
        }
    }

    fn show(&mut self) -> Do {
        if self.shown || !self.waited || !self.drawn {
            return Do::Nothing;
        }
        self.shown = true;
        Do::Show
    }

    /// The choice stays, or goes to the next one when it is what closed.
    fn closed(&mut self, id: Id) -> Do {
        let Some(place) = self.windows.iter().position(|other| *other == id) else {
            return Do::Nothing;
        };
        self.windows.remove(place);
        if self.windows.is_empty() {
            return Do::Stop;
        }
        if place < self.chosen {
            self.chosen -= 1;
        }
        self.chosen = self.chosen.min(self.windows.len() - 1);
        Do::Draw(self.chosen())
    }
}

/// The window before the one the user is in, which is the second one: they
/// press the hotkey to leave the first.
fn first_choice(windows: &[Window], in_none: bool) -> Option<usize> {
    match windows {
        [] => None,
        [_] => Some(0),
        _ if in_none => Some(0),
        // The user put both away, and is in neither.
        [first, second, ..] if first.in_the_dock && second.in_the_dock => Some(0),
        _ => Some(1),
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::layout::Size;
    use super::super::order::{Known, Order};
    use super::*;

    const TAB: Input = Input::Tab {
        back: false,
        held_down: false,
    };
    const BACK: Input = Input::Tab {
        back: true,
        held_down: false,
    };

    fn window(id: Id) -> Window {
        Window {
            id,
            in_the_dock: false,
        }
    }

    fn layout(count: usize) -> Layout {
        let window = Size {
            width: 1200.0,
            height: 800.0,
        };
        let display = Size {
            width: 1470.0,
            height: 956.0,
        };
        Layout::of(&vec![window; count], display)
    }

    fn session(count: Id, held: bool) -> Session {
        let windows: Vec<_> = (1..=count).map(window).collect();
        Session::new(&windows, false, held).expect("windows")
    }

    /// What came of the inputs, without the nothings.
    fn run(session: &mut Session, inputs: &[Input]) -> Vec<Do> {
        inputs
            .iter()
            .map(|input| {
                let layout = layout(session.windows().len());
                session.on(*input, &layout)
            })
            .filter(|came| *came != Do::Nothing)
            .collect()
    }

    fn chosen_first(windows: &[Window], in_none: bool) -> Option<Id> {
        Session::new(windows, in_none, true).map(|session| session.chosen())
    }

    #[test]
    fn the_window_before_is_chosen_first() {
        let windows = [1, 2, 3].map(window);
        assert_eq!(chosen_first(&windows, false), Some(2));
        assert_eq!(chosen_first(&windows[..2], false), Some(2));
        assert_eq!(chosen_first(&windows[..1], false), Some(1));
        assert_eq!(chosen_first(&[], false), None);
    }

    #[test]
    fn the_first_is_chosen_when_the_user_is_in_none() {
        let windows = [1, 2, 3].map(window);
        assert_eq!(chosen_first(&windows, true), Some(1));
    }

    #[test]
    fn a_window_put_away_is_passed_over_unless_the_next_is_too() {
        let docked = |id| Window {
            id,
            in_the_dock: true,
        };
        let first = |windows: &[Window]| chosen_first(windows, false);
        assert_eq!(first(&[docked(1), window(2), window(3)]), Some(2));
        assert_eq!(first(&[docked(1), docked(2), window(3)]), Some(1));
        assert_eq!(first(&[window(1), docked(2), window(3)]), Some(2));
    }

    #[test]
    fn letting_go_early_switches_without_showing() {
        let came = run(&mut session(3, true), &[Input::Drawn, Input::LetGo]);
        assert_eq!(came, [Do::SwitchTo(2)]);
    }

    #[test]
    fn every_tab_before_the_list_shows_counts() {
        let came = run(&mut session(4, true), &[TAB, TAB, BACK, Input::LetGo]);
        assert_eq!(
            came,
            [Do::Choose(3), Do::Choose(4), Do::Choose(3), Do::SwitchTo(3)]
        );
    }

    #[test]
    fn shows_once_the_time_is_over_and_the_page_has_drawn() {
        for inputs in [[Input::Waited, Input::Drawn], [Input::Drawn, Input::Waited]] {
            let mut session = session(3, true);
            assert_eq!(run(&mut session, &inputs[..1]), []);
            assert!(!session.shown());
            assert_eq!(run(&mut session, &inputs[1..]), [Do::Show]);
            assert!(session.shown());
            assert_eq!(run(&mut session, &inputs), []);
        }
    }

    #[test]
    fn opened_without_keys_held_it_stays_until_one_is_chosen() {
        let mut session = session(3, false);
        assert_eq!(
            run(
                &mut session,
                &[Input::Drawn, Input::LetGo, TAB, Input::LetGo]
            ),
            [Do::Show, Do::Choose(3)]
        );
        assert_eq!(run(&mut session, &[Input::Return]), [Do::SwitchTo(3)]);
    }

    #[test]
    fn return_chooses_no_window_from_the_launcher_before_the_list_shows() {
        assert_eq!(run(&mut session(3, false), &[Input::Return]), []);
        assert_eq!(
            run(&mut session(3, true), &[Input::Return]),
            [Do::SwitchTo(2)]
        );
    }

    #[test]
    fn tab_goes_round_and_stops_at_the_end_while_held_down() {
        let held = |back| Input::Tab {
            back,
            held_down: true,
        };
        let mut session = session(3, true);
        run(&mut session, &[held(false), held(false), held(false)]);
        assert_eq!(session.chosen(), 3);
        run(&mut session, &[TAB]);
        assert_eq!(session.chosen(), 1);
        run(&mut session, &[held(true)]);
        assert_eq!(session.chosen(), 1);
        run(&mut session, &[BACK]);
        assert_eq!(session.chosen(), 3);
    }

    #[test]
    fn arrows_lead_to_the_neighbours_in_the_layout() {
        let arrow = |direction, held_down| Input::Arrow {
            direction,
            held_down,
        };
        let layout = layout(8);
        let mut session = session(8, true);
        for direction in [Direction::Down, Direction::Left, Direction::Up] {
            let to = layout.neighbour(session.chosen, direction, false);
            session.on(arrow(direction, false), &layout);
            assert_eq!(Some(session.chosen), to);
        }
        session.chosen = 7;
        assert_eq!(
            session.on(arrow(Direction::Right, true), &layout),
            Do::Nothing
        );
        assert_eq!(
            session.on(arrow(Direction::Right, false), &layout),
            Do::Choose(1)
        );
    }

    #[test]
    fn escape_and_leaving_change_nothing_whatever_was_chosen() {
        for end in [Input::Escape, Input::Left] {
            for start in [&[][..], &[TAB], &[Input::Waited, Input::Drawn, TAB]] {
                let mut session = session(4, true);
                run(&mut session, start);
                assert_eq!(run(&mut session, &[end]), [Do::Stop]);
            }
        }
    }

    #[test]
    fn a_click_switches_to_that_window() {
        let mut session = session(4, true);
        run(&mut session, &[Input::Waited, Input::Drawn]);
        assert_eq!(run(&mut session, &[Input::Click(9)]), []);
        assert_eq!(run(&mut session, &[Input::Click(4)]), [Do::SwitchTo(4)]);
    }

    #[test]
    fn a_window_that_closes_leaves_the_others_as_they_are() {
        // Which closes, and what is chosen then, with 2 of 1, 2 and 3 chosen.
        for (closed, chosen, left) in [(1, 2, [2, 3]), (2, 3, [1, 3]), (3, 2, [1, 2])] {
            let mut session = session(3, true);
            let came = run(&mut session, &[Input::Closed(closed)]);
            assert_eq!(came, [Do::Draw(chosen)]);
            assert_eq!(session.windows(), left);
            assert_eq!(run(&mut session, &[Input::LetGo]), [Do::SwitchTo(chosen)]);
        }
    }

    #[test]
    fn the_last_window_that_closes_ends_it() {
        let mut session = session(2, true);
        assert_eq!(
            run(
                &mut session,
                &[Input::Closed(9), Input::Closed(2), Input::Closed(1)]
            ),
            [Do::Draw(1), Do::Stop]
        );
    }

    /// The user goes from 1 to 2 and presses again at once. What macOS tells of
    /// the first switch comes before, amid or after what they do then, and changes
    /// neither the list they see nor where they get to.
    #[test]
    fn what_macos_tells_late_changes_no_second_switch() {
        const BEFORE: i32 = 10;
        const APP: i32 = 20;
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Event {
            Press,
            Key(Input),
            /// The app of 2 is in front.
            InFront,
            /// It says that 2 has the keyboard.
            Used,
        }
        let ways = [
            (vec![Input::LetGo], Do::SwitchTo(1)),
            (
                vec![Input::Drawn, Input::Waited, Input::LetGo],
                Do::SwitchTo(1),
            ),
            (vec![Input::Drawn, Input::Waited, Input::Escape], Do::Stop),
            (vec![TAB, Input::LetGo], Do::SwitchTo(3)),
            (
                vec![Input::Waited, Input::Drawn, TAB, TAB, BACK, Input::Return],
                Do::SwitchTo(3),
            ),
        ];
        for (keys, ends) in ways {
            let user: Vec<_> = [Event::Press]
                .into_iter()
                .chain(keys.into_iter().map(Event::Key))
                .collect();
            let told = [[Event::InFront, Event::Used], [Event::Used, Event::InFront]];
            for events in told.iter().flat_map(|told| merges(&user, told)) {
                let start = Instant::now();
                let mut order = Order::default();
                order.began(vec![1, 2, 3, 4]);
                order.asked(2, APP, start);
                let mut in_front = BEFORE;
                let mut session = None;
                let mut at_press = Vec::new();
                let mut end = Do::Nothing;
                for (passed, event) in (1..).zip(&events) {
                    let now = start + Duration::from_millis(5 * passed);
                    match event {
                        Event::InFront => {
                            // Another app would end the session (`Input::Left`).
                            assert!(order.is_ours(APP, now), "{events:?}");
                            in_front = APP;
                        }
                        Event::Used => order.used(2, APP, Known::Told, now),
                        Event::Press => {
                            let mut windows = [4, 3, 2, 1].map(window);
                            order.sort(&mut windows, |window| window.id, Some(in_front), now);
                            at_press = windows.iter().map(|window| window.id).collect();
                            session = Session::new(&windows, false, true);
                        }
                        Event::Key(input) => {
                            let session = session.as_mut().expect("pressed");
                            end = session.on(*input, &layout(4));
                            assert_eq!(session.windows(), at_press, "{events:?}");
                        }
                    }
                }
                if events[0] == Event::Press {
                    // Nothing says that 2 took the keyboard. A switch that failed
                    // looks the same, so they get there once more.
                    assert_eq!(at_press, [1, 2, 3, 4]);
                } else {
                    assert_eq!(at_press, [2, 1, 3, 4], "{events:?}");
                    assert_eq!(end, ends, "{events:?}");
                }
            }
        }
    }

    /// Every way in which two rows of events can come together.
    fn merges<T: Copy>(a: &[T], b: &[T]) -> Vec<Vec<T>> {
        let (Some((first_a, rest_a)), Some((first_b, rest_b))) = (a.split_first(), b.split_first())
        else {
            return vec![[a, b].concat()];
        };
        let with = |first: &T, rest: Vec<Vec<T>>| {
            rest.into_iter()
                .map(|row| [&[*first][..], &row].concat())
                .collect::<Vec<_>>()
        };
        [
            with(first_a, merges(rest_a, b)),
            with(first_b, merges(a, rest_b)),
        ]
        .concat()
    }
}
