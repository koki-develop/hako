//! What Hako listens for system-wide, and choosing another hotkey by pressing
//! it. Nothing here asks macOS anything: that goes through [`Mac`].
//!
//! While a hotkey is chosen, Hako registers the shortcuts of macOS too: no
//! window is told of Command+Space, and this way it is heard here and can be
//! chosen. macOS acts on it all the same, then and as the hotkey, so Spotlight
//! opens as well: only an app that may control the Mac (Accessibility) can keep
//! macOS from that. An exclusive registration does not, though Carbon's headers
//! read as if it did.

use super::Action;
use super::key::{Hotkey, Keys};

/// What macOS does for the hotkeys.
pub trait Mac {
    /// Has macOS tell of the keys under the number. It takes the same keys from
    /// Hako once.
    fn register(&self, id: u32, keys: Keys) -> Result<(), String>;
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
    /// Nothing until it is registered, and when macOS did not take it.
    id: Option<u32>,
}

enum Stage<T> {
    Choosing(Choosing<T>),
    /// Ended with keys that are not let go yet. They repeat, which would press
    /// what was just chosen.
    Held(Held),
}

struct Choosing<T> {
    action: Action,
    asked: T,
    /// The shortcuts of macOS that Hako hears of meanwhile.
    heard: Vec<(u32, Keys)>,
}

struct Held {
    hotkey: Hotkey,
    /// Whether the keys are still pressed together, as far as macOS tells. Until
    /// they are not, they are not pressed anew.
    together: bool,
    /// Whether the key is, as far as macOS tells: with Command held, the windows
    /// of Hako are not told of it.
    key: bool,
}

pub struct Listener<M, T> {
    mac: M,
    last_id: u32,
    holds: Vec<Hold>,
    stage: Option<Stage<T>>,
}

impl<M: Mac, T> Listener<M, T> {
    pub fn new(mac: M) -> Listener<M, T> {
        Listener {
            mac,
            last_id: 0,
            holds: Vec::new(),
            stage: None,
        }
    }

    /// Has an action have the hotkey, once, which does nothing yet.
    pub fn keep(&mut self, action: Action, hotkey: Hotkey) {
        self.holds.push(Hold {
            action,
            hotkey,
            id: None,
        });
    }

    /// Registers the hotkeys that are not registered yet, and says how many. One
    /// macOS does not take stays the hotkey.
    pub fn listen(&mut self) -> Result<usize, String> {
        let waiting: Vec<_> = self
            .holds
            .iter()
            .filter(|hold| hold.id.is_none())
            .map(|hold| (hold.action, hold.hotkey))
            .collect();
        for (action, hotkey) in &waiting {
            self.change(*action, *hotkey)?;
        }
        Ok(waiting.len())
    }

    pub fn hotkey(&self, action: Action) -> Option<Hotkey> {
        let hold = self.holds.iter().find(|hold| hold.action == action);
        hold.map(|hold| hold.hotkey)
    }

    /// Has the next key that can be one become the hotkey of the action. What
    /// was `asked` comes back with how it ended. One that is still choosing is
    /// stopped first ([`Listener::stop`]).
    pub fn choose(&mut self, action: Action, asked: T) -> Result<(), String> {
        self.end(None);
        // macOS takes each once, and the hotkey may be one of them. It never tells
        // of some, such as Control+Up.
        let heard = self
            .mac
            .shortcuts()?
            .into_iter()
            .filter_map(|keys| Some((self.register(keys).ok()?, keys)))
            .collect();
        self.mac.watch_keys(true);
        self.stage = Some(Stage::Choosing(Choosing {
            action,
            asked,
            heard,
        }));
        Ok(())
    }

    /// Ends choosing with the hotkey as it was.
    pub fn stop(&mut self) -> Option<(T, End)> {
        self.end(None).map(|asked| (asked, End::Unchanged))
    }

    /// A key registered with macOS was pressed. A held one may be told of
    /// again.
    pub fn hotkey_pressed(&mut self, id: u32) -> Heard<T> {
        let Some(keys) = self.registered_as(id) else {
            return Heard::kept(true);
        };
        match &self.stage {
            Some(Stage::Choosing(_)) => return self.chosen(keys),
            Some(Stage::Held(held)) if held.together && held.hotkey == keys.hotkey => {
                return Heard::kept(true);
            }
            Some(Stage::Held(_)) => {
                self.end(None);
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
        match &self.stage {
            Some(_) if repeated => Heard::kept(true),
            Some(Stage::Choosing(_)) => self.chosen(keys),
            Some(Stage::Held(_)) => {
                self.end(None);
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
                held.together = false;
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

    /// Changes what is still held of the keys that ended it.
    fn let_go(&mut self, change: impl FnOnce(&mut Held) -> bool) -> bool {
        let Some(Stage::Held(held)) = &mut self.stage else {
            return false;
        };
        let kept = change(held);
        if !held.together && !held.key {
            self.end(None);
        }
        kept
    }

    /// A key was pressed while a hotkey is chosen.
    fn chosen(&mut self, keys: Keys) -> Heard<T> {
        let Some(Stage::Choosing(choosing)) = &self.stage else {
            return Heard::kept(false);
        };
        let action = choosing.action;
        if keys.is_tab() {
            return Heard {
                ended: self.stop(),
                ..Heard::kept(false)
            };
        }
        let unchanged = keys.is_escape() || self.listens_for(action, keys.hotkey);
        if !unchanged && !keys.can_be_hotkey() {
            return Heard::kept(true);
        }
        // This lets go of the shortcuts of macOS, one of which may be the hotkey
        // from now on.
        let asked = self.end(Some(Held {
            hotkey: keys.hotkey,
            together: true,
            key: true,
        }));
        let end = if unchanged {
            End::Unchanged
        } else {
            match self.change(action, keys.hotkey) {
                Ok(()) => End::Changed(keys.hotkey),
                Err(error) => {
                    log::error!("failed to register the hotkey that was chosen: {error}");
                    End::Unchanged
                }
            }
        };
        Heard {
            ended: asked.map(|asked| (asked, end)),
            ..Heard::kept(true)
        }
    }

    fn listens_for(&self, action: Action, hotkey: Hotkey) -> bool {
        self.holds
            .iter()
            .any(|hold| hold.action == action && hold.hotkey == hotkey && hold.id.is_some())
    }

    /// The hotkey before is let go once macOS has taken the new one.
    fn change(&mut self, action: Action, hotkey: Hotkey) -> Result<(), String> {
        let id = self.register(hotkey.into())?;
        if let Some(hold) = self.holds.iter_mut().find(|hold| hold.action == action) {
            hold.hotkey = hotkey;
            if let Some(before) = hold.id.replace(id) {
                self.mac.unregister(before);
            }
        }
        Ok(())
    }

    /// Ends the stage it is at, if any, and waits for the keys that are `held`.
    /// Returns who asked for a hotkey and has no answer yet.
    fn end(&mut self, held: Option<Held>) -> Option<T> {
        let before = std::mem::replace(&mut self.stage, held.map(Stage::Held))?;
        if self.stage.is_none() {
            self.mac.watch_keys(false);
        }
        let Stage::Choosing(choosing) = before else {
            return None;
        };
        for (id, _) in &choosing.heard {
            self.mac.unregister(*id);
        }
        Some(choosing.asked)
    }

    fn register(&mut self, keys: Keys) -> Result<u32, String> {
        self.last_id += 1;
        self.mac.register(self.last_id, keys)?;
        Ok(self.last_id)
    }

    fn registered_as(&self, id: u32) -> Option<Keys> {
        let own = self.holds.iter().find(|hold| hold.id == Some(id));
        if let Some(hold) = own {
            return Some(hold.hotkey.into());
        }
        let Some(Stage::Choosing(choosing)) = &self.stage else {
            return None;
        };
        let heard = choosing.heard.iter().find(|(heard, _)| *heard == id);
        heard.map(|(_, keys)| *keys)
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
        /// What it does not register, for no reason to be seen.
        fails: Option<Hotkey>,
        registered: RefCell<BTreeMap<u32, Keys>>,
        watching: Cell<bool>,
    }

    impl Mac for Rc<FakeMac> {
        fn register(&self, id: u32, keys: Keys) -> Result<(), String> {
            let taken = self.registered.borrow().values().any(|one| *one == keys);
            if taken || self.fails == Some(keys.hotkey) {
                return Err("no".to_owned());
            }
            let before = self.registered.borrow_mut().insert(id, keys);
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
        /// What is registered now.
        fn now(&self) -> Vec<Hotkey> {
            let registered = self.registered.borrow();
            registered.values().map(|keys| keys.hotkey).collect()
        }

        fn id_of(&self, hotkey: Hotkey) -> u32 {
            let registered = self.registered.borrow();
            let found = registered.iter().find(|(_, keys)| keys.hotkey == hotkey);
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

    /// A Mac with a shortcut of its own.
    fn mac() -> FakeMac {
        FakeMac {
            shortcuts: vec![command_space()],
            ..FakeMac::default()
        }
    }

    type Asked = &'static str;

    fn listening(mac: FakeMac) -> (Rc<FakeMac>, Listener<Rc<FakeMac>, Asked>) {
        let mac = Rc::new(mac);
        let mut listener = Listener::new(Rc::clone(&mac));
        listener.keep(Action::Launcher, Hotkey::OPTION_SPACE);
        assert_eq!(listener.listen(), Ok(1));
        (mac, listener)
    }

    /// With the hotkey kept and nothing listened for yet.
    fn keeping(mac: FakeMac) -> (Rc<FakeMac>, Listener<Rc<FakeMac>, Asked>) {
        let mac = Rc::new(mac);
        let mut listener = Listener::new(Rc::clone(&mac));
        listener.keep(Action::Launcher, Hotkey::OPTION_SPACE);
        (mac, listener)
    }

    fn choosing(mac: FakeMac) -> (Rc<FakeMac>, Listener<Rc<FakeMac>, Asked>) {
        let (mac, mut listener) = listening(mac);
        listener.choose(Action::Launcher, "page").expect("chooses");
        assert_eq!(mac.now(), [Hotkey::OPTION_SPACE, command_space().hotkey]);
        assert!(mac.watching.get());
        (mac, listener)
    }

    /// Lets go of a key and what is held with it.
    fn let_go(listener: &mut Listener<Rc<FakeMac>, Asked>, keys: Keys) {
        assert!(listener.key_released(keys.hotkey.key));
        listener.modifiers_released();
    }

    fn assert_given_back(mac: &FakeMac, hotkey: Hotkey) {
        assert_eq!(mac.now(), [hotkey]);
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
        let (_mac, mut listener) = keeping(FakeMac {
            fails: Some(Hotkey::OPTION_SPACE),
            ..mac()
        });
        assert!(listener.listen().is_err());
        assert_eq!(
            listener.hotkey(Action::Launcher),
            Some(Hotkey::OPTION_SPACE)
        );
    }

    #[test]
    fn a_hotkey_is_registered_once_it_is_listened_for() {
        let (mac, mut listener) = keeping(mac());
        assert_eq!(mac.now(), []);
        assert_eq!(
            listener.hotkey(Action::Launcher),
            Some(Hotkey::OPTION_SPACE)
        );
        assert_eq!(listener.listen(), Ok(1));
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
        assert_eq!(listener.listen(), Ok(0));
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn a_hotkey_chosen_before_it_is_listened_for_works_at_once() {
        for pressed in [keys(K, "⌃⌥"), Hotkey::OPTION_SPACE.into()] {
            let (mac, mut listener) = keeping(mac());
            listener.choose(Action::Launcher, "page").expect("chooses");
            let heard = listener.key_pressed(pressed, false);
            assert_eq!(heard.ended, Some(("page", End::Changed(pressed.hotkey))));
            let_go(&mut listener, pressed);
            assert_works(&mac, &mut listener, pressed.hotkey);
            assert_eq!(listener.listen(), Ok(0));
            assert_given_back(&mac, pressed.hotkey);
        }
    }

    #[test]
    fn stopping_before_it_is_listened_for_registers_nothing() {
        let (mac, mut listener) = keeping(mac());
        listener.choose(Action::Launcher, "page").expect("chooses");
        assert_eq!(listener.stop(), Some(("page", End::Unchanged)));
        assert_eq!(mac.now(), []);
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
    fn a_shortcut_of_macos_becomes_the_hotkey_too() {
        let (mac, mut listener) = choosing(mac());
        let id = mac.id_of(command_space().hotkey);
        let changed = End::Changed(command_space().hotkey);
        assert_eq!(listener.hotkey_pressed(id).ended, Some(("page", changed)));
        assert_eq!(mac.now(), [command_space().hotkey]);
        // As it repeats while it is held.
        let id = mac.id_of(command_space().hotkey);
        assert_eq!(listener.hotkey_pressed(id).act, None);
        let_go(&mut listener, command_space());
        assert_given_back(&mac, command_space().hotkey);
        assert_works(&mac, &mut listener, command_space().hotkey);

        // Another can be chosen after it, and so can it be again.
        listener.choose(Action::Launcher, "again").expect("chooses");
        let heard = listener.key_pressed(keys(K, "⌘"), false);
        assert_eq!(
            heard.ended,
            Some(("again", End::Changed(keys(K, "⌘").hotkey)))
        );
        let_go(&mut listener, keys(K, "⌘"));
        listener.choose(Action::Launcher, "back").expect("chooses");
        let id = mac.id_of(command_space().hotkey);
        assert_eq!(listener.hotkey_pressed(id).ended, Some(("back", changed)));
    }

    #[test]
    fn spotlight_that_takes_the_keyboard_leaves_the_hotkey_changed() {
        let (mac, mut listener) = choosing(mac());
        listener.hotkey_pressed(mac.id_of(command_space().hotkey));
        assert_eq!(listener.stop(), None);
        assert_given_back(&mac, command_space().hotkey);
        assert_works(&mac, &mut listener, command_space().hotkey);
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
        assert_eq!(mac.now(), [Hotkey::OPTION_SPACE, command_space().hotkey]);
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
        assert_eq!(mac.now(), [keys(K, "⌘").hotkey]);
        assert_eq!(listener.key_pressed(keys(K, "⌘"), true), Heard::kept(true));
        let id = mac.id_of(keys(K, "⌘").hotkey);
        assert_eq!(listener.hotkey_pressed(id).act, None);

        // Command is let go first, and the key goes on repeating without it.
        listener.modifiers_released();
        assert_eq!(listener.key_pressed(keys(K, ""), true), Heard::kept(true));
        assert!(listener.key_released(K));
        assert_given_back(&mac, keys(K, "⌘").hotkey);
    }

    #[test]
    fn the_hotkey_works_once_the_keys_held_with_it_are_let_go() {
        // With Command held, macOS may not tell of the key that is let go. What is
        // held with it is enough, whichever it is.
        for pressed in [keys(K, "⌃"), keys(K, "⌥"), keys(F5, "⇧"), keys(K, "⌘")] {
            let (mac, mut listener) = choosing(mac());
            listener.key_pressed(pressed, false);
            listener.modifiers_released();
            assert_works(&mac, &mut listener, pressed.hotkey);
            assert_given_back(&mac, pressed.hotkey);
        }
    }

    #[test]
    fn the_hotkey_works_when_its_key_is_pressed_again_with_the_others_still_held() {
        let (mac, mut listener) = choosing(mac());
        listener.key_pressed(keys(K, "⌃⌥"), false);
        listener.key_released(K);
        assert_works(&mac, &mut listener, keys(K, "⌃⌥").hotkey);
        assert_given_back(&mac, keys(K, "⌃⌥").hotkey);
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
        assert_eq!(mac.now().len(), 2);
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
        assert_eq!(mac.now(), [keys(K, "⌘").hotkey, command_space().hotkey]);
        let heard = listener.key_pressed(keys(A, "⌘"), false);
        assert_eq!(
            heard.ended,
            Some(("again", End::Changed(keys(A, "⌘").hotkey)))
        );
    }
}
