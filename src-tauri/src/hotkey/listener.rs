//! What Hako listens for system-wide, and choosing another hotkey by pressing
//! it. Nothing here asks macOS anything: that goes through [`Mac`].
//!
//! While a hotkey is chosen, Hako takes the shortcuts of macOS as its own, so
//! that Command+Space is heard here and does not open Spotlight. They are given
//! back however choosing ends. When it ends with keys, that is once what is held
//! with the key, such as Command, is let go: macOS can still act on a shortcut
//! that it gets back right after its key, and a held key repeats, which would
//! press what was given back or just chosen.

use super::Action;
use super::key::{Hotkey, Keys};

/// What macOS does for the hotkeys.
pub trait Mac {
    /// Has macOS tell of the keys under the number. With `alone`, it tells no
    /// one else, itself included.
    fn register(&self, id: u32, keys: Keys, alone: bool) -> Result<(), String>;
    fn unregister(&self, id: u32);
    /// The shortcuts macOS has itself and that are on.
    fn shortcuts(&self) -> Result<Vec<Keys>, String>;
    /// Starts or stops telling of every key pressed in the windows of Hako.
    fn watch_keys(&self, on: bool);
}

/// How choosing a hotkey ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Unchanged,
    Changed(Hotkey),
    /// Pressed, but it is a shortcut of macOS.
    Refused(Hotkey),
}

/// What came of something macOS told of.
#[derive(Debug, PartialEq, Eq)]
pub struct Heard<T> {
    /// Whether no one else is to have the key.
    pub kept: bool,
    pub act: Option<Action>,
    /// What [`Listener::choose`] was given, and how choosing ended.
    pub ended: Option<(T, End)>,
}

impl<T> Heard<T> {
    fn kept(kept: bool) -> Heard<T> {
        Heard {
            kept,
            act: None,
            ended: None,
        }
    }
}

struct Hold {
    action: Action,
    hotkey: Hotkey,
    /// Nothing when macOS did not take it.
    id: Option<u32>,
}

struct Choosing<T> {
    action: Action,
    /// The shortcuts of macOS, all of them.
    shortcuts: Vec<Keys>,
    /// The ones macOS lets Hako have meanwhile.
    taken: Vec<(u32, Keys)>,
    stage: Stage<T>,
}

enum Stage<T> {
    /// Waiting for a key, and who asked.
    Open(T),
    /// Ended with keys that are not let go yet.
    Held(Held),
}

struct Held {
    hotkey: Hotkey,
    /// Whether the keys are still pressed together: Command and the like are, or
    /// the key alone where there are none. Until then they are not pressed anew.
    together: bool,
    /// Whether the key is, as far as macOS tells: with Command held, the windows
    /// of Hako are not told of it.
    key: bool,
}

pub struct Listener<M, T> {
    mac: M,
    last_id: u32,
    holds: Vec<Hold>,
    choosing: Option<Choosing<T>>,
}

impl<M: Mac, T> Listener<M, T> {
    pub fn new(mac: M) -> Listener<M, T> {
        Listener {
            mac,
            last_id: 0,
            holds: Vec::new(),
            choosing: None,
        }
    }

    /// Starts listening for the hotkey of an action. It counts as the hotkey
    /// even when macOS does not take it.
    pub fn listen(&mut self, action: Action, hotkey: Hotkey) -> Result<(), String> {
        let registered = self.register(hotkey.into(), false);
        self.holds.push(Hold {
            action,
            hotkey,
            id: registered.as_ref().ok().copied(),
        });
        registered.map(|_| ())
    }

    pub fn hotkey(&self, action: Action) -> Option<Hotkey> {
        let hold = self.holds.iter().find(|hold| hold.action == action);
        hold.map(|hold| hold.hotkey)
    }

    /// Has the next key that can be one become the hotkey of the action. What
    /// was `asked` comes back with how it ended. One that is still choosing is
    /// stopped first ([`Listener::stop`]).
    pub fn choose(&mut self, action: Action, asked: T) -> Result<(), String> {
        self.finish();
        let shortcuts = self.mac.shortcuts()?;
        // The rest macOS lets no app have: it acts on them, and they are not
        // heard here.
        let taken = shortcuts
            .iter()
            .filter_map(|keys| Some((self.register(*keys, true).ok()?, *keys)))
            .collect();
        self.mac.watch_keys(true);
        self.choosing = Some(Choosing {
            action,
            shortcuts,
            taken,
            stage: Stage::Open(asked),
        });
        Ok(())
    }

    /// Ends choosing with the hotkey as it was, and gives everything back.
    pub fn stop(&mut self) -> Option<(T, End)> {
        match self.finish()? {
            Stage::Open(asked) => Some((asked, End::Unchanged)),
            Stage::Held(_) => None,
        }
    }

    /// A key registered with macOS was pressed. A held one may be told of
    /// again.
    pub fn hotkey_pressed(&mut self, id: u32) -> Heard<T> {
        let Some(keys) = self.registered_as(id) else {
            return Heard::kept(true);
        };
        match self.stage() {
            Some(Stage::Open(_)) => return self.chosen(keys),
            Some(Stage::Held(held)) if held.together && held.hotkey == keys.hotkey => {
                return Heard::kept(true);
            }
            Some(Stage::Held(_)) => {
                self.finish();
            }
            None => {}
        }
        Heard {
            act: self
                .holds
                .iter()
                .find(|hold| hold.id == Some(id))
                .map(|hold| hold.action),
            ..Heard::kept(true)
        }
    }

    pub fn hotkey_released(&mut self, id: u32) {
        if let Some(keys) = self.registered_as(id) {
            self.key_released(keys.hotkey.key);
        }
    }

    /// A key was pressed in a window of Hako, or repeats as it is held.
    pub fn key_pressed(&mut self, keys: Keys, repeated: bool) -> Heard<T> {
        match self.stage() {
            Some(_) if repeated => Heard::kept(true),
            Some(Stage::Open(_)) => self.chosen(keys),
            Some(Stage::Held(_)) => {
                self.finish();
                Heard::kept(false)
            }
            None => Heard::kept(false),
        }
    }

    /// Returns whether no one else is to hear of it.
    pub fn key_released(&mut self, key: u16) -> bool {
        self.let_go(|held| {
            let released = held.hotkey.key == key;
            if released {
                held.key = false;
                held.together &= held.hotkey.has_modifiers();
            }
            released
        })
    }

    /// Nothing of Control, Option, Shift and Command is held any more.
    pub fn modifiers_released(&mut self) {
        self.let_go(|held| {
            held.together &= !held.hotkey.has_modifiers();
            false
        });
    }

    /// Changes what is still held of the keys that ended it, and gives back what
    /// was waiting for that.
    fn let_go(&mut self, change: impl FnOnce(&mut Held) -> bool) -> bool {
        let Some(Choosing {
            taken,
            stage: Stage::Held(held),
            ..
        }) = &mut self.choosing
        else {
            return false;
        };
        let kept = change(held);
        if !held.together {
            for (id, _) in taken.drain(..) {
                self.mac.unregister(id);
            }
            if !held.key {
                self.finish();
            }
        }
        kept
    }

    /// A key was pressed while a hotkey is chosen.
    fn chosen(&mut self, keys: Keys) -> Heard<T> {
        let Some(choosing) = &self.choosing else {
            return Heard::kept(false);
        };
        let action = choosing.action;
        if keys.is_tab() {
            return Heard {
                ended: self.stop(),
                ..Heard::kept(false)
            };
        }
        let end = if keys.is_escape() || self.hotkey(action) == Some(keys.hotkey) {
            End::Unchanged
        } else if !keys.can_be_hotkey() {
            return Heard::kept(true);
        } else if choosing.shortcuts.iter().any(|one| one.is(keys.hotkey)) {
            End::Refused(keys.hotkey)
        } else {
            match self.change(action, keys.hotkey) {
                Ok(()) => End::Changed(keys.hotkey),
                Err(error) => {
                    log::error!("failed to register the hotkey that was chosen: {error}");
                    End::Unchanged
                }
            }
        };
        let held = Stage::Held(Held {
            hotkey: keys.hotkey,
            together: true,
            key: true,
        });
        let stage = self
            .choosing
            .as_mut()
            .map(|choosing| std::mem::replace(&mut choosing.stage, held));
        Heard {
            ended: match stage {
                Some(Stage::Open(asked)) => Some((asked, end)),
                _ => None,
            },
            ..Heard::kept(true)
        }
    }

    /// The hotkey before is let go once macOS has taken the new one.
    fn change(&mut self, action: Action, hotkey: Hotkey) -> Result<(), String> {
        let id = self.register(hotkey.into(), false)?;
        if let Some(hold) = self.holds.iter_mut().find(|hold| hold.action == action) {
            hold.hotkey = hotkey;
            if let Some(before) = hold.id.replace(id) {
                self.mac.unregister(before);
            }
        }
        Ok(())
    }

    /// Gives back what choosing took.
    fn finish(&mut self) -> Option<Stage<T>> {
        let choosing = self.choosing.take()?;
        self.mac.watch_keys(false);
        for (id, _) in &choosing.taken {
            self.mac.unregister(*id);
        }
        Some(choosing.stage)
    }

    fn register(&mut self, keys: Keys, alone: bool) -> Result<u32, String> {
        self.last_id += 1;
        self.mac.register(self.last_id, keys, alone)?;
        Ok(self.last_id)
    }

    fn registered_as(&self, id: u32) -> Option<Keys> {
        let own = self.holds.iter().find(|hold| hold.id == Some(id));
        own.map(|hold| hold.hotkey.into()).or_else(|| {
            let taken = &self.choosing.as_ref()?.taken;
            taken
                .iter()
                .find(|(taken, _)| *taken == id)
                .map(|(_, keys)| *keys)
        })
    }

    fn stage(&self) -> Option<&Stage<T>> {
        self.choosing.as_ref().map(|choosing| &choosing.stage)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use super::*;

    const A: u16 = 0;
    const K: u16 = 40;
    const TAB: u16 = 48;
    const SPACE: u16 = 49;
    const ESCAPE: u16 = 53;
    const F5: u16 = 96;
    const UP: u16 = 126;

    #[derive(Default)]
    struct FakeMac {
        shortcuts: Vec<Keys>,
        /// The shortcuts macOS lets no app have.
        kept: Vec<Keys>,
        /// What it registers for no reason to be seen.
        fails: Option<Hotkey>,
        registered: RefCell<BTreeMap<u32, (Keys, bool)>>,
        watching: Cell<bool>,
    }

    impl Mac for Rc<FakeMac> {
        fn register(&self, id: u32, keys: Keys, alone: bool) -> Result<(), String> {
            if self.fails == Some(keys.hotkey) || (alone && self.kept.contains(&keys)) {
                return Err("no".to_owned());
            }
            let before = self.registered.borrow_mut().insert(id, (keys, alone));
            assert_eq!(before, None, "{id} is registered once");
            Ok(())
        }

        fn unregister(&self, id: u32) {
            let before = self.registered.borrow_mut().remove(&id);
            assert!(before.is_some(), "{id} was registered");
        }

        fn shortcuts(&self) -> Result<Vec<Keys>, String> {
            Ok(self.shortcuts.clone())
        }

        fn watch_keys(&self, on: bool) {
            self.watching.set(on);
        }
    }

    impl FakeMac {
        /// The hotkeys Hako has, and the shortcuts of macOS it has taken.
        fn now(&self) -> (Vec<Hotkey>, usize) {
            let registered = self.registered.borrow();
            let own = registered
                .values()
                .filter(|(_, alone)| !alone)
                .map(|(keys, _)| keys.hotkey)
                .collect::<Vec<_>>();
            let taken = registered.len() - own.len();
            (own, taken)
        }

        fn id_of(&self, hotkey: Hotkey) -> u32 {
            let registered = self.registered.borrow();
            let found = registered
                .iter()
                .find(|(_, (keys, _))| keys.hotkey == hotkey);
            *found.expect("the keys are registered").0
        }
    }

    fn keys(key: u16, held: &str) -> Keys {
        Keys {
            hotkey: Hotkey {
                key,
                control: held.contains('⌃'),
                option: held.contains('⌥'),
                shift: held.contains('⇧'),
                command: held.contains('⌘'),
            },
            function: held.contains("fn"),
        }
    }

    fn command_space() -> Keys {
        keys(SPACE, "⌘")
    }

    fn mission_control() -> Keys {
        keys(UP, "⌃fn")
    }

    /// A Mac with two shortcuts of its own, one of which no app gets.
    fn mac() -> FakeMac {
        FakeMac {
            shortcuts: vec![command_space(), mission_control()],
            kept: vec![mission_control()],
            ..FakeMac::default()
        }
    }

    type Asked = &'static str;

    fn listening(mac: FakeMac) -> (Rc<FakeMac>, Listener<Rc<FakeMac>, Asked>) {
        let mac = Rc::new(mac);
        let mut listener = Listener::new(Rc::clone(&mac));
        listener
            .listen(Action::Launcher, Hotkey::OPTION_SPACE)
            .expect("listens");
        (mac, listener)
    }

    fn choosing(mac: FakeMac) -> (Rc<FakeMac>, Listener<Rc<FakeMac>, Asked>) {
        let (mac, mut listener) = listening(mac);
        listener.choose(Action::Launcher, "page").expect("chooses");
        assert_eq!(mac.now(), (vec![Hotkey::OPTION_SPACE], 1));
        assert!(mac.watching.get());
        (mac, listener)
    }

    /// Lets go of a key and what is held with it.
    fn let_go(listener: &mut Listener<Rc<FakeMac>, Asked>, keys: Keys) {
        assert!(listener.key_released(keys.hotkey.key));
        listener.modifiers_released();
    }

    fn assert_given_back(mac: &FakeMac, hotkey: Hotkey) {
        assert_eq!(mac.now(), (vec![hotkey], 0));
        assert!(!mac.watching.get());
    }

    fn assert_works(mac: &FakeMac, listener: &mut Listener<Rc<FakeMac>, Asked>, hotkey: Hotkey) {
        assert_eq!(listener.hotkey(Action::Launcher), Some(hotkey));
        let heard = listener.hotkey_pressed(mac.id_of(hotkey));
        assert_eq!(heard.act, Some(Action::Launcher));
        assert_eq!(heard.ended, None);
    }

    #[test]
    fn the_hotkey_does_what_it_is_for() {
        let (mac, mut listener) = listening(mac());
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
        assert_eq!(listener.hotkey_pressed(99).act, None);
    }

    #[test]
    fn a_hotkey_macos_does_not_take_is_still_the_hotkey() {
        let mac = Rc::new(FakeMac {
            fails: Some(Hotkey::OPTION_SPACE),
            ..mac()
        });
        let mut listener: Listener<_, Asked> = Listener::new(Rc::clone(&mac));
        let listens = listener.listen(Action::Launcher, Hotkey::OPTION_SPACE);
        assert!(listens.is_err());
        assert_eq!(
            listener.hotkey(Action::Launcher),
            Some(Hotkey::OPTION_SPACE)
        );
    }

    #[test]
    fn a_key_with_command_option_or_control_and_a_function_key_become_the_hotkey() {
        for pressed in [
            keys(K, "⌘"),
            keys(K, "⌥"),
            keys(K, "⌃⇧"),
            keys(F5, "fn"),
            keys(TAB, "⌃"),
            keys(ESCAPE, "⌥"),
        ] {
            let (mac, mut listener) = choosing(mac());
            let heard = listener.key_pressed(pressed, false);
            assert!(heard.kept);
            assert_eq!(heard.ended, Some(("page", End::Changed(pressed.hotkey))));
            let_go(&mut listener, pressed);
            assert_given_back(&mac, pressed.hotkey);
            assert_works(&mac, &mut listener, pressed.hotkey);
        }
    }

    #[test]
    fn a_shortcut_of_macos_is_refused_whichever_way_it_is_heard() {
        let (mac, mut listener) = choosing(mac());
        let id = mac.id_of(command_space().hotkey);
        let refused = End::Refused(command_space().hotkey);
        assert_eq!(listener.hotkey_pressed(id).ended, Some(("page", refused)));
        // macOS would still act on it, were it given back before Command is let go.
        listener.hotkey_released(id);
        assert_eq!(mac.now().1, 1);
        listener.modifiers_released();
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);

        let (mac, mut listener) = choosing(self::mac());
        let heard = listener.key_pressed(mission_control(), false);
        assert!(heard.kept);
        assert_eq!(
            heard.ended,
            Some(("page", End::Refused(mission_control().hotkey)))
        );
        let_go(&mut listener, mission_control());
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn a_key_macos_does_not_take_leaves_the_hotkey_as_it_was() {
        let (mac, mut listener) = choosing(FakeMac {
            fails: Some(keys(K, "⌘").hotkey),
            ..mac()
        });
        let heard = listener.key_pressed(keys(K, "⌘"), false);
        assert_eq!(heard.ended, Some(("page", End::Unchanged)));
        let_go(&mut listener, keys(K, "⌘"));
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn keys_that_cannot_be_a_hotkey_are_kept_from_the_page_and_change_nothing() {
        let (mac, mut listener) = choosing(mac());
        for pressed in [
            keys(A, ""),
            keys(A, "⇧"),
            keys(UP, "fn"),
            keys(SPACE, ""),
            // With fn, which a hotkey does not have.
            keys(K, "⌃fn"),
            keys(SPACE, "⌘fn"),
        ] {
            assert_eq!(listener.key_pressed(pressed, false), Heard::kept(true));
            assert!(!listener.key_released(pressed.hotkey.key));
        }
        assert_eq!(mac.now(), (vec![Hotkey::OPTION_SPACE], 1));
        let heard = listener.key_pressed(keys(K, "⌘"), false);
        assert!(heard.ended.is_some());
    }

    #[test]
    fn the_repeats_of_the_key_that_started_it_are_not_a_choice() {
        let (_mac, mut listener) = choosing(mac());
        assert_eq!(
            listener.key_pressed(keys(F5, "fn"), true),
            Heard::kept(true)
        );
    }

    #[test]
    fn escape_ends_it_with_the_hotkey_as_it_was() {
        let (mac, mut listener) = choosing(mac());
        let heard = listener.key_pressed(keys(ESCAPE, ""), false);
        assert!(heard.kept);
        assert_eq!(heard.ended, Some(("page", End::Unchanged)));
        listener.key_released(ESCAPE);
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn tab_ends_it_and_goes_on_to_the_next_field() {
        for held in ["", "⇧"] {
            let (mac, mut listener) = choosing(mac());
            let heard = listener.key_pressed(keys(TAB, held), false);
            assert!(!heard.kept);
            assert_eq!(heard.ended, Some(("page", End::Unchanged)));
            assert_given_back(&mac, Hotkey::OPTION_SPACE);
        }
    }

    #[test]
    fn stopping_ends_it_with_the_hotkey_as_it_was() {
        let (mac, mut listener) = choosing(mac());
        assert_eq!(listener.stop(), Some(("page", End::Unchanged)));
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
        assert_eq!(listener.stop(), None);
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn the_hotkey_itself_ends_it_and_does_nothing_else() {
        let (mac, mut listener) = choosing(mac());
        let id = mac.id_of(Hotkey::OPTION_SPACE);
        let heard = listener.hotkey_pressed(id);
        assert_eq!(heard.act, None);
        assert_eq!(heard.ended, Some(("page", End::Unchanged)));
        // As it repeats while it is held.
        assert_eq!(listener.hotkey_pressed(id).act, None);
        listener.hotkey_released(id);
        listener.modifiers_released();
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn the_hotkey_can_be_kept_though_it_is_a_shortcut_of_macos() {
        let own = Keys {
            hotkey: Hotkey::OPTION_SPACE,
            function: false,
        };
        let (_mac, mut listener) = listening(FakeMac {
            shortcuts: vec![own],
            ..FakeMac::default()
        });
        listener.choose(Action::Launcher, "page").expect("chooses");
        let heard = listener.key_pressed(own, false);
        assert_eq!(heard.ended, Some(("page", End::Unchanged)));
    }

    #[test]
    fn until_the_keys_are_let_go_their_repeats_reach_no_one() {
        let (mac, mut listener) = choosing(mac());
        listener.key_pressed(keys(K, "⌘"), false);
        assert_eq!(mac.now().1, 1);
        assert_eq!(listener.key_pressed(keys(K, "⌘"), true), Heard::kept(true));
        let id = mac.id_of(keys(K, "⌘").hotkey);
        assert_eq!(listener.hotkey_pressed(id).act, None);

        // Command is let go first, and the key goes on repeating without it.
        listener.modifiers_released();
        assert_eq!(mac.now(), (vec![keys(K, "⌘").hotkey], 0));
        assert_eq!(listener.key_pressed(keys(K, ""), true), Heard::kept(true));
        assert!(listener.key_released(K));
        assert_given_back(&mac, keys(K, "⌘").hotkey);
    }

    #[test]
    fn the_hotkey_works_once_the_keys_held_with_it_are_let_go() {
        // With Command held, macOS may not tell of the key that is let go.
        let (mac, mut listener) = choosing(mac());
        listener.key_pressed(keys(K, "⌘"), false);
        listener.modifiers_released();
        assert_works(&mac, &mut listener, keys(K, "⌘").hotkey);
        assert_given_back(&mac, keys(K, "⌘").hotkey);
    }

    #[test]
    fn a_key_pressed_once_the_others_are_let_go_is_heard_as_ever() {
        let (mac, mut listener) = choosing(mac());
        listener.key_pressed(keys(K, "⌘"), false);
        listener.modifiers_released();
        assert_eq!(listener.key_pressed(keys(K, ""), false), Heard::kept(false));
        assert_given_back(&mac, keys(K, "⌘").hotkey);
    }

    #[test]
    fn keys_held_before_one_is_pressed_do_not_end_it() {
        let (mac, mut listener) = choosing(mac());
        listener.modifiers_released();
        assert_eq!(mac.now().1, 1);
        assert!(listener.key_pressed(keys(K, "⌘"), false).ended.is_some());
    }

    #[test]
    fn leaving_the_window_with_the_key_held_gives_everything_back() {
        let (mac, mut listener) = choosing(mac());
        listener.key_pressed(keys(K, "⌘"), false);
        assert_eq!(listener.stop(), None);
        assert_given_back(&mac, keys(K, "⌘").hotkey);
    }

    #[test]
    fn another_key_pressed_after_it_ended_is_heard_as_ever() {
        let (mac, mut listener) = choosing(mac());
        listener.key_pressed(keys(K, "⌘"), false);
        assert_eq!(listener.key_pressed(keys(A, ""), false), Heard::kept(false));
        assert_given_back(&mac, keys(K, "⌘").hotkey);
    }

    #[test]
    fn another_hotkey_can_be_chosen_with_the_last_key_still_held() {
        let (mac, mut listener) = choosing(mac());
        listener.key_pressed(keys(K, "⌘"), false);
        listener.choose(Action::Launcher, "again").expect("chooses");
        assert_eq!(mac.now(), (vec![keys(K, "⌘").hotkey], 1));
        let heard = listener.key_pressed(keys(A, "⌘"), false);
        assert_eq!(
            heard.ended,
            Some(("again", End::Changed(keys(A, "⌘").hotkey)))
        );
    }
}
