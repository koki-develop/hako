//! What Hako does as the user goes from window to window: what it tells the page, where the
//! panel goes and when, and when to come back. It is done elsewhere, in this order. No Tauri
//! types.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::PICTURE_SCHEME;
use super::flow::{Flow, Switch};
use super::keys::Key;
use super::layout::Size;
use super::order::{App, Id};
use super::page::{Page, Told};
use super::pictures::Pictures;
use super::platform::Takeable;
use super::session::Do;
use super::windows::Window;
use crate::base::hotkey::key::Hotkey;
use crate::base::icons::{self, Wanted};
use crate::support::placement::Display;

/// How often Hako looks which windows are still open while the list shows.
const LOOKS_EVERY: Duration = Duration::from_millis(500);

/// How long the list waits for the page to draw out of sight before it shows as it comes,
/// as the launcher does.
pub const DRAW_WAIT: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Switching {
    pub flow: Flow,
    pub page: Page,
    pub pictures: Pictures,
    /// What the list was opened with.
    pub hotkey: Hotkey,
    /// The display it is on.
    display: Option<Display>,
    /// When the page is to have drawn, while it has not.
    draws_by: Option<Instant>,
    /// When to look which windows are still open.
    looks_at: Option<Instant>,
    /// The icons of the apps in the list.
    pub icons: HashMap<App, Wanted>,
    look: u64,
}

/// What Hako does on the main thread without the lock.
pub enum Act {
    Tell(Told),
    /// Has the other hotkeys of Hako rest while the list is there.
    TakeKeys(Hotkey),
    /// Puts the panel where it shows, out of sight.
    Place(Size, Display),
    PutOutOfSight,
    Show(Hotkey),
    Hide,
    /// The user goes to no window, and Hako is not to stay in front with none.
    LeaveTheFront,
    Bring(Switch),
    /// Asks macOS what it can take pictures of, for the list with that number.
    AskWhatToTake(u64),
    Take(Arc<Takeable>, Vec<(Id, (usize, usize))>),
    /// macOS says that Hako may not see the screen.
    LookAtPermissions,
}

impl Switching {
    /// The flow began a list. `look` numbers the look of its icons.
    pub fn begins(
        &mut self,
        hotkey: Hotkey,
        display: Display,
        (icons, look): (HashMap<App, Wanted>, u64),
        at: Instant,
    ) -> Vec<Act> {
        self.hotkey = hotkey;
        self.display = Some(display);
        self.looks_at = Some(at + LOOKS_EVERY);
        self.draws_by = Some(at + DRAW_WAIT);
        self.page.begin();
        self.icons = icons;
        self.look = look;
        if let Some(list) = self.flow.list() {
            let open: Vec<Id> = list.windows.iter().map(|window| window.id).collect();
            self.pictures.keep_only(&open);
        }
        let mut acts = vec![Act::TakeKeys(hotkey), Act::PutOutOfSight];
        acts.extend(self.draw());
        acts
    }

    /// The time of [`Switching::wakes_at`] has come. `is_down` is whether the key is still
    /// held down, and `open` which windows are.
    pub fn time(
        &mut self,
        at: Instant,
        is_down: impl Fn(Key) -> bool,
        open: impl FnOnce() -> Vec<Id>,
    ) -> Vec<Do> {
        let mut what = self.flow.time(at, is_down);
        if self.looks_at.is_some_and(|looks| looks <= at) {
            self.looks_at = Some(at + LOOKS_EVERY);
            let open = open();
            self.pictures.keep_only(&open);
            what.extend(self.flow.open(&open, at));
        }
        if self.is_late(at) {
            what.extend(self.drawn(at));
        }
        what
    }

    /// Whether the page took too long to draw, so that the list shows as it comes.
    pub fn is_late(&self, at: Instant) -> bool {
        self.draws_by.is_some_and(|by| by <= at)
    }

    /// When to come back with [`Switching::time`].
    pub fn wakes_at(&self, at: Instant) -> Option<Instant> {
        let times = [
            self.flow.wakes_at(),
            self.pictures.goes_on_at(at),
            self.looks_at,
            self.draws_by,
        ];
        times.into_iter().flatten().min()
    }

    /// The page has drawn the list, or the wait for it is over.
    pub fn drawn(&mut self, at: Instant) -> Vec<Do> {
        self.draws_by = None;
        self.flow.drawn(at)
    }

    /// What Hako is to do for what the flow came to.
    pub fn follow(&mut self, what: Vec<Do>) -> Vec<Act> {
        let mut acts = Vec::new();
        for what in what {
            match what {
                Do::Nothing => {}
                Do::Choose(_) => {
                    let told = self.flow.list().map(|list| self.page.choose(&list));
                    acts.extend(told.map(Act::Tell));
                }
                Do::Draw(_) => acts.extend(self.draw()),
                Do::Show => {
                    acts.push(Act::Show(self.hotkey));
                    acts.push(Act::AskWhatToTake(self.page.round()));
                }
                Do::SwitchTo(_) => {
                    acts.extend(self.over());
                    acts.extend(self.flow.switch().map(Act::Bring));
                }
                Do::Stop => {
                    acts.extend(self.over());
                    acts.push(Act::LeaveTheFront);
                }
            }
        }
        acts
    }

    /// The list as it is now, in a panel of its size.
    pub fn draw(&mut self) -> Vec<Act> {
        let (Some(list), Some(display)) = (self.flow.list(), self.display) else {
            return Vec::new();
        };
        let icon = |window: &Window| {
            self.icons.get(&window.app).map_or_else(String::new, |of| {
                icons::address(&of.subject, of.changed, self.look)
            })
        };
        let picture = |id| self.pictures.of(id).map(|of| address(id, of.number));
        let told = self.page.draw(&list, icon, picture);
        vec![Act::Place(list.layout.panel, display), Act::Tell(told)]
    }

    fn over(&mut self) -> [Act; 2] {
        self.looks_at = None;
        self.draws_by = None;
        self.pictures.want_no_more();
        [Act::Hide, Act::Tell(Told::Over)]
    }

    /// How many pixels the pictures have that the page draws of these windows.
    pub fn pixels(&self, of: &[Id]) -> Vec<(Id, (usize, usize))> {
        let (Some(list), Some(display)) = (self.flow.list(), self.display) else {
            return Vec::new();
        };
        let pixels = |points: f64| (points * display.scale_factor).round() as usize;
        list.windows
            .iter()
            .zip(&list.layout.tiles)
            .filter(|(window, _)| of.contains(&window.id))
            .map(|(window, tile)| {
                let Size { width, height } = tile.picture;
                (window.id, (pixels(width), pixels(height)))
            })
            .collect()
    }
}

/// Where the page gets the picture. Each has another address, or the page would go on with
/// the one before.
pub fn address(window: Id, number: u64) -> String {
    format!("{PICTURE_SCHEME}://localhost/{window}?v={number}")
}

#[cfg(test)]
mod tests {
    use super::super::flow::{Begin, Pressed};
    use super::super::keys::Heard;
    use super::super::{flow, windows};
    use super::*;
    use crate::base::icons::{Changed, Subject};

    const TAB: Key = Key::Tab { back: false };
    const LET_GO: Heard = Heard::LetGo {
        keys_unheard: false,
    };
    /// Before the list shows, and after the last key that Hako is still to be given.
    const SOON: Duration = Duration::from_millis(60);
    const REPEAT: flow::Repeat = flow::Repeat {
        after: Duration::from_millis(500),
        every: Duration::from_millis(80),
    };
    const DISPLAY: Display = Display {
        x: 0,
        y: 0,
        width: 2940,
        height: 1912,
        scale_factor: 2.0,
    };

    /// The window 1 is of the app 10, and so on.
    fn window(id: Id) -> windows::Window {
        windows::Window {
            id,
            app: id.cast_signed() * 10,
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

    /// The flow has a list of as many windows, which nothing is done for yet. The user is in
    /// the first.
    fn pressed(count: Id, at: Instant) -> Switching {
        let mut now = Switching::default();
        press(&mut now, count, at);
        now
    }

    fn press(now: &mut Switching, count: Id, at: Instant) {
        let begin = || Begin {
            windows: (1..=count).map(window).collect(),
            in_front: Some(10),
            on_top: Some(1),
            display: Size {
                width: 1470.0,
                height: 956.0,
            },
            held: true,
            repeat: REPEAT,
        };
        assert_eq!(now.flow.press(TAB, begin, at), Pressed::Begins);
        assert_eq!(now.flow.heard(Heard::Opened, at), []);
    }

    fn begins(now: &mut Switching, at: Instant) -> Vec<Act> {
        now.begins(Hotkey::OPTION_TAB, DISPLAY, (HashMap::new(), 0), at)
    }

    /// The first list, of as many windows. The user is in the first.
    fn began(count: Id, at: Instant) -> Switching {
        let mut now = pressed(count, at);
        let _ = begins(&mut now, at);
        now
    }

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn panel(now: &Switching) -> Size {
        now.flow.list().expect("a list").layout.panel
    }

    /// What is done, in a word each.
    fn named(acts: &[Act]) -> Vec<String> {
        let name = |act: &Act| match act {
            Act::Tell(Told::Draw { .. }) => "draw".into(),
            Act::Tell(Told::Choose { .. }) => "choose".into(),
            Act::Tell(Told::Picture { .. }) => "picture".into(),
            Act::Tell(Told::Over) => "over".into(),
            Act::TakeKeys(_) => "take the keys".into(),
            Act::Place(size, _) => format!("place {} x {}", size.width, size.height),
            Act::PutOutOfSight => "put out of sight".into(),
            Act::Show(_) => "show".into(),
            Act::Hide => "hide".into(),
            Act::LeaveTheFront => "leave the front".into(),
            Act::Bring(switch) => format!("bring {}", switch.window.id),
            Act::AskWhatToTake(round) => format!("ask what to take for {round}"),
            Act::Take(..) => "take".into(),
            Act::LookAtPermissions => "look at the permissions".into(),
        };
        acts.iter().map(name).collect()
    }

    /// What the page is told to draw.
    fn drawn(acts: &[Act]) -> serde_json::Value {
        let told = acts.iter().find_map(|act| match act {
            Act::Tell(told @ Told::Draw { .. }) => Some(told),
            _ => None,
        });
        serde_json::to_value(told.expect("something to draw")).expect("JSON")
    }

    #[test]
    fn a_list_that_shows_gets_new_pictures() {
        let at = Instant::now();
        let mut now = began(3, at);
        let mut what = now.flow.drawn(at);
        what.extend(now.flow.time(at + ms(100), |_| true));
        let acts = now.follow(what);
        assert_eq!(named(&acts), ["show", "ask what to take for 1"]);
        assert!(matches!(acts[0], Act::Show(Hotkey::OPTION_TAB)));
    }

    #[test]
    fn going_to_the_next_window_tells_the_page_alone() {
        let at = Instant::now();
        let mut now = began(3, at);
        let what = now.flow.heard(Heard::Tapped(TAB), at);
        assert_eq!(named(&now.follow(what)), ["choose"]);
    }

    #[test]
    fn letting_go_hides_the_list_before_the_window_comes() {
        let at = Instant::now();
        let mut now = began(3, at);
        let what = now.flow.heard(LET_GO, at + SOON);
        assert_eq!(named(&now.follow(what)), ["hide", "over", "bring 2"]);
    }

    #[test]
    fn leaving_the_list_brings_no_window() {
        let at = Instant::now();
        let mut now = began(3, at);
        let what = now.flow.left(at);
        assert_eq!(
            named(&now.follow(what)),
            ["hide", "over", "leave the front"]
        );
    }

    /// Keys pressed and let go before Hako looks come all at once, when the list they went
    /// through is over.
    #[test]
    fn a_choice_is_not_told_of_a_list_that_is_over() {
        let at = Instant::now();
        let mut now = began(3, at);
        let mut what = now.flow.heard(Heard::Tapped(TAB), at);
        what.extend(now.flow.heard(Heard::Given(TAB), at));
        what.extend(now.flow.heard(LET_GO, at + SOON));
        assert_eq!(what, [Do::Choose(3), Do::SwitchTo(3)]);
        assert_eq!(named(&now.follow(what)), ["hide", "over", "bring 3"]);
        assert!(now.draw().is_empty());
    }

    #[test]
    fn the_panel_gets_smaller_as_a_window_closes() {
        let at = Instant::now();
        let mut now = began(3, at);
        let before = panel(&now);
        let what = now.flow.open(&[1, 3], at);
        let acts = now.follow(what);
        let Size { width, height } = panel(&now);
        assert!(width < before.width);
        assert_eq!(
            named(&acts),
            [format!("place {width} x {height}"), "draw".into()]
        );
        assert!(matches!(acts[0], Act::Place(_, DISPLAY)));
    }

    #[test]
    fn a_window_is_drawn_with_the_icon_and_the_picture_there_is() {
        let at = Instant::now();
        let mut now = pressed(2, at);
        let _ = now.pictures.want(&[1, 2], at);
        let _ = now.pictures.came(2, Some(vec![1]), at);
        let notes = Wanted {
            subject: Subject::File("/Notes.app".into()),
            changed: Changed::NEVER,
            look: icons::Look::default(),
        };
        let icons = (HashMap::from([(10, notes)]), 4);

        let drawn = drawn(&now.begins(Hotkey::OPTION_TAB, DISPLAY, icons, at));
        let tiles = &drawn["tiles"];
        assert_eq!(tiles[0]["icon"], "icon://localhost/%2FNotes%2Eapp?v=0.0.4");
        assert_eq!(tiles[1]["icon"], "");
        assert_eq!(tiles[0]["picture"], serde_json::Value::Null);
        assert_eq!(tiles[1]["picture"], "window://localhost/2?v=1");
    }

    #[test]
    fn a_list_is_drawn_out_of_sight_with_the_other_hotkeys_at_rest() {
        let at = Instant::now();
        let mut now = pressed(3, at);
        let acts = begins(&mut now, at);
        let Size { width, height } = panel(&now);
        assert_eq!(
            named(&acts),
            [
                "take the keys".to_owned(),
                "put out of sight".into(),
                format!("place {width} x {height}"),
                "draw".into()
            ]
        );
        assert_eq!(drawn(&acts)["round"], 1);
    }

    #[test]
    fn the_next_list_starts_with_the_pictures_of_the_windows_still_open() {
        let at = Instant::now();
        let mut now = began(3, at);
        for id in [1, 2, 3] {
            let _ = now.pictures.want(&[id], at);
            let _ = now.pictures.came(id, Some(vec![1]), at);
        }
        let what = now.flow.left(at);
        let _ = now.follow(what);

        press(&mut now, 2, at + ms(1000));
        let drawn = drawn(&begins(&mut now, at + ms(1000)));
        assert_eq!(drawn["round"], 2);
        assert_eq!(drawn["tiles"][0]["picture"], "window://localhost/1?v=1");
        assert!(now.pictures.of(3).is_none());
    }

    #[test]
    fn the_list_shows_as_it_comes_when_the_page_does_not_draw() {
        let at = Instant::now();
        let mut now = began(3, at);
        let (before, by) = (at + ms(1999), at + ms(2000));
        let open = || vec![1, 2, 3];
        assert!(!now.is_late(before));
        assert_eq!(now.time(before, |_| false, open), []);
        assert!(now.is_late(by));
        assert_eq!(now.time(by, |_| false, open), [Do::Show]);
        assert!(!now.is_late(by));
    }

    #[test]
    fn a_window_that_closes_leaves_the_list_within_half_a_second() {
        let at = Instant::now();
        let mut now = began(3, at);
        let _ = now.pictures.want(&[2], at);
        let _ = now.pictures.came(2, Some(vec![1]), at);
        let _ = now.drawn(at);
        let _ = now.time(at + ms(100), |_| false, || unreachable!());

        assert_eq!(now.wakes_at(at), Some(at + ms(500)));
        let what = now.time(at + ms(500), |_| false, || vec![1, 3]);
        assert_eq!(what, [Do::Draw(3)]);
        assert!(now.pictures.of(2).is_none());
        assert_eq!(now.wakes_at(at + ms(500)), Some(at + ms(1000)));
    }

    #[test]
    fn hako_comes_back_as_soon_as_something_is_to_be_done() {
        let at = Instant::now();
        let mut now = began(3, at);
        let _ = now.drawn(at);
        // The list shows.
        let shows = at + ms(100);
        assert_eq!(now.wakes_at(at), Some(shows));
        let open = || vec![1, 2, 3];
        assert_eq!(now.time(shows, |_| false, open), [Do::Show]);
        // The third picture is taken, as the first two do not come.
        let _ = now.pictures.want(&[1, 2, 3], shows);
        let late = at + ms(5000);
        let _ = now.time(late, |_| false, open);
        assert_eq!(now.wakes_at(late), Some(shows + ms(5000)));
    }

    #[test]
    fn nothing_is_waited_for_once_the_list_is_over() {
        let at = Instant::now();
        let mut now = began(9, at);
        let _ = now.pictures.want(&[1, 2, 3], at);
        assert!(now.wakes_at(at).is_some());
        let what = now.flow.left(at);
        let _ = now.follow(what);
        assert_eq!(now.wakes_at(at), None);
    }

    #[test]
    fn pictures_are_as_large_as_the_display_draws_them() {
        let at = Instant::now();
        let now = began(3, at);
        let Size { width, height } = now.flow.list().unwrap().layout.tiles[1].picture;
        let pixels = (2.0 * width, 2.0 * height);
        let of_two = now.pixels(&[2]);
        assert_eq!(of_two, [(2, (pixels.0 as usize, pixels.1 as usize))]);
    }
}
