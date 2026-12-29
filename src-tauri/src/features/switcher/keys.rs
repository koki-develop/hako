//! The keys of the user in the order they were pressed, out of the two places Hako
//! hears them from. Pure, no Tauri types.
//!
//! - The tap, open from the press of the hotkey to the switch, hears all of them in
//!   order, but nothing pressed before it opened, and while a password is typed it
//!   hears only the modifiers.
//! - Hako itself is given the hotkey, and the other keys once the list has the
//!   keyboard. While Hako is busy they wait, so the modifiers can be let go before
//!   Hako is given the second press.
//!
//! So a key heard from both counts when the tap tells of it. One that only Hako was
//! given counts after a short wait for the tap, or before the modifiers are let go.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::layout::Direction;
use crate::base::hotkey::key::{self, Hotkey};

/// How long the tap can take to tell of a key Hako was given, and the other way
/// round.
const APART: Duration = Duration::from_millis(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Key {
    /// The key of the hotkey, back with Shift.
    Tab {
        back: bool,
    },
    Arrow(Direction),
    Return,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Heard {
    /// The tap is open. It tells so before anything else.
    Opened,
    /// The tap told of it.
    Tapped(Key),
    /// Hako was given it.
    Given(Key),
    /// The tap told that the modifiers of the hotkey are no longer all held, or they
    /// were not when it opened. `keys_unheard` is whether it hears no keys now.
    LetGo { keys_unheard: bool },
    /// The time of [`Keys::wakes_at`] has come.
    Time,
}

/// What the user did, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Press(Key),
    LetGo,
}

#[derive(Debug)]
pub struct Keys {
    /// When Hako was told that the tap is open. What it is still to be given from before
    /// was in line by then.
    opened: Option<Instant>,
    /// Told of by the tap, and still to be given to Hako.
    tapped: Vec<Key>,
    /// Given to Hako, and still to be told of by the tap.
    given: VecDeque<(Key, Instant)>,
    /// What it is over with, and since when no more keys from before can come.
    over: Option<(Did, Instant)>,
}

impl Keys {
    /// After the first press.
    pub fn new() -> Keys {
        Keys {
            opened: None,
            tapped: Vec::new(),
            given: VecDeque::new(),
            over: None,
        }
    }

    #[must_use]
    pub fn on(&mut self, heard: Heard, now: Instant) -> Vec<Did> {
        let mut did = Vec::new();
        let opened = self.opened.unwrap_or(now);
        match heard {
            Heard::Opened => self.opened = Some(now),
            // It was pressed after it was over.
            Heard::Tapped(_) if self.over.is_some() => {}
            Heard::Tapped(key) => {
                match self.given.iter().position(|(given, _)| *given == key) {
                    // Those given before it were pressed before the tap opened.
                    Some(at) => did.extend(self.given.drain(..at).map(press)),
                    None => self.tapped.push(key),
                }
                // What comes back is the key itself.
                self.given.pop_front_if(|(given, _)| *given == key);
                if key.is_the_last() {
                    self.over = Some((Did::Press(key), opened + APART));
                } else {
                    did.push(Did::Press(key));
                }
            }
            Heard::Given(key) => match self.tapped.iter().position(|tapped| *tapped == key) {
                Some(at) => {
                    self.tapped.remove(at);
                }
                None => self.given.push_back((key, now)),
            },
            Heard::LetGo { keys_unheard } => {
                // Keys that the tap did not tell of can still be on their way.
                let since = if keys_unheard { now } else { opened };
                self.over.get_or_insert((Did::LetGo, since + APART));
            }
            Heard::Time => {}
        }
        match self.over {
            Some((last, settled)) if settled <= now => {
                did.extend(self.given.drain(..).map(press));
                did.push(last);
                self.over = None;
            }
            Some(_) => {}
            None => {
                while let Some(given) = self.given.pop_front_if(|(_, at)| *at + APART <= now) {
                    did.push(press(given));
                }
            }
        }
        did
    }

    /// The keys the tap told of that Hako is still to be given.
    pub fn still_to_come(self) -> Vec<Key> {
        self.tapped
    }

    /// When to come back with [`Heard::Time`].
    pub fn wakes_at(&self) -> Option<Instant> {
        match self.over {
            Some((_, settled)) => Some(settled),
            None => self.given.front().map(|(_, at)| *at + APART),
        }
    }
}

impl Key {
    /// Which it is of those the switcher goes by, when `pressed` is what is pressed and
    /// held. Any other is none of its business, and is told nobody.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn of(pressed: Hotkey, hotkey: Hotkey) -> Option<Key> {
        match pressed.key {
            key if key == hotkey.key => Some(Key::Tab {
                back: pressed.shift && !hotkey.shift,
            }),
            key::RETURN | key::ENTER => Some(Key::Return),
            key::ESCAPE => Some(Key::Escape),
            key::LEFT => Some(Key::Arrow(Direction::Left)),
            key::RIGHT => Some(Key::Arrow(Direction::Right)),
            key::DOWN => Some(Key::Arrow(Direction::Down)),
            key::UP => Some(Key::Arrow(Direction::Up)),
            _ => None,
        }
    }

    /// Where it is on the keyboard.
    pub fn code(self, hotkey: Hotkey) -> u16 {
        match self {
            Key::Tab { .. } => hotkey.key,
            Key::Arrow(Direction::Left) => key::LEFT,
            Key::Arrow(Direction::Right) => key::RIGHT,
            Key::Arrow(Direction::Down) => key::DOWN,
            Key::Arrow(Direction::Up) => key::UP,
            Key::Return => key::RETURN,
            Key::Escape => key::ESCAPE,
        }
    }

    fn is_the_last(self) -> bool {
        matches!(self, Key::Return | Key::Escape)
    }
}

/// Whether the modifiers of the hotkey are all held in `now`, and maybe more.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn are_held(hotkey: Hotkey, now: Hotkey) -> bool {
    (now.control || !hotkey.control)
        && (now.option || !hotkey.option)
        && (now.shift || !hotkey.shift)
        && (now.command || !hotkey.command)
}

fn press((key, _): (Key, Instant)) -> Did {
    Did::Press(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::merged;

    const TAB: Key = Key::Tab { back: false };
    const BACK: Key = Key::Tab { back: true };
    const RIGHT: Key = Key::Arrow(Direction::Right);
    const LET_GO: Heard = Heard::LetGo {
        keys_unheard: false,
    };

    fn opened_at(opened: Instant) -> Keys {
        let mut keys = Keys::new();
        assert_eq!(keys.on(Heard::Opened, opened), []);
        keys
    }

    /// What Hako takes the user to have done, when all of it comes at once.
    fn taken(heard: &[Heard]) -> Vec<Did> {
        let now = Instant::now();
        let mut keys = Keys::new();
        let mut did = Vec::new();
        for heard in heard {
            did.extend(keys.on(*heard, now));
        }
        while let Some(at) = keys.wakes_at() {
            did.extend(keys.on(Heard::Time, at.max(now)));
        }
        // Nothing counts once it is over.
        if let Some(over) = did.iter().position(|did| ends(*did)) {
            did.truncate(over + 1);
        }
        did
    }

    fn ends(did: Did) -> bool {
        matches!(
            did,
            Did::LetGo | Did::Press(Key::Return) | Did::Press(Key::Escape)
        )
    }

    /// Where it ends: with which last thing, and how far along the windows. Tabs come
    /// to the same in any order.
    fn outcome(did: &[Did]) -> (Did, i32) {
        let along = did
            .iter()
            .map(|did| match did {
                Did::Press(Key::Tab { back: false }) => 1,
                Did::Press(Key::Tab { back: true }) => -1,
                Did::Press(Key::Arrow(_)) => 100,
                _ => 0,
            })
            .sum();
        (*did.last().unwrap(), along)
    }

    /// Whichever way they come, and however many of them the tap opened too late for.
    fn always(pressed: &[Key], keys_unheard: bool) {
        let did: Vec<Did> = pressed
            .iter()
            .map(|key| Did::Press(*key))
            .chain([Did::LetGo])
            .collect();
        let over = did.iter().position(|did| ends(*did)).unwrap();
        let expected = outcome(&did[..=over]);
        let given: Vec<Heard> = pressed.iter().map(|key| Heard::Given(*key)).collect();
        // The other keys only come to Hako once the list shows, long after.
        let hotkeys = pressed
            .iter()
            .take_while(|key| matches!(key, Key::Tab { .. }))
            .count();
        for missed in 0..=hotkeys {
            let mut tapped = vec![Heard::Opened];
            if !keys_unheard {
                tapped.extend(pressed[missed..].iter().map(|key| Heard::Tapped(*key)));
            }
            tapped.push(Heard::LetGo { keys_unheard });
            for heard in merged(&tapped, &given) {
                assert_eq!(outcome(&taken(&heard)), expected, "{heard:?}");
            }
        }
    }

    #[test]
    fn only_its_own_keys_are_told_of() {
        const OPTION_TAB: Hotkey = Hotkey {
            key: 48,
            ..Hotkey::OPTION_SPACE
        };
        let told: Vec<(u16, Key)> = (0..=u16::from(u8::MAX))
            .filter_map(|key| {
                let pressed = Hotkey { key, ..OPTION_TAB };
                Some((key, Key::of(pressed, OPTION_TAB)?))
            })
            .collect();
        let expected = [
            (36, Key::Return),
            (48, TAB),
            (53, Key::Escape),
            (76, Key::Return),
            (123, Key::Arrow(Direction::Left)),
            (124, RIGHT),
            (125, Key::Arrow(Direction::Down)),
            (126, Key::Arrow(Direction::Up)),
        ];
        assert_eq!(told, expected);
    }

    #[test]
    fn a_key_is_looked_for_where_it_is_pressed() {
        let hotkey = Hotkey::OPTION_TAB;
        let arrows = [
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ];
        let keys = arrows.map(Key::Arrow);
        for key in [TAB, Key::Return, Key::Escape].into_iter().chain(keys) {
            let pressed = Hotkey {
                key: key.code(hotkey),
                ..hotkey
            };
            assert_eq!(Key::of(pressed, hotkey), Some(key));
        }
    }

    #[test]
    fn letting_go_of_one_of_several_modifiers_is_letting_go() {
        let option = Hotkey::OPTION_SPACE;
        let both = Hotkey {
            command: true,
            ..option
        };
        assert!(are_held(option, both));
        assert!(!are_held(both, option));
        assert!(!are_held(option, Hotkey::default()));

        let all = Hotkey {
            control: true,
            option: true,
            shift: true,
            command: true,
            ..option
        };
        let let_go: [fn(&mut Hotkey); 4] = [
            |held| held.control = false,
            |held| held.option = false,
            |held| held.shift = false,
            |held| held.command = false,
        ];
        for let_go in let_go {
            let mut now = all;
            let_go(&mut now);
            assert!(!are_held(all, now), "{now:?}");
            assert!(are_held(now, now) && are_held(now, all), "{now:?}");
        }
    }

    #[test]
    fn shift_goes_back_unless_the_hotkey_has_it() {
        let hotkey = Hotkey::OPTION_SPACE;
        let shifted = Hotkey {
            shift: true,
            ..hotkey
        };
        assert_eq!(Key::of(shifted, hotkey), Some(BACK));
        assert_eq!(Key::of(shifted, shifted), Some(TAB));
    }

    #[test]
    fn keys_count_in_the_order_they_were_pressed() {
        always(&[], false);
        always(&[TAB], false);
        always(&[TAB, TAB, TAB], false);
        always(&[TAB, BACK, TAB], false);
    }

    #[test]
    fn escape_right_before_letting_go_stops() {
        always(&[Key::Escape], false);
        always(&[TAB, Key::Escape], false);
        always(&[TAB, Key::Return], false);
    }

    #[test]
    fn keys_count_while_a_password_is_typed() {
        always(&[TAB, TAB], true);
        always(&[TAB, Key::Escape], true);
        always(&[TAB, RIGHT, RIGHT], true);
    }

    #[test]
    fn letting_go_long_after_the_press_switches_at_once() {
        let opened = Instant::now();
        let now = opened + Duration::from_millis(200);
        let mut keys = opened_at(opened);
        assert_eq!(keys.on(Heard::Tapped(TAB), now), [Did::Press(TAB)]);
        assert_eq!(keys.on(LET_GO, now), [Did::LetGo]);
        assert_eq!(keys.wakes_at(), None);
    }

    #[test]
    fn letting_go_right_after_the_press_waits_for_what_was_pressed_while_hako_was_busy() {
        let opened = Instant::now();
        let mut keys = opened_at(opened);
        assert_eq!(keys.on(LET_GO, opened), []);
        assert_eq!(keys.on(Heard::Given(TAB), opened), []);
        let at = keys.wakes_at().unwrap();
        assert_eq!(at, opened + APART);
        assert_eq!(keys.on(Heard::Time, at), [Did::Press(TAB), Did::LetGo]);
    }

    /// The next press of the hotkey, before this one is over.
    #[test]
    fn a_key_pressed_after_letting_go_counts_no_more() {
        let opened = Instant::now();
        let mut keys = opened_at(opened);
        assert_eq!(keys.on(LET_GO, opened), []);
        assert_eq!(keys.on(Heard::Tapped(TAB), opened), []);
        assert_eq!(keys.on(Heard::Time, opened + APART), [Did::LetGo]);
    }

    #[test]
    fn a_key_the_tap_does_not_hear_counts_after_a_short_wait() {
        let opened = Instant::now();
        let now = opened + Duration::from_secs(1);
        let mut keys = opened_at(opened);
        assert_eq!(keys.on(Heard::Given(RIGHT), now), []);
        assert_eq!(keys.wakes_at(), Some(now + APART));
        assert_eq!(keys.on(Heard::Time, now + APART), [Did::Press(RIGHT)]);
    }

    /// A Mac that is busy gives Hako a key long after the tap told of it.
    #[test]
    fn a_key_the_tap_told_of_counts_once_however_late_hako_is_given_it() {
        let opened = Instant::now();
        let mut keys = opened_at(opened);
        assert_eq!(keys.on(Heard::Tapped(TAB), opened), [Did::Press(TAB)]);
        let late = opened + APART * 10;
        assert_eq!(keys.on(Heard::Time, late), []);
        assert_eq!(keys.on(Heard::Given(TAB), late), []);
        assert_eq!(keys.wakes_at(), None);
    }

    #[test]
    fn a_key_another_app_was_given_holds_up_nothing() {
        let opened = Instant::now();
        let now = opened + Duration::from_millis(50);
        let mut keys = opened_at(opened);
        // Before the list has the keyboard.
        assert_eq!(keys.on(Heard::Tapped(RIGHT), now), [Did::Press(RIGHT)]);
        assert_eq!(keys.wakes_at(), None);
        for _ in 0..2 {
            assert_eq!(keys.on(Heard::Tapped(RIGHT), now), [Did::Press(RIGHT)]);
            assert_eq!(keys.on(Heard::Given(RIGHT), now), []);
        }
        assert_eq!(keys.wakes_at(), None);
    }
}
