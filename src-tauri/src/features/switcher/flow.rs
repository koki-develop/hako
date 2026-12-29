//! What the switcher does with all it is told of, from one press of the hotkey to the
//! next. It is told of keys, of windows in use and of time, each from another place, in
//! whichever order they come. Pure, no Tauri types.

use std::time::{Duration, Instant};

use super::keys::{Did, Heard, Key, Keys};
use super::layout::{Layout, Size};
use super::order::{App, Id, Known, Order};
use super::session::{self, Do, Input, Session};
use super::windows::Window;

/// Letting go before this switches without the list, as AltTab does it.
const SHOWS_AFTER: Duration = Duration::from_millis(100);

/// How long after the switch Hako can still be given a press that the tap told of
/// before.
const GIVEN_WITHIN: Duration = Duration::from_millis(300);

/// How a key that is held down is repeated, as the user set it in macOS.
#[derive(Clone, Copy, Debug)]
pub struct Repeat {
    pub after: Duration,
    pub every: Duration,
}

/// What there is at the press of the hotkey.
pub struct Begin {
    pub windows: Vec<Window>,
    /// The app in front, which the user leaves.
    pub in_front: Option<App>,
    /// Its window over the others.
    pub on_top: Option<Id>,
    /// How large the display is on which the list shows.
    pub display: Size,
    /// Whether the hotkey has modifiers, letting go of which switches. The launcher
    /// opens the list without.
    pub held: bool,
    pub repeat: Repeat,
}

/// The window to bring to the front, and the app that was in front.
#[derive(Debug, PartialEq)]
pub struct Switch {
    pub window: Window,
    pub from: Option<App>,
}

/// How many keys a list heard of and from where, for the record: of a list that went
/// further than the user pressed, it shows whether one of them counted once more.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    /// Those Hako was given, what began the list among them: a press of the hotkey, or the
    /// choice in the launcher.
    pub given: u32,
    /// Those of them the list was given as it had the keyboard, and not as the hotkey.
    pub to_the_list: u32,
    /// Those the tap told of.
    pub tapped: u32,
    /// The presses they came to, the one that began the list among them.
    pub pressed: u32,
    /// How many times a key that was held down went on.
    pub repeated: u32,
}

#[derive(Default)]
pub struct Flow {
    pub order: Order,
    going: Option<Going>,
    /// Of the last list, until it is asked for.
    counted: Option<Counted>,
    /// The last one that is still to be done.
    switch: Option<Switch>,
    /// Presses of the hotkey before the last switch, which are no new ones.
    past: Vec<(Key, Instant)>,
}

/// From the press to the switch.
struct Going {
    session: Session,
    keys: Keys,
    windows: Vec<Window>,
    from: Option<App>,
    display: Size,
    layout: Layout,
    shows_at: Option<Instant>,
    repeat: Repeat,
    /// The key that began the list, when it is held with the modifiers and until the tap is
    /// open.
    began_with: Option<Key>,
    /// The key last pressed, when it is one that repeats, and when it does.
    down: Option<(Key, Instant)>,
    counted: Counted,
}

impl Flow {
    /// The hotkey was pressed. Hako first tells of all that the tap has told until now, as
    /// the press can come after it was let go. When this begins a list, Hako opens a new
    /// tap, in place of the one before, and has the page draw [`Flow::list`].
    pub fn press(&mut self, key: Key, begin: impl FnOnce() -> Begin, now: Instant) -> Pressed {
        if self.going.is_some() {
            return Pressed::Came(self.heard(Heard::Given(key), now));
        }
        self.past
            .retain(|(_, at)| now.saturating_duration_since(*at) < GIVEN_WITHIN);
        if let Some(past) = self.past.iter().position(|(past, _)| *past == key) {
            self.past.remove(past);
            return Pressed::Came(Vec::new());
        }
        let Begin {
            mut windows,
            in_front,
            on_top,
            display,
            held,
            repeat,
        } = begin();
        let open: Vec<Id> = windows.iter().map(|window| window.id).collect();
        self.order.keep_only(&open);
        self.order
            .sort(&mut windows, |window| window.id, in_front, now);
        // Some apps never say which of their windows has the keyboard. It counts as used, to be
        // gone back to.
        if windows.first().map(|window| window.app) != in_front
            && let Some(place) = windows.iter().position(|window| Some(window.id) == on_top)
        {
            let left = &windows[place];
            self.order.used(left.id, left.app, Known::Answered, now);
            windows[..=place].rotate_right(1);
        }
        let in_none = !windows.iter().any(|window| Some(window.app) == in_front);
        let of_session: Vec<_> = windows
            .iter()
            .map(|window| session::Window {
                id: window.id,
                in_the_dock: window.in_the_dock,
            })
            .collect();
        let Some(session) = Session::new(&of_session, in_none, held) else {
            return Pressed::Came(Vec::new());
        };
        self.going = Some(Going {
            session,
            keys: Keys::new(),
            layout: layout(&windows, display),
            windows,
            from: in_front,
            display,
            shows_at: held.then_some(now + SHOWS_AFTER),
            repeat,
            began_with: held.then_some(key),
            down: None,
            counted: Counted {
                given: 1,
                pressed: 1,
                ..Counted::default()
            },
        });
        Pressed::Begins
    }

    pub fn list(&self) -> Option<List<'_>> {
        self.going.as_ref().map(|going| List {
            windows: &going.windows,
            chosen: going.session.chosen(),
            layout: &going.layout,
        })
    }

    /// Whether the user sees the list.
    pub fn is_shown(&self) -> bool {
        self.going
            .as_ref()
            .is_some_and(|going| going.session.shown())
    }

    /// What there is to do after [`Do::SwitchTo`], once.
    pub fn switch(&mut self) -> Option<Switch> {
        self.switch.take()
    }

    /// What the list that is over heard of, once.
    pub fn counted(&mut self) -> Option<Counted> {
        self.counted.take()
    }

    /// A key the list was given as it had the keyboard.
    pub fn given_to_the_list(&mut self, key: Key, now: Instant) -> Vec<Do> {
        if let Some(going) = &mut self.going {
            going.counted.to_the_list += 1;
        }
        self.heard(Heard::Given(key), now)
    }

    pub fn heard(&mut self, heard: Heard, now: Instant) -> Vec<Do> {
        let Some(going) = &mut self.going else {
            return Vec::new();
        };
        match heard {
            Heard::Given(_) => going.counted.given += 1,
            Heard::Tapped(_) => going.counted.tapped += 1,
            // What the list took to begin is no time the key was held. While it began,
            // macOS can have stood still too, and then says that a key is down for as long
            // after it was let go.
            Heard::Opened => {
                if let Some(key) = going.began_with.take() {
                    going.down = Some((key, now + going.repeat.after));
                }
            }
            Heard::LetGo { .. } | Heard::Time => {}
        }
        let mut inputs = Vec::new();
        for did in going.keys.on(heard, now) {
            inputs.push(going.input(did, now));
        }
        self.on(inputs, now)
    }

    /// The page has drawn the list.
    pub fn drawn(&mut self, now: Instant) -> Vec<Do> {
        self.on(vec![Input::Drawn], now)
    }

    pub fn clicked(&mut self, window: Id, now: Instant) -> Vec<Do> {
        self.on(vec![Input::Click(window)], now)
    }

    /// The user clicked outside, or locked the screen.
    pub fn left(&mut self, now: Instant) -> Vec<Do> {
        self.on(vec![Input::Left], now)
    }

    /// An app came to the front. What macOS tells late of a switch of Hako, or of how the
    /// user came to the app they are leaving, changes nothing.
    pub fn in_front(&mut self, app: App, now: Instant) -> Vec<Do> {
        let from = self.going.as_ref().and_then(|going| going.from);
        if from == Some(app) || self.order.is_ours(app, now) {
            return Vec::new();
        }
        self.left(now)
    }

    /// The windows that are open now, while the list shows.
    pub fn open(&mut self, open: &[Id], now: Instant) -> Vec<Do> {
        let Some(going) = &self.going else {
            return Vec::new();
        };
        let closed: Vec<Input> = going
            .windows
            .iter()
            .filter(|window| !open.contains(&window.id))
            .map(|window| Input::Closed(window.id))
            .collect();
        self.on(closed, now)
    }

    /// The time of [`Flow::wakes_at`] has come. `is_down` is whether the key is still
    /// held down.
    pub fn time(&mut self, now: Instant, is_down: impl Fn(Key) -> bool) -> Vec<Do> {
        let mut came = self.heard(Heard::Time, now);
        let Some(going) = &mut self.going else {
            return came;
        };
        let mut inputs = Vec::new();
        if going.shows_at.take_if(|at| *at <= now).is_some() {
            inputs.push(Input::Waited);
        }
        if let Some((key, at)) = going.down
            && at <= now
        {
            going.down = is_down(key).then_some((key, now + going.repeat.every));
            if going.down.is_some() {
                going.counted.repeated += 1;
                inputs.push(input(key, true));
            }
        }
        came.extend(self.on(inputs, now));
        came
    }

    /// When to come back with [`Flow::time`].
    pub fn wakes_at(&self) -> Option<Instant> {
        let going = self.going.as_ref()?;
        [
            going.keys.wakes_at(),
            going.shows_at,
            going.down.map(|(_, at)| at),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn on(&mut self, inputs: Vec<Input>, now: Instant) -> Vec<Do> {
        let mut came = Vec::new();
        for input in inputs {
            let Some(going) = &mut self.going else {
                break;
            };
            let what = going.session.on(input, &going.layout);
            match what {
                Do::Nothing => continue,
                Do::Show | Do::Choose(_) => {}
                Do::Draw(_) => {
                    let left = going.session.windows();
                    going.windows.retain(|window| left.contains(&window.id));
                    going.layout = layout(&going.windows, going.display);
                }
                Do::SwitchTo(id) => {
                    if let Some(window) = going.windows.iter().find(|window| window.id == id) {
                        self.order.asked(id, window.app, now);
                        self.switch = Some(Switch {
                            window: window.clone(),
                            from: going.from,
                        });
                    }
                    self.over(now);
                }
                Do::Stop => self.over(now),
            }
            came.push(what);
        }
        came
    }

    fn over(&mut self, now: Instant) {
        if let Some(going) = self.going.take() {
            self.counted = Some(going.counted);
            let still_to_come = going.keys.still_to_come();
            self.past = still_to_come.into_iter().map(|key| (key, now)).collect();
        }
    }
}

/// What a press of the hotkey comes to.
#[derive(Debug, PartialEq)]
pub enum Pressed {
    Begins,
    Came(Vec<Do>),
}

/// What the page draws.
#[derive(Debug)]
pub struct List<'a> {
    pub windows: &'a [Window],
    pub chosen: Id,
    pub layout: &'a Layout,
}

impl Going {
    fn input(&mut self, did: Did, now: Instant) -> Input {
        match did {
            Did::LetGo => Input::LetGo,
            Did::Press(key) => {
                self.counted.pressed += 1;
                self.began_with = None;
                self.down = matches!(key, Key::Tab { .. } | Key::Arrow(_))
                    .then_some((key, now + self.repeat.after));
                input(key, false)
            }
        }
    }
}

fn input(key: Key, held_down: bool) -> Input {
    match key {
        Key::Tab { back } => Input::Tab { back, held_down },
        Key::Arrow(direction) => Input::Arrow {
            direction,
            held_down,
        },
        Key::Return => Input::Return,
        Key::Escape => Input::Escape,
    }
}

fn layout(windows: &[Window], display: Size) -> Layout {
    let sizes: Vec<Size> = windows.iter().map(|window| window.size).collect();
    Layout::of(&sizes, display)
}

#[cfg(test)]
mod tests {
    use super::super::layout::Direction;
    use super::*;
    use crate::testing::orders;

    const TAB: Key = Key::Tab { back: false };
    const LET_GO: Heard = Heard::LetGo {
        keys_unheard: false,
    };
    const REPEAT: Repeat = Repeat {
        after: Duration::from_millis(500),
        every: Duration::from_millis(80),
    };

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// The window 1 is of the app 10, and so on.
    fn app(window: Id) -> App {
        window.cast_signed() * 10
    }

    fn window(id: Id) -> Window {
        Window {
            id,
            app: app(id),
            app_name: String::new(),
            title: String::new(),
            size: Size {
                width: 1200.0,
                height: 800.0,
            },
            in_the_dock: false,
            desktops: vec![1],
        }
    }

    /// The first of the windows is in front, and the others were used in that order.
    fn flow(count: Id, start: Instant) -> Flow {
        let mut flow = Flow::default();
        for id in (1..=count).rev() {
            let ago = ms(1000) * id;
            let at = start.checked_sub(ago).unwrap();
            flow.order.used(id, app(id), Known::Told, at);
        }
        flow
    }

    fn begin(count: Id, in_front: App) -> Begin {
        Begin {
            windows: (1..=count).map(window).collect(),
            in_front: Some(in_front),
            on_top: None,
            display: Size {
                width: 1470.0,
                height: 956.0,
            },
            held: true,
            repeat: REPEAT,
        }
    }

    /// Lets the time pass until then.
    fn until(flow: &mut Flow, then: Instant, is_down: bool) -> Vec<Do> {
        let mut came = Vec::new();
        while let Some(at) = flow.wakes_at().filter(|at| *at <= then) {
            came.extend(flow.time(at, |_| is_down));
        }
        came
    }

    #[test]
    fn a_list_that_is_over_says_how_many_keys_came_from_where() {
        let start = Instant::now();
        let mut flow = flow(4, start);
        let _ = flow.press(TAB, || begin(4, 10), start);
        assert_eq!(flow.counted(), None);
        let _ = flow.heard(Heard::Opened, start + ms(10));
        let _ = flow.drawn(start + ms(20));
        // The second press, which the tap told of and the hotkey gave, and the third, which
        // the list was given and which was held down for two more.
        let _ = flow.heard(Heard::Tapped(TAB), start + ms(200));
        let _ = flow.heard(Heard::Given(TAB), start + ms(201));
        let _ = flow.heard(Heard::Tapped(TAB), start + ms(300));
        let _ = flow.given_to_the_list(TAB, start + ms(301));
        let _ = until(
            &mut flow,
            start + ms(300) + REPEAT.after + REPEAT.every,
            true,
        );
        assert_eq!(flow.counted(), None);
        let _ = flow.heard(LET_GO, start + ms(1000));
        let counted = Counted {
            given: 3,
            to_the_list: 1,
            tapped: 2,
            pressed: 3,
            repeated: 2,
        };
        assert_eq!(flow.counted(), Some(counted));
        assert_eq!(flow.counted(), None);
    }

    #[test]
    fn a_short_press_goes_to_the_window_before_without_the_list() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        assert_eq!(flow.press(TAB, || begin(3, 10), start), Pressed::Begins);
        assert_eq!(flow.heard(Heard::Opened, start + ms(10)), []);
        assert_eq!(flow.drawn(start + ms(20)), []);
        assert_eq!(flow.heard(LET_GO, start + ms(60)), [Do::SwitchTo(2)]);
        assert_eq!(flow.wakes_at(), None);
        let switch = Switch {
            window: window(2),
            from: Some(10),
        };
        assert_eq!(flow.switch(), Some(switch));
        assert_eq!(flow.switch(), None);
    }

    #[test]
    fn the_list_shows_once_it_is_drawn_and_the_keys_are_held_a_while() {
        let start = Instant::now();
        for drawn in [ms(20), ms(180)] {
            let mut flow = flow(3, start);
            let _ = flow.press(TAB, || begin(3, 10), start);
            let mut came = until(&mut flow, start + drawn, false);
            came.extend(flow.drawn(start + drawn));
            came.extend(until(&mut flow, start + ms(200), false));
            assert_eq!(came, [Do::Show]);
            assert_eq!(flow.list().unwrap().chosen, 2);
        }
    }

    #[test]
    fn the_list_does_not_show_to_someone_who_lets_go_soon() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let _ = flow.press(TAB, || begin(3, 10), start);
        assert_eq!(flow.drawn(start + ms(20)), []);
        assert_eq!(until(&mut flow, start + ms(99), true), []);
        assert!(!flow.is_shown());
        assert_eq!(until(&mut flow, start + ms(100), true), [Do::Show]);
        assert!(flow.is_shown());
    }

    #[test]
    fn a_key_held_down_goes_on_as_fast_as_macos_repeats_it() {
        let start = Instant::now();
        let mut flow = flow(9, start);
        let _ = flow.press(TAB, || begin(9, 10), start);
        let _ = flow.heard(Heard::Opened, start + ms(10));
        let mut hold = |until_ms, comes: &[Do]| {
            let came = until(&mut flow, start + ms(until_ms), true);
            assert_eq!(came, comes, "until {until_ms}");
        };
        hold(509, &[]);
        hold(510, &[Do::Choose(3)]);
        hold(589, &[]);
        hold(590, &[Do::Choose(4)]);
        assert_eq!(until(&mut flow, start + ms(1000), false), []);

        // The same with another key.
        let right = Key::Arrow(Direction::Right);
        let came = flow.heard(Heard::Tapped(right), start + ms(1000));
        assert_eq!(came, [Do::Choose(5)]);
        assert_eq!(until(&mut flow, start + ms(1499), true), []);
        let came = until(&mut flow, start + ms(1500), true);
        assert_eq!(came, [Do::Choose(6)]);
    }

    #[test]
    fn what_a_list_takes_to_begin_is_no_time_the_key_is_held() {
        let start = Instant::now();
        // The first is as it was on a Mac of CI that stood still while the list began, and
        // in the second the time a held key goes on is over before the tap is open.
        for (opened, up) in [(253, 574), (700, 900)] {
            let mut flow = flow(3, start);
            let _ = flow.press(TAB, || begin(3, 10), start);
            let is_down = |at| move |_| at < start + ms(up);
            while let Some(at) = flow.wakes_at().filter(|at| *at < start + ms(opened)) {
                let _ = flow.time(at, is_down(at));
            }
            let _ = flow.heard(Heard::Opened, start + ms(opened));
            while let Some(at) = flow.wakes_at() {
                let _ = flow.time(at, is_down(at));
            }
            assert_eq!(flow.heard(LET_GO, start + ms(1500)), [Do::SwitchTo(2)]);
            assert_eq!(flow.counted().unwrap().repeated, 0);
        }
    }

    /// Hako can be given it before it hears that the tap is open.
    #[test]
    fn a_second_press_goes_on_by_its_own_time() {
        let start = Instant::now();
        let mut flow = flow(9, start);
        let _ = flow.press(TAB, || begin(9, 10), start);
        let _ = flow.heard(Heard::Given(TAB), start + ms(10));
        // It counts once the tap could have told of it too.
        let _ = until(&mut flow, start + ms(40), true);
        let _ = flow.heard(Heard::Opened, start + ms(200));
        let _ = until(&mut flow, start + ms(539), true);
        assert_eq!(flow.list().unwrap().chosen, 3);
        let _ = until(&mut flow, start + ms(540), true);
        assert_eq!(flow.list().unwrap().chosen, 4);
    }

    #[test]
    fn a_key_held_down_goes_on_to_the_end_and_stays_there() {
        let start = Instant::now();
        let mut flow = flow(4, start);
        let _ = flow.press(TAB, || begin(4, 10), start);
        let _ = flow.heard(Heard::Opened, start);
        let came = until(&mut flow, start + ms(2000), true);
        assert_eq!(came, [Do::Choose(3), Do::Choose(4)]);
        // Let go of, and pressed again.
        assert!(until(&mut flow, start + ms(2100), false).is_empty());
        let came = flow.heard(Heard::Tapped(TAB), start + ms(2200));
        assert_eq!(came, [Do::Choose(1)]);
    }

    #[test]
    fn a_window_that_closes_leaves_the_list() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let _ = flow.press(TAB, || begin(3, 10), start);
        assert_eq!(flow.open(&[1, 2, 3, 4], start), []);
        assert_eq!(flow.open(&[1, 3], start), [Do::Draw(3)]);
        let list = flow.list().unwrap();
        assert_eq!(list.windows.len(), 2);
        assert_eq!(list.layout.tiles.len(), 2);
        assert_eq!(flow.open(&[], start), [Do::Draw(3), Do::Stop]);
        assert!(flow.list().is_none());
    }

    #[test]
    fn a_click_goes_to_that_window() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let _ = flow.press(TAB, || begin(3, 10), start);
        assert_eq!(flow.clicked(3, start + ms(200)), [Do::SwitchTo(3)]);
        assert!(flow.order.is_ours(30, start + ms(300)));
    }

    #[test]
    fn another_app_that_comes_to_the_front_ends_it() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let _ = flow.press(TAB, || begin(3, 10), start);
        assert_eq!(flow.in_front(90, start + ms(200)), [Do::Stop]);
    }

    /// The user goes from window to window as fast as they can, and macOS tells of each
    /// switch long after, in any order. No list ends because of it, and each switch goes
    /// where the order at that time leads.
    #[test]
    fn what_is_told_late_of_a_switch_ends_no_later_list() {
        #[derive(Clone, Copy, Debug)]
        enum Told {
            InFront(App),
            Used(Id),
        }
        let told = [
            Told::InFront(20),
            Told::Used(2),
            Told::InFront(10),
            Told::Used(1),
        ];
        for order in orders(&told) {
            // How many come while the third list is open. The others come before it.
            for late in 0..=order.len() {
                let start = Instant::now();
                let mut flow = flow(3, start);
                let mut at = start;
                let mut switch = |flow: &mut Flow, in_front| {
                    at += ms(50);
                    assert_eq!(flow.press(TAB, || begin(3, in_front), at), Pressed::Begins);
                    assert_eq!(flow.heard(Heard::Opened, at), []);
                    at += ms(50);
                    flow.heard(LET_GO, at)
                };
                assert_eq!(switch(&mut flow, 10), [Do::SwitchTo(2)]);
                assert_eq!(switch(&mut flow, 20), [Do::SwitchTo(1)]);

                let (before, after) = order.split_at(order.len() - late);
                // When macOS says that it was, which is in the order it was.
                let tell = |flow: &mut Flow, told: Told| match told {
                    Told::InFront(app) => flow.in_front(app, start + ms(300)),
                    Told::Used(id) => {
                        let used = if id == 2 { ms(110) } else { ms(210) };
                        flow.order.used(id, app(id), Known::Told, start + used);
                        Vec::new()
                    }
                };
                for told in before {
                    assert_eq!(tell(&mut flow, *told), []);
                }
                let pressed = flow.press(TAB, || begin(3, 10), start + ms(290));
                assert_eq!(pressed, Pressed::Begins);
                assert_eq!(flow.heard(Heard::Opened, start + ms(290)), []);
                for told in after {
                    assert_eq!(tell(&mut flow, *told), [], "{order:?}, {late} late");
                }
                // Back to the second, unless nothing told yet that it was used.
                let to = flow.heard(LET_GO, start + ms(400));
                assert_eq!(to, [Do::SwitchTo(2)], "{order:?}, {late} late");
            }
        }
    }

    /// The app hangs: the user presses again before it comes to the front.
    #[test]
    fn a_switch_that_takes_seconds_ends_no_later_list() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let _ = flow.press(TAB, || begin(3, 10), start);
        let _ = flow.heard(Heard::Opened, start);
        assert_eq!(flow.heard(LET_GO, start + ms(50)), [Do::SwitchTo(2)]);
        let _ = flow.press(TAB, || begin(3, 10), start + ms(4000));
        assert_eq!(flow.in_front(20, start + ms(4100)), []);
        flow.order.done(2, true, start + ms(4200));
        assert_eq!(flow.in_front(20, start + ms(4300)), []);
        assert!(flow.list().is_some());
    }

    /// As with a click on another app right before the press.
    #[test]
    fn a_late_notice_of_the_app_the_user_leaves_ends_nothing() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let _ = flow.press(TAB, || begin(3, 30), start);
        assert_eq!(flow.in_front(30, start + ms(5)), []);
        assert!(flow.list().is_some());
    }

    #[test]
    fn the_window_used_last_is_chosen_from_an_app_that_has_none() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let _ = flow.press(TAB, || begin(3, 90), start);
        assert_eq!(flow.list().unwrap().chosen, 1);
    }

    #[test]
    fn the_user_is_in_the_window_on_top_when_its_app_never_says_so() {
        let start = Instant::now();
        let mut flow = flow(2, start);
        let from_third = || Begin {
            on_top: Some(3),
            ..begin(3, 30)
        };
        let _ = flow.press(TAB, from_third, start);
        let list = flow.list().unwrap();
        let ids: Vec<Id> = list.windows.iter().map(|window| window.id).collect();
        assert_eq!((ids, list.chosen), (vec![3, 1, 2], 1));
    }

    #[test]
    fn goes_back_to_the_window_whose_app_never_says_so() {
        let start = Instant::now();
        let mut flow = flow(2, start);
        let from_third = || Begin {
            on_top: Some(3),
            ..begin(3, 30)
        };
        let _ = flow.press(TAB, from_third, start);
        let _ = flow.heard(Heard::Opened, start + ms(10));
        let _ = flow.heard(LET_GO, start + ms(60));
        assert_eq!(flow.switch().map(|switch| switch.window.id), Some(1));
        flow.order.done(1, true, start + ms(80));

        let _ = flow.press(TAB, || begin(3, 10), start + ms(3000));
        let _ = flow.heard(Heard::Opened, start + ms(3010));
        let _ = flow.heard(LET_GO, start + ms(3060));
        assert_eq!(flow.switch().map(|switch| switch.window.id), Some(3));
    }

    /// Hako was busy as the user let go and pressed again. The tap heard both, and Hako
    /// asks it first.
    #[test]
    fn a_press_after_letting_go_begins_the_next_list() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let _ = flow.press(TAB, || begin(3, 10), start);
        let _ = flow.heard(Heard::Opened, start);
        let at = start + ms(300);
        assert_eq!(flow.heard(LET_GO, at), [Do::SwitchTo(2)]);
        assert_eq!(flow.heard(Heard::Tapped(TAB), at), []);
        let pressed = flow.press(TAB, || begin(3, 20), at);
        assert_eq!(pressed, Pressed::Begins);
        assert_eq!(flow.list().unwrap().chosen, 1);
    }

    /// Hako took long to list the windows and to open the tap.
    #[test]
    fn a_second_press_counts_however_long_the_first_took() {
        let start = Instant::now();
        for took in [5, 40, 400] {
            let mut flow = flow(3, start);
            let _ = flow.press(TAB, || begin(3, 10), start);
            let at = start + ms(took);
            let mut came = flow.heard(Heard::Opened, at);
            came.extend(flow.heard(LET_GO, at));
            assert_eq!(flow.press(TAB, || begin(3, 10), at), Pressed::Came(vec![]));
            came.extend(until(&mut flow, at + ms(50), false));
            came.retain(|what| matches!(what, Do::SwitchTo(_)));
            assert_eq!(came, [Do::SwitchTo(3)], "{took} ms");
        }
    }

    /// Hako was busy, and is given the presses after the tap told of them and of the
    /// end.
    #[test]
    fn a_press_that_comes_after_the_switch_begins_nothing() {
        let start = Instant::now();
        let at = start + ms(150);
        for last in [LET_GO, Heard::Tapped(Key::Escape)] {
            let mut flow = flow(3, start);
            let _ = flow.press(TAB, || begin(3, 10), start);
            let _ = flow.heard(Heard::Opened, start);
            assert_eq!(flow.heard(Heard::Tapped(TAB), at), [Do::Choose(3)]);
            assert_eq!(flow.heard(last, at).len(), 1);
            let nothing = Pressed::Came(Vec::new());
            assert_eq!(flow.press(TAB, || begin(3, 30), at + ms(5)), nothing);
            // The next one is new.
            let pressed = flow.press(TAB, || begin(3, 30), at + ms(100));
            assert_eq!(pressed, Pressed::Begins);
        }
    }

    #[test]
    fn opened_by_the_launcher_it_waits_for_a_choice() {
        let start = Instant::now();
        let mut flow = flow(3, start);
        let from_launcher = || Begin {
            held: false,
            ..begin(3, 10)
        };
        assert_eq!(flow.press(TAB, from_launcher, start), Pressed::Begins);
        assert_eq!(flow.drawn(start + ms(10)), [Do::Show]);
        let _ = flow.heard(Heard::Opened, start + ms(20));
        assert_eq!(flow.heard(LET_GO, start + ms(500)), []);
        assert_eq!(flow.wakes_at(), None);
        let came = flow.heard(Heard::Tapped(Key::Return), start + ms(900));
        assert_eq!(came, [Do::SwitchTo(2)]);
    }
}
