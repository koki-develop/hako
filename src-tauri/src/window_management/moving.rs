//! How a window is moved. macOS keeps a window from getting larger than what is left
//! of its display beside it, and an app has sizes of its own, so what was written is
//! read again, and what came of it decides what is written next. Nothing here asks
//! macOS anything: that goes through [`Window`].

use super::target::{
    self, Place, Screen, Side, corner, has_corner, has_size, is_near, is_same, target,
};
use crate::placement::{Frame, Point};

/// Why a window did not get where it was to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Stays {
    /// Hako itself is in front, which accessibility cannot move.
    BehindHako,
    /// macOS does not let Hako control apps.
    NotAllowed,
    /// Its app took too long to answer. It may be on the way.
    NoAnswer,
    NoWindow,
    /// A sheet, or something else an app has the keyboard in.
    NotAWindow,
    FullScreen,
    /// Its app does not let it be moved.
    Fixed,
    /// It cannot fill the display, as its size does not change.
    FixedSize,
    /// macOS lists no display.
    NoScreen,
    /// The app did not take it, or did not say what was asked.
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Now,
    /// It was there.
    Before,
}

/// The window of another app, which has a second to answer each time.
pub trait Window: PartialEq {
    fn is_a_window(&self) -> Result<bool, Stays>;
    fn is_full_screen(&self) -> Result<bool, Stays>;
    fn can_move(&self) -> Result<bool, Stays>;
    fn can_change_size(&self) -> Result<bool, Stays>;
    fn frame(&self) -> Result<Frame, Stays>;
    fn move_to(&self, corner: Point) -> Result<(), Stays>;
    /// An app that does not take the size leaves the window as it is.
    fn resize(&self, width: f64, height: f64) -> Result<(), Stays>;
    /// Whether assistive technology has the app say more of itself. Such an app can
    /// move its windows slowly, and stop halfway.
    fn is_talkative(&self) -> Result<bool, Stays>;
    fn make_talkative(&self, on: bool) -> Result<(), Stays>;
}

/// What the display is like at the moment.
pub struct Around {
    pub screens: Vec<Screen>,
    pub stage_list: Option<Side>,
}

/// The last window that was moved, and how that ended.
struct Last<W> {
    window: W,
    place: Place,
    target: Frame,
    ended: Frame,
}

/// Moves one window at a time. Sent to the same place again, a window stays as it is,
/// also one that did not get the size it was to have.
pub struct Mover<W> {
    last: Option<Last<W>>,
}

impl<W: Window> Mover<W> {
    pub const fn new() -> Self {
        Self { last: None }
    }

    pub fn send(&mut self, window: W, place: Place, around: &Around) -> Result<Moved, Stays> {
        let last = self.last.take();
        if !window.is_a_window()? {
            return Err(Stays::NotAWindow);
        }
        if window.is_full_screen()? {
            return Err(Stays::FullScreen);
        }
        if !window.can_move()? {
            return Err(Stays::Fixed);
        }
        let resizes = window.can_change_size()?;
        if !resizes && place == Place::Maximized {
            return Err(Stays::FixedSize);
        }
        let before = window.frame()?;
        let area =
            target::area_for(before, &around.screens, around.stage_list).ok_or(Stays::NoScreen)?;
        let target = target(place, area);
        if let Some(last) = last
            && last.place == place
            && is_same(last.target, target)
            && last.window == window
            && is_same(last.ended, before)
        {
            self.last = Some(last);
            return Ok(Moved::Before);
        }
        let ended = quietly(&window, || {
            Way {
                window: &window,
                target,
                area,
            }
            .go(before, resizes)
        })?;
        // The app took what was written, and did nothing with it.
        let corner = corner(ended.width, ended.height, target, area);
        if is_same(ended, before) && !has_corner(ended, corner) {
            return Err(Stays::Refused);
        }
        self.last = Some(Last {
            window,
            place,
            target,
            ended,
        });
        Ok(if is_same(ended, before) {
            Moved::Before
        } else {
            Moved::Now
        })
    }
}

/// Does `work` while the app says no more of itself than usual, and has it as it was
/// afterwards, however that ended.
fn quietly<T>(window: &impl Window, work: impl FnOnce() -> Result<T, Stays>) -> Result<T, Stays> {
    if !window.is_talkative()? {
        return work();
    }
    // One that did not answer, or refused, may have done it all the same.
    let done = match window.make_talkative(false) {
        Ok(()) | Err(Stays::Refused) => work(),
        Err(error) => Err(error),
    };
    match window.make_talkative(true) {
        Ok(()) => {}
        Err(Stays::Refused) if window.is_talkative() == Ok(true) => {}
        Err(error) => {
            log::error!(
                "an app was left with less for assistive technology than it had: {error:?}"
            );
        }
    }
    done
}

/// From where a window is to where it goes.
struct Way<'a, W> {
    window: &'a W,
    target: Frame,
    area: Frame,
}

impl<W: Window> Way<'_, W> {
    /// Gives the frame the window has in the end.
    fn go(&self, before: Frame, resizes: bool) -> Result<Frame, Stays> {
        if is_same(before, self.target) {
            return Ok(before);
        }
        if !resizes {
            return self.put(before);
        }
        // The size goes first, as Rectangle has it. A tall window moved to the bottom half
        // would reach under the Dock, and macOS then takes it down to the end of the display
        // when it is to end a point below where its app has the Dock begin.
        let mut now = before;
        if !has_size(now, self.target) {
            self.resize()?;
            now = self.window.frame()?;
        }
        // What it lacks may be for where it is, and it gets that once it is there.
        now = self.put(Frame {
            width: now.width.max(self.target.width),
            height: now.height.max(self.target.height),
            ..now
        })?;
        if !has_size(now, self.target) {
            self.resize()?;
            now = self.window.frame()?;
        }
        // One that reached under the Dock from the start is taken down there as well. It
        // is not once its bottom was above that.
        if now.height > self.target.height && !is_near(now.height, self.target.height) {
            self.window
                .resize(self.target.width, self.target.height / 2.0)?;
            self.resize()?;
            now = self.window.frame()?;
        }
        self.put(now)
    }

    fn resize(&self) -> Result<(), Stays> {
        self.window.resize(self.target.width, self.target.height)
    }

    /// Moves a window of the size of `now` to its corner, and gives its frame then.
    fn put(&self, now: Frame) -> Result<Frame, Stays> {
        let corner = corner(now.width, now.height, self.target, self.area);
        if has_corner(now, corner) {
            return self.window.frame();
        }
        self.window.move_to(corner)?;
        self.window.frame()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;
    use crate::window_management::target::is_near;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Did {
        Size(f64, f64),
        Corner(f64, f64),
        Talkative(bool),
    }

    /// What an app allows its window.
    #[derive(Clone, Copy)]
    struct Limits {
        least: (f64, f64),
        most: (f64, f64),
        /// Its size grows by these, as the one of a terminal does.
        step: (f64, f64),
    }

    const ANY: Limits = Limits {
        least: (100.0, 60.0),
        most: (9999.0, 9999.0),
        step: (1.0, 1.0),
    };

    #[derive(Clone)]
    struct Fake(Rc<State>);

    struct State {
        number: u32,
        frame: Cell<Frame>,
        area: Frame,
        limits: Limits,
        /// Whether macOS keeps it inside the area as it gets larger.
        is_kept_in: bool,
        /// Whether its app has the Dock begin a point higher than it does.
        is_behind: bool,
        is_a_window: bool,
        is_full_screen: bool,
        moves: bool,
        resizes: bool,
        is_talkative: Cell<bool>,
        /// Whether it takes none of what is written.
        refuses: bool,
        did: RefCell<Vec<Did>>,
        /// How many more times its app answers.
        answers: Cell<usize>,
    }

    fn state(frame: Frame) -> State {
        State {
            number: 1,
            frame: Cell::new(frame),
            area: AREA,
            limits: ANY,
            is_kept_in: true,
            is_behind: false,
            is_a_window: true,
            is_full_screen: false,
            moves: true,
            resizes: true,
            is_talkative: Cell::new(false),
            refuses: false,
            did: RefCell::default(),
            answers: Cell::new(usize::MAX),
        }
    }

    impl PartialEq for Fake {
        fn eq(&self, other: &Self) -> bool {
            self.0.number == other.0.number
        }
    }

    impl Fake {
        fn answer<T>(&self, answer: T) -> Result<T, Stays> {
            let left = self.0.answers.get();
            if left == 0 {
                return Err(Stays::NoAnswer);
            }
            self.0.answers.set(left - 1);
            Ok(answer)
        }

        fn did(&self, did: Did) {
            self.0.did.borrow_mut().push(did);
        }
    }

    impl Window for Fake {
        fn is_a_window(&self) -> Result<bool, Stays> {
            self.answer(self.0.is_a_window)
        }

        fn is_full_screen(&self) -> Result<bool, Stays> {
            self.answer(self.0.is_full_screen)
        }

        fn can_move(&self) -> Result<bool, Stays> {
            self.answer(self.0.moves)
        }

        fn can_change_size(&self) -> Result<bool, Stays> {
            self.answer(self.0.resizes)
        }

        fn frame(&self) -> Result<Frame, Stays> {
            self.answer(self.0.frame.get())
        }

        fn move_to(&self, corner: Point) -> Result<(), Stays> {
            self.answer(())?;
            self.did(Did::Corner(corner.x, corner.y));
            if self.0.refuses {
                return Ok(());
            }
            self.0.frame.set(Frame {
                x: corner.x,
                y: corner.y,
                ..self.0.frame.get()
            });
            Ok(())
        }

        fn resize(&self, width: f64, height: f64) -> Result<(), Stays> {
            self.answer(())?;
            self.did(Did::Size(width, height));
            if self.0.refuses {
                return Ok(());
            }
            let State {
                area,
                limits,
                is_kept_in,
                is_behind,
                ..
            } = *self.0;
            let now = self.0.frame.get();
            let dock = area.y + area.height - f64::from(u8::from(is_behind));
            let is_under_dock = |height: f64| now.y + height > dock;
            let display = area.y + area.height + DOCK;
            if is_behind
                && !is_near(height, now.height)
                && is_under_dock(now.height)
                && is_under_dock(height)
                && now.y + height <= display
            {
                let height = display - now.y;
                self.0.frame.set(Frame {
                    width,
                    height,
                    ..now
                });
                return Ok(());
            }
            let taken = |asked: f64, room: f64, least: f64, most: f64, step: f64| {
                let asked = if is_kept_in {
                    asked.min(room.max(0.0))
                } else {
                    asked
                };
                let length = asked.max(least).min(most);
                least + ((length - least) / step).floor() * step
            };
            self.0.frame.set(Frame {
                width: taken(
                    width,
                    area.x + area.width - now.x,
                    limits.least.0,
                    limits.most.0,
                    limits.step.0,
                ),
                height: taken(
                    height,
                    dock - now.y,
                    limits.least.1,
                    limits.most.1,
                    limits.step.1,
                ),
                ..now
            });
            Ok(())
        }

        fn is_talkative(&self) -> Result<bool, Stays> {
            self.answer(self.0.is_talkative.get())
        }

        fn make_talkative(&self, on: bool) -> Result<(), Stays> {
            self.did(Did::Talkative(on));
            if self.0.refuses {
                return Err(Stays::Refused);
            }
            self.0.is_talkative.set(on);
            self.answer(())
        }
    }

    fn frame(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    /// How high the Dock is.
    const DOCK: f64 = 60.0;

    const AREA: Frame = Frame {
        x: 0.0,
        y: 25.0,
        width: 1920.0,
        height: 1055.0,
    };

    fn around(usable: Frame) -> Around {
        Around {
            screens: vec![Screen {
                frame: Frame {
                    x: usable.x - 5.0,
                    y: usable.y - 25.0,
                    width: usable.width + 10.0,
                    height: usable.height + 25.0,
                },
                usable,
            }],
            stage_list: None,
        }
    }

    fn send(window: &Fake, place: Place) -> Result<Moved, Stays> {
        Mover::new().send(window.clone(), place, &around(window.0.area))
    }

    fn fake(state: State) -> Fake {
        Fake(Rc::new(state))
    }

    const SOMEWHERE: Frame = Frame {
        x: 300.0,
        y: 200.0,
        width: 800.0,
        height: 600.0,
    };

    #[test]
    fn a_window_gets_where_it_is_sent_from_every_other_place() {
        for first in Place::ALL {
            for second in Place::ALL {
                let window = fake(state(SOMEWHERE));
                send(&window, first).expect("moved");
                let moved = send(&window, second);
                let ended = window.0.frame.get();
                assert!(
                    is_same(ended, target(second, AREA)),
                    "{first:?} to {second:?}: {ended:?}"
                );
                let expected = if first == second {
                    Moved::Before
                } else {
                    Moved::Now
                };
                assert_eq!(moved, Ok(expected), "{first:?} to {second:?}");
            }
        }
    }

    /// Displays of several sizes, windows with and without limits, and places all over.
    #[test]
    fn a_window_ends_at_the_same_place_wherever_it_was() {
        let areas = [
            AREA,
            frame(-1441.0, 25.0, 1080.0, 1895.0),
            frame(1920.0, 0.0, 2561.0, 1415.0),
        ];
        for area in areas {
            let limits = [
                ANY,
                Limits {
                    least: (1200.0, 60.0),
                    ..ANY
                },
                Limits {
                    least: (400.0, 900.0),
                    ..ANY
                },
                Limits {
                    most: (715.0, 9999.0),
                    ..ANY
                },
                Limits {
                    most: (9999.0, 500.0),
                    ..ANY
                },
                Limits {
                    step: (7.0, 15.0),
                    ..ANY
                },
                Limits {
                    least: (area.width + 200.0, area.height + 100.0),
                    ..ANY
                },
            ];
            for limits in limits {
                for place in Place::ALL {
                    // One that is not kept in has the size its app gives it.
                    let free = fake(State {
                        area,
                        limits,
                        is_kept_in: false,
                        ..state(frame(area.x, area.y, 10.0, 10.0))
                    });
                    let target = target(place, area);
                    free.resize(target.width, target.height).expect("resized");
                    let size = free.0.frame.get();
                    let corner = corner(size.width, size.height, target, area);
                    for is_kept_in in [true, false] {
                        for (across, down) in
                            [(-0.1, 0.0), (0.0, 0.3), (0.4, 0.4), (0.7, 0.1), (0.9, 0.9)]
                        {
                            for (width, height) in [(200.0, 150.0), (900.0, 700.0)] {
                                let window = fake(State {
                                    area,
                                    limits,
                                    is_kept_in,
                                    ..state(frame(
                                        area.x + area.width * across,
                                        area.y + area.height * down,
                                        width,
                                        height,
                                    ))
                                });
                                send(&window, place).expect("moved");
                                let ended = window.0.frame.get();
                                assert!(
                                    has_corner(ended, corner)
                                        && is_near(ended.width, size.width)
                                        && is_near(ended.height, size.height),
                                    "{place:?}: {ended:?}, not {corner:?} and {size:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_size_is_written_first_and_once_more_when_it_lacks_some() {
        let half = |place| target(place, AREA);
        let far_right = frame(1500.0, 200.0, 800.0, 600.0);
        let cases = [
            (
                half(Place::RightHalf),
                Place::LeftHalf,
                vec![Did::Corner(0.0, 25.0)],
            ),
            (
                half(Place::RightHalf),
                Place::TopHalf,
                vec![
                    Did::Size(1920.0, 527.0),
                    Did::Corner(0.0, 25.0),
                    Did::Size(1920.0, 527.0),
                ],
            ),
            (
                half(Place::Maximized),
                Place::RightHalf,
                vec![Did::Size(960.0, 1055.0), Did::Corner(960.0, 25.0)],
            ),
            (
                SOMEWHERE,
                Place::Maximized,
                vec![
                    Did::Size(1920.0, 1055.0),
                    Did::Corner(0.0, 25.0),
                    Did::Size(1920.0, 1055.0),
                ],
            ),
            (
                far_right,
                Place::LeftHalf,
                vec![
                    Did::Size(960.0, 1055.0),
                    Did::Corner(0.0, 25.0),
                    Did::Size(960.0, 1055.0),
                ],
            ),
        ];
        for (from, place, written) in cases {
            let window = fake(state(from));
            send(&window, place).expect("moved");
            assert_eq!(window.0.did.take(), written, "{from:?} to {place:?}");
        }
    }

    #[test]
    fn a_window_that_gets_no_taller_is_not_asked_to_be_again_and_again() {
        let window = fake(State {
            limits: Limits {
                most: (9999.0, 500.0),
                ..ANY
            },
            ..state(SOMEWHERE)
        });
        send(&window, Place::LeftHalf).expect("moved");
        assert_eq!(
            window.0.did.take(),
            [
                Did::Size(960.0, 1055.0),
                Did::Corner(0.0, 25.0),
                // It may have lacked room where it was.
                Did::Size(960.0, 1055.0),
                Did::Corner(0.0, 302.0),
            ]
        );
    }

    /// As TextEdit did on macOS 26 and 27.
    #[test]
    fn a_window_does_not_end_under_the_dock_when_its_app_has_that_higher() {
        let starts = [
            SOMEWHERE,
            // Its bottom is under the Dock, or right above.
            frame(100.0, 60.0, 800.0, 1060.0),
            frame(0.0, 80.0, 1920.0, 1000.0),
            frame(300.0, 700.0, 600.0, 400.0),
        ];
        for start in starts {
            for first in Place::ALL {
                for second in Place::ALL {
                    let window = fake(State {
                        is_behind: true,
                        ..state(start)
                    });
                    for place in [first, second] {
                        send(&window, place).expect("moved");
                        let ended = window.0.frame.get();
                        assert!(
                            is_same(ended, target(place, AREA)),
                            "{start:?} to {first:?} and {second:?}: {ended:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn an_app_that_does_nothing_with_what_is_written_is_told_of() {
        for is_talkative in [false, true] {
            let window = fake(State {
                refuses: true,
                is_talkative: Cell::new(is_talkative),
                ..state(SOMEWHERE)
            });
            assert_eq!(send(&window, Place::LeftHalf), Err(Stays::Refused));
            assert!(window.0.did.take().contains(&Did::Corner(0.0, 25.0)));
        }
    }

    #[test]
    fn a_window_that_is_there_is_left_alone() {
        let window = fake(state(target(Place::RightHalf, AREA)));
        assert_eq!(send(&window, Place::RightHalf), Ok(Moved::Before));
        assert_eq!(window.0.did.take(), []);
    }

    /// It would be seen to move, and be where it was.
    #[test]
    fn a_window_that_cannot_get_that_small_is_left_alone_the_second_time() {
        let window = fake(State {
            limits: Limits {
                least: (1200.0, 60.0),
                ..ANY
            },
            ..state(SOMEWHERE)
        });
        let mut mover = Mover::new();
        let around = around(AREA);
        assert_eq!(
            mover.send(window.clone(), Place::RightHalf, &around),
            Ok(Moved::Now)
        );
        assert_eq!(window.0.frame.get(), frame(720.0, 25.0, 1200.0, 1055.0));
        window.0.did.take();
        for _ in 0..2 {
            assert_eq!(
                mover.send(window.clone(), Place::RightHalf, &around),
                Ok(Moved::Before)
            );
        }
        assert_eq!(window.0.did.take(), []);
    }

    #[test]
    fn a_window_goes_there_again_once_something_changed() {
        let limits = Limits {
            least: (1200.0, 60.0),
            ..ANY
        };
        let window = fake(State {
            limits,
            ..state(SOMEWHERE)
        });
        let mut mover = Mover::new();
        let small = around(AREA);
        let mut send = |window: &Fake, around: &Around| {
            window.0.did.take();
            mover
                .send(window.clone(), Place::RightHalf, around)
                .expect("moved");
            !window.0.did.take().is_empty()
        };
        assert!(send(&window, &small));
        // The user moved it.
        window.0.frame.set(SOMEWHERE);
        assert!(send(&window, &small));
        // The Dock got a point lower, as it does when an app joins it.
        let lower = around(Frame {
            height: AREA.height + 1.0,
            ..AREA
        });
        assert!(!send(&window, &lower));
        // The Dock went out of sight.
        let larger = around(Frame {
            width: 1980.0,
            ..AREA
        });
        assert!(send(&window, &larger));
        // Another window has the same frame, and could be smaller.
        let other = fake(State {
            number: 2,
            ..state(window.0.frame.get())
        });
        assert!(send(&other, &larger));
    }

    #[test]
    fn a_window_of_one_size_goes_to_its_side_and_never_fills_the_display() {
        let fixed = || {
            fake(State {
                resizes: false,
                ..state(SOMEWHERE)
            })
        };
        let window = fixed();
        assert_eq!(send(&window, Place::RightHalf), Ok(Moved::Now));
        assert_eq!(window.0.did.take(), [Did::Corner(1120.0, 252.0)]);
        let window = fixed();
        assert_eq!(send(&window, Place::Maximized), Err(Stays::FixedSize));
        assert_eq!(window.0.did.take(), []);
    }

    #[test]
    fn what_cannot_be_moved_is_left_alone() {
        let not = [
            (
                State {
                    is_a_window: false,
                    ..state(SOMEWHERE)
                },
                Stays::NotAWindow,
            ),
            (
                State {
                    is_full_screen: true,
                    ..state(SOMEWHERE)
                },
                Stays::FullScreen,
            ),
            (
                State {
                    moves: false,
                    ..state(SOMEWHERE)
                },
                Stays::Fixed,
            ),
        ];
        for (state, why) in not {
            let window = fake(state);
            assert_eq!(send(&window, Place::LeftHalf), Err(why));
            assert_eq!(window.0.did.take(), []);
        }
        let nowhere = Around {
            screens: Vec::new(),
            stage_list: None,
        };
        let window = fake(state(SOMEWHERE));
        assert_eq!(
            Mover::new().send(window, Place::LeftHalf, &nowhere),
            Err(Stays::NoScreen)
        );
    }

    #[test]
    fn an_app_says_as_much_of_itself_afterwards_as_before() {
        let window = fake(State {
            is_talkative: Cell::new(true),
            ..state(SOMEWHERE)
        });
        send(&window, Place::LeftHalf).expect("moved");
        let did = window.0.did.take();
        assert_eq!(did.first(), Some(&Did::Talkative(false)));
        assert_eq!(did.last(), Some(&Did::Talkative(true)));
        assert!(did.len() > 2);
        assert_eq!(window.0.frame.get(), target(Place::LeftHalf, AREA));
    }

    #[test]
    fn an_app_that_stops_answering_is_asked_no_more_but_to_be_as_it_was() {
        // It answers this often when all goes well.
        let window = fake(State {
            is_talkative: Cell::new(true),
            answers: Cell::new(1000),
            ..state(SOMEWHERE)
        });
        send(&window, Place::BottomHalf).expect("moved");
        let needed = 1000 - window.0.answers.get();
        // All but the last, which has it as it was.
        for answers in 0..needed - 1 {
            let window = fake(State {
                is_talkative: Cell::new(true),
                answers: Cell::new(answers),
                ..state(SOMEWHERE)
            });
            let mut mover = Mover::new();
            let sent = mover.send(window.clone(), Place::BottomHalf, &around(AREA));
            assert_eq!(sent, Err(Stays::NoAnswer), "after {answers}");
            assert!(mover.last.is_none());
            assert!(window.0.is_talkative.get(), "after {answers}");
        }
    }
}
