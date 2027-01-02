//! What Hako listens for system-wide, and choosing another hotkey by pressing
//! it. Nothing here asks macOS anything: that goes through [`Mac`].
//!
//! While a hotkey is chosen, Hako registers the shortcuts of macOS too: no
//! window is told of Command+Space, and this way it is heard here and can be
//! chosen. macOS acts on it all the same, then and as the hotkey, so Spotlight
//! opens as well: only an app that may control the Mac (Accessibility) can keep
//! macOS from that. An exclusive registration does not, though Carbon's headers
//! read as if it did.
//!
//! No two actions have the same hotkey. macOS would refuse the second, but only
//! once the first is registered, so they are compared here.

use std::mem;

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

/// What a hotkey is for.
pub trait Purpose: Clone + PartialEq {
    /// Whether it is never without a hotkey: its own cannot be removed, nor taken
    /// for another.
    fn always_has_one(&self) -> bool;
}

/// What an action has of a hotkey as Hako starts.
#[derive(Clone, Copy, Debug)]
pub enum Kept {
    /// What the user chose, which may be to have none.
    Chosen(Option<Hotkey>),
    /// The one it comes with, as the user chose nothing.
    First(Hotkey),
}

/// How choosing a hotkey ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End<A> {
    /// The user stopped it.
    Stopped,
    /// The user went on to something else.
    Left,
    /// macOS did not take the keys.
    Refused,
    /// The keys were its hotkey already.
    Same,
    Changed,
    /// It was the hotkey of this action, which has none now.
    TakenFrom(A),
}

impl<A: Clone> End<A> {
    /// The actions whose hotkeys are to be kept anew once choosing the one of
    /// `chosen` ended so. The one that lost its hotkey comes first: Hako can stop
    /// in between, and two actions would have the same one at the next start.
    pub fn to_keep(&self, chosen: &A) -> Vec<A> {
        match self {
            End::Stopped | End::Left | End::Refused | End::Same => vec![],
            End::Changed => vec![chosen.clone()],
            End::TakenFrom(other) => vec![other.clone(), chosen.clone()],
        }
    }
}

/// Keys that were pressed to become a hotkey and are one already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InUse<A> {
    pub hotkey: Hotkey,
    pub by: A,
}

/// What came of something macOS told of.
#[derive(Debug, PartialEq, Eq)]
pub struct Heard<A, T> {
    /// Whether no one else is to have the key.
    pub kept: bool,
    pub act: Option<A>,
    /// What [`Listener::choose`] was given, and how choosing ended.
    pub ended: Option<(T, End<A>)>,
    /// What [`Listener::choose`] was given, and why it goes on.
    pub in_use: Option<(T, InUse<A>)>,
}

impl<A, T> Heard<A, T> {
    fn kept(kept: bool) -> Heard<A, T> {
        Heard {
            kept,
            act: None,
            ended: None,
            in_use: None,
        }
    }
}

/// The hotkey of an action. One without a hotkey has none of these.
struct Hold<A> {
    action: A,
    hotkey: Hotkey,
    /// Nothing until it is registered, while it rests, and when macOS did not take
    /// it.
    id: Option<u32>,
    /// Whether it is to be registered again after [`Listener::pause`].
    paused: bool,
}

/// Keys that are registered for a while.
struct Extra {
    to: &'static str,
    hotkey: Hotkey,
    /// Nothing while something else holds the keys.
    id: Option<u32>,
}

enum Stage<A, T> {
    Choosing(Choosing<A, T>),
    /// Ended with keys that are not let go yet. They repeat, which would press
    /// what was just chosen.
    Held(Held),
}

struct Choosing<A, T> {
    action: A,
    asked: T,
    /// The last keys pressed, when another action has them.
    in_use: Option<InUse<A>>,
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

pub struct Listener<M, A, T> {
    mac: M,
    last_id: u32,
    holds: Vec<Hold<A>>,
    stage: Option<Stage<A, T>>,
    /// What is registered for a while, and for whom ([`Listener::lend`]).
    lent: Vec<Extra>,
    /// Who has the keys alone since [`Listener::pause`].
    holder: Option<&'static str>,
}

impl<M: Mac, A: Purpose, T: Clone> Listener<M, A, T> {
    pub fn new(mac: M) -> Listener<M, A, T> {
        Listener {
            mac,
            last_id: 0,
            holds: Vec::new(),
            stage: None,
            lent: Vec::new(),
            holder: None,
        }
    }

    /// Gives the actions their hotkeys, which do nothing yet. A first hotkey that
    /// another action has by now stays with that one, and the actions left without
    /// are given back.
    pub fn start(&mut self, actions: impl IntoIterator<Item = (A, Kept)>) -> Vec<A> {
        let mut first = Vec::new();
        for (action, kept) in actions {
            match kept {
                Kept::Chosen(Some(hotkey)) => self.hold(action, hotkey, None),
                Kept::Chosen(None) => {}
                Kept::First(hotkey) => first.push((action, hotkey)),
            }
        }
        let mut without = Vec::new();
        for (action, hotkey) in first {
            if self.used_by_another(&action, hotkey).is_some() {
                without.push(action);
            } else {
                self.hold(action, hotkey, None);
            }
        }
        without
    }

    /// Registers the hotkeys that are not registered yet, one by one, of the
    /// actions that are `wanted`, and gives what came of each. One macOS does not
    /// take stays the hotkey.
    pub fn listen(&mut self, wanted: impl Fn(&A) -> bool) -> Vec<(A, Result<(), String>)> {
        let waiting: Vec<_> = self
            .holds
            .iter()
            .filter(|hold| hold.id.is_none() && wanted(&hold.action))
            .map(|hold| (hold.action.clone(), hold.hotkey))
            .collect();
        waiting
            .into_iter()
            .map(|(action, hotkey)| {
                let registered = self.change(&action, hotkey);
                (action, registered)
            })
            .collect()
    }

    /// Has the hotkey of the action do nothing until it is listened for again. It
    /// stays the hotkey.
    pub fn rest(&mut self, action: &A) {
        let held = self.holds.iter_mut().find(|hold| hold.action == *action);
        if let Some(id) = held.and_then(|hold| hold.id.take()) {
            self.mac.unregister(id);
        }
    }

    /// Lets go of the hotkeys until [`Listener::resume`], but for those of the actions that
    /// `stay`, and of the keys that are lent, but for those of the `holder`. Those that were
    /// not listened for stay so.
    pub fn pause(&mut self, holder: &'static str, stay: impl Fn(&A) -> bool) {
        self.resume();
        self.holder = Some(holder);
        for extra in &mut self.lent {
            if extra.to != holder
                && let Some(id) = extra.id.take()
            {
                self.mac.unregister(id);
            }
        }
        for hold in &mut self.holds {
            if !stay(&hold.action)
                && let Some(id) = hold.id.take()
            {
                self.mac.unregister(id);
                hold.paused = true;
            }
        }
    }

    /// Has macOS tell of these keys for something that shows, in the place of those it had
    /// before, once nothing else holds the keys. They are no hotkey of an action
    /// ([`Listener::lent`]). It takes the same keys once: the first that has them keeps them.
    pub fn lend(&mut self, to: &'static str, hotkeys: impl IntoIterator<Item = Hotkey>) {
        for given_back in self.lent.extract_if(.., |extra| extra.to == to) {
            if let Some(id) = given_back.id {
                self.mac.unregister(id);
            }
        }
        let hotkeys = hotkeys.into_iter();
        self.lent.extend(hotkeys.map(|hotkey| Extra {
            to,
            hotkey,
            id: None,
        }));
        self.register_lent();
    }

    /// Registers the lent keys that are not, but for those that wait for the holder.
    fn register_lent(&mut self) {
        let mut lent = mem::take(&mut self.lent);
        for extra in &mut lent {
            if extra.id.is_some() || self.holder.is_some_and(|holder| holder != extra.to) {
                continue;
            }
            match self.register(extra.hotkey.into()) {
                Ok(id) => extra.id = Some(id),
                Err(error) => log::error!("failed to register a hotkey for a while: {error}"),
            }
        }
        self.lent = lent;
    }

    /// Who has the keys with the number, and which they are.
    pub fn lent(&self, id: u32) -> Option<(&'static str, Hotkey)> {
        let extra = self.lent.iter().find(|extra| extra.id == Some(id))?;
        Some((extra.to, extra.hotkey))
    }

    pub fn resume(&mut self) {
        let paused: Vec<_> = self
            .holds
            .iter()
            .filter(|hold| hold.paused)
            .map(|hold| (hold.action.clone(), hold.hotkey))
            .collect();
        for (action, hotkey) in paused {
            if let Err(error) = self.change(&action, hotkey) {
                log::error!("failed to register a hotkey again: {error}");
            }
        }
        if self.holder.take().is_some() {
            self.register_lent();
        }
    }

    pub fn hotkey(&self, action: &A) -> Option<Hotkey> {
        self.held_by(action).map(|hold| hold.hotkey)
    }

    /// Each action that has one, with its hotkey.
    pub fn hotkeys(&self) -> impl Iterator<Item = (&A, Hotkey)> {
        self.holds.iter().map(|hold| (&hold.action, hold.hotkey))
    }

    /// Has the next key that can be one become the hotkey of the action. What
    /// was `asked` comes back with how it ended. One that is still choosing is
    /// stopped first ([`Listener::stop`]).
    pub fn choose(&mut self, action: A, asked: T) -> Result<(), String> {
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
            in_use: None,
            heard,
        }));
        Ok(())
    }

    /// Ends choosing with the hotkey as it was, as the user is elsewhere.
    pub fn stop(&mut self) -> Option<(T, End<A>)> {
        self.end(None).map(|asked| (asked, End::Left))
    }

    /// As [`Listener::stop`], by these keys, which no one else is to have.
    pub fn leave_with(&mut self, keys: Keys) -> Heard<A, T> {
        let asked = self.end(Some(Held {
            hotkey: keys.hotkey,
            together: true,
            key: true,
        }));
        Heard {
            ended: asked.map(|asked| (asked, End::Left)),
            ..Heard::kept(true)
        }
    }

    /// What [`Listener::choose`] was given, while a hotkey is chosen.
    pub fn asked(&self) -> Option<&T> {
        match &self.stage {
            Some(Stage::Choosing(choosing)) => Some(&choosing.asked),
            _ => None,
        }
    }

    /// Ends choosing with the last keys pressed as the hotkey, though another
    /// action had them, which has none from then on.
    pub fn replace(&mut self) -> Option<(T, End<A>)> {
        self.replace_with(None)
    }

    /// Ends choosing with no hotkey for the action.
    pub fn remove(&mut self) -> Option<(T, End<A>)> {
        self.remove_with(None)
    }

    /// Leaves the action without a hotkey, though none is being chosen for it, and
    /// says whether it had one that can go.
    pub fn forget(&mut self, action: &A) -> bool {
        if action.always_has_one() || self.held_by(action).is_none() {
            return false;
        }
        if let Some(id) = self.drop_hold(action) {
            self.mac.unregister(id);
        }
        true
    }

    /// A key registered with macOS was pressed. A held one may be told of
    /// again.
    pub fn hotkey_pressed(&mut self, id: u32) -> Heard<A, T> {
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
                .map(|hold| hold.action.clone()),
            ..Heard::kept(true)
        }
    }

    pub fn hotkey_released(&mut self, id: u32) {
        if let Some(keys) = self.registered_as(id) {
            self.key_released(keys.hotkey.key);
        }
    }

    /// A key was pressed in a window of Hako, or repeats as it is held.
    pub fn key_pressed(&mut self, keys: Keys, repeated: bool) -> Heard<A, T> {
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
    fn chosen(&mut self, keys: Keys) -> Heard<A, T> {
        let Some(Stage::Choosing(choosing)) = &self.stage else {
            return Heard::kept(false);
        };
        if keys.is_tab() {
            return Heard {
                ended: self.stop(),
                ..Heard::kept(false)
            };
        }
        let held = Some(Held {
            hotkey: keys.hotkey,
            together: true,
            key: true,
        });
        let action = choosing.action.clone();
        let ended = if keys.is_escape() {
            self.end(held).map(|asked| (asked, End::Stopped))
        } else if self.listens_for(&action, keys.hotkey) {
            self.end(held).map(|asked| (asked, End::Same))
        } else if keys.is_return() {
            self.replace_with(held)
        } else if keys.is_delete() {
            self.remove_with(held)
        } else if !keys.can_be_hotkey() {
            None
        } else if let Some(by) = self.used_by_another(&action, keys.hotkey) {
            let hotkey = keys.hotkey;
            return Heard {
                in_use: self.refuse(InUse { hotkey, by }),
                ..Heard::kept(true)
            };
        } else {
            // This lets go of the shortcuts of macOS, one of which may be the hotkey
            // from now on.
            let asked = self.end(held);
            let changed = self.change(&action, keys.hotkey);
            asked.map(|asked| (asked, ended_with(changed, End::Changed)))
        };
        Heard {
            ended,
            ..Heard::kept(true)
        }
    }

    /// Goes on choosing, as the keys are the hotkey of another action.
    fn refuse(&mut self, in_use: InUse<A>) -> Option<(T, InUse<A>)> {
        let Some(Stage::Choosing(choosing)) = &mut self.stage else {
            return None;
        };
        choosing.in_use = Some(in_use.clone());
        Some((choosing.asked.clone(), in_use))
    }

    fn replace_with(&mut self, held: Option<Held>) -> Option<(T, End<A>)> {
        let Some(Stage::Choosing(choosing)) = &self.stage else {
            return None;
        };
        let InUse { hotkey, by } = choosing.in_use.clone()?;
        if by.always_has_one() {
            return None;
        }
        let action = choosing.action.clone();
        let asked = self.end(held)?;
        let taken = self.take(&action, hotkey, &by);
        Some((asked, ended_with(taken, End::TakenFrom(by))))
    }

    fn remove_with(&mut self, held: Option<Held>) -> Option<(T, End<A>)> {
        let Some(Stage::Choosing(choosing)) = &self.stage else {
            return None;
        };
        if choosing.action.always_has_one() {
            return None;
        }
        let action = choosing.action.clone();
        let asked = self.end(held)?;
        self.forget(&action);
        Some((asked, End::Changed))
    }

    fn held_by(&self, action: &A) -> Option<&Hold<A>> {
        self.holds.iter().find(|hold| hold.action == *action)
    }

    fn listens_for(&self, action: &A, hotkey: Hotkey) -> bool {
        self.held_by(action)
            .is_some_and(|hold| hold.hotkey == hotkey && hold.id.is_some())
    }

    fn used_by_another(&self, action: &A, hotkey: Hotkey) -> Option<A> {
        self.holds
            .iter()
            .find(|hold| hold.hotkey == hotkey && hold.action != *action)
            .map(|hold| hold.action.clone())
    }

    /// The hotkey before is let go once macOS has taken the new one.
    fn change(&mut self, action: &A, hotkey: Hotkey) -> Result<(), String> {
        let id = self.register(hotkey.into())?;
        self.hold(action.clone(), hotkey, Some(id));
        Ok(())
    }

    /// Has the action have the hotkey of another. What macOS has registered goes
    /// on as it is, so that it cannot be lost on the way.
    fn take(&mut self, action: &A, hotkey: Hotkey, from: &A) -> Result<(), String> {
        let id = match self.held_by(from).and_then(|hold| hold.id) {
            Some(id) => id,
            None => self.register(hotkey.into())?,
        };
        self.drop_hold(from);
        self.hold(action.clone(), hotkey, Some(id));
        Ok(())
    }

    /// Has the action have the hotkey, and lets go of the one it had.
    fn hold(&mut self, action: A, hotkey: Hotkey, id: Option<u32>) {
        if let Some(before) = self.drop_hold(&action) {
            self.mac.unregister(before);
        }
        self.holds.push(Hold {
            action,
            hotkey,
            id,
            paused: false,
        });
    }

    /// Leaves the action without a hotkey, and gives what it is registered under.
    fn drop_hold(&mut self, action: &A) -> Option<u32> {
        let at = self.holds.iter().position(|hold| hold.action == *action)?;
        self.holds.swap_remove(at).id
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

/// How choosing ended, with what came of changing the hotkey.
fn ended_with<A>(changed: Result<(), String>, end: End<A>) -> End<A> {
    match changed {
        Ok(()) => end,
        Err(error) => {
            log::error!("failed to register the hotkey that was chosen: {error}");
            End::Refused
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use super::*;

    /// As the actions of Hako are, but for the ones it does not have yet.
    #[derive(Clone, Debug, PartialEq)]
    enum Action {
        Launcher,
        History,
        App(&'static str),
    }

    impl Purpose for Action {
        fn always_has_one(&self) -> bool {
            *self == Action::Launcher
        }
    }

    const A: u16 = 0;
    const V: u16 = 9;
    const RETURN: u16 = 36;
    const K: u16 = 40;
    const TAB: u16 = 48;
    const SPACE: u16 = 49;
    const DELETE: u16 = 51;
    const ESCAPE: u16 = 53;
    const F5: u16 = 96;
    const FORWARD_DELETE: u16 = 117;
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
    type Listening = Listener<Rc<FakeMac>, Action, Asked>;

    /// With the hotkey of the launcher, and nothing listened for yet.
    fn keeping(mac: FakeMac) -> (Rc<FakeMac>, Listening) {
        let mac = Rc::new(mac);
        let mut listener = Listener::new(Rc::clone(&mac));
        let without = listener.start([(Action::Launcher, Kept::First(Hotkey::OPTION_SPACE))]);
        assert_eq!(without, []);
        (mac, listener)
    }

    fn listening(mac: FakeMac) -> (Rc<FakeMac>, Listening) {
        let (mac, mut listener) = keeping(mac);
        assert_eq!(listener.listen(|_| true), [(Action::Launcher, Ok(()))]);
        (mac, listener)
    }

    fn choosing(mac: FakeMac) -> (Rc<FakeMac>, Listening) {
        let (mac, mut listener) = listening(mac);
        listener.choose(Action::Launcher, "page").expect("chooses");
        assert_eq!(mac.now(), [Hotkey::OPTION_SPACE, command_space().hotkey]);
        assert!(mac.watching.get());
        (mac, listener)
    }

    /// Lets go of a key and what is held with it.
    fn let_go(listener: &mut Listening, keys: Keys) {
        assert!(listener.key_released(keys.hotkey.key));
        listener.modifiers_released();
    }

    fn assert_given_back(mac: &FakeMac, hotkey: Hotkey) {
        assert_eq!(mac.now(), [hotkey]);
        assert!(!mac.watching.get());
    }

    fn assert_works(mac: &FakeMac, listener: &mut Listening, hotkey: Hotkey) {
        assert_eq!(listener.hotkey(&Action::Launcher), Some(hotkey));
        let heard = listener.hotkey_pressed(mac.id_of(hotkey));
        assert_eq!(heard.act, Some(Action::Launcher));
        assert_eq!(heard.ended, None);
    }

    #[test]
    fn pauses_what_is_not_to_stay_and_goes_on_with_it_after() {
        let mac = Rc::new(FakeMac::default());
        let mut listener: Listener<_, _, ()> = Listener::new(Rc::clone(&mac));
        let [launcher, history, app] =
            [(SPACE, "⌥"), (V, "⇧⌘"), (UP, "⌥")].map(|(key, held)| keys(key, held).hotkey);
        listener.start([
            (Action::Launcher, Kept::First(launcher)),
            (Action::History, Kept::First(history)),
            (Action::App("Notes"), Kept::Chosen(Some(app))),
        ]);
        // The one of the app is not listened for yet.
        listener.listen(|action| *action != Action::App("Notes"));

        listener.pause("switcher", |action| *action == Action::Launcher);
        assert_eq!(mac.now(), [launcher]);
        assert_eq!(listener.hotkey(&Action::History), Some(history));

        for _ in 0..2 {
            listener.resume();
            assert_eq!(mac.now(), [launcher, history]);
        }
        let act = listener.hotkey_pressed(mac.id_of(history)).act;
        assert_eq!(act, Some(Action::History));
    }

    /// Two things that show at once each have their own.
    #[test]
    fn lends_keys_to_more_than_one() {
        let mac = Rc::new(FakeMac::default());
        let mut listener: Listener<_, Action, ()> = Listener::new(Rc::clone(&mac));
        let [tab, up, space] =
            [(TAB, "⇧⌥"), (UP, "⌥"), (SPACE, "⌥")].map(|(key, held)| keys(key, held).hotkey);
        listener.lend("one", [tab]);
        listener.lend("other", [up]);
        assert_eq!(listener.lent(mac.id_of(tab)), Some(("one", tab)));
        assert_eq!(listener.lent(mac.id_of(up)), Some(("other", up)));
        listener.lend("one", [space]);
        assert_eq!(mac.now(), [up, space]);
        listener.lend("other", []);
        assert_eq!(mac.now(), [space]);
        assert_eq!(listener.lent(99), None);
    }

    /// As when the list of the switcher shows over a card that closes with Escape.
    #[test]
    fn what_holds_the_keys_has_them_alone_until_it_gives_them_back() {
        let mac = Rc::new(FakeMac::default());
        let mut listener: Listener<_, _, ()> = Listener::new(Rc::clone(&mac));
        let [history, up, space] =
            [(V, "⇧⌘"), (UP, "⌥"), (SPACE, "⌥")].map(|(key, held)| keys(key, held).hotkey);
        listener.start([(Action::History, Kept::First(history))]);
        listener.listen(|_| true);
        listener.lend("card", [up]);

        listener.pause("list", |_| false);
        listener.lend("list", [up, history]);
        assert_eq!(mac.now(), [up, history]);
        assert_eq!(listener.lent(mac.id_of(up)), Some(("list", up)));
        listener.lend("card", [up, space]);
        assert_eq!(mac.now(), [up, history]);

        listener.lend("list", []);
        listener.resume();
        assert_eq!(mac.now(), [history, up, space]);
        assert_eq!(listener.lent(mac.id_of(up)), Some(("card", up)));
        let act = listener.hotkey_pressed(mac.id_of(history)).act;
        assert_eq!(act, Some(Action::History));
    }

    #[test]
    fn lends_the_rest_when_macos_does_not_take_one() {
        let [up, space] = [(UP, "⌥"), (SPACE, "⌥")].map(|(key, held)| keys(key, held).hotkey);
        let mac = Rc::new(FakeMac {
            fails: Some(up),
            ..FakeMac::default()
        });
        let mut listener: Listener<_, Action, ()> = Listener::new(Rc::clone(&mac));
        listener.lend("list", [up, space]);
        assert_eq!(mac.now(), [space]);
    }

    #[test]
    fn pausing_twice_loses_none() {
        let mac = Rc::new(FakeMac::default());
        let mut listener: Listener<_, _, ()> = Listener::new(Rc::clone(&mac));
        let history = keys(V, "⇧⌘").hotkey;
        listener.start([(Action::History, Kept::First(history))]);
        listener.listen(|_| true);
        for _ in 0..2 {
            listener.pause("switcher", |_| false);
            assert_eq!(mac.now(), []);
        }
        listener.resume();
        assert_eq!(mac.now(), [history]);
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
        assert!(listener.listen(|_| true)[0].1.is_err());
        assert_eq!(
            listener.hotkey(&Action::Launcher),
            Some(Hotkey::OPTION_SPACE)
        );
    }

    #[test]
    fn a_hotkey_is_registered_once_it_is_listened_for() {
        let (mac, mut listener) = keeping(mac());
        assert_eq!(mac.now(), []);
        assert_eq!(
            listener.hotkey(&Action::Launcher),
            Some(Hotkey::OPTION_SPACE)
        );
        assert_eq!(listener.listen(|_| true), [(Action::Launcher, Ok(()))]);
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
        assert_eq!(listener.listen(|_| true), []);
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn a_hotkey_is_not_registered_while_only_another_is_listened_for() {
        let (mac, mut listener) = both(mac());
        assert_eq!(
            listener.listen(|action| *action == Action::Launcher),
            [(Action::Launcher, Ok(()))]
        );
        assert_eq!(mac.now(), [Hotkey::OPTION_SPACE]);
        assert_eq!(listener.listen(|_| true), [(Action::History, Ok(()))]);
    }

    #[test]
    fn a_hotkey_that_rests_does_nothing_until_it_is_listened_for_again() {
        let (mac, mut listener) = both_listening(mac());
        let before = mac.id_of(Hotkey::OPTION_SPACE);
        listener.rest(&Action::Launcher);
        assert_eq!(mac.now(), [history_keys().hotkey]);
        assert_eq!(listener.hotkey_pressed(before).act, None);
        assert_eq!(
            listener.hotkey(&Action::Launcher),
            Some(Hotkey::OPTION_SPACE)
        );
        listener.rest(&Action::Launcher);

        assert_eq!(listener.listen(|_| true), [(Action::Launcher, Ok(()))]);
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn a_hotkey_that_was_chosen_rests_too_and_can_be_chosen_again_meanwhile() {
        let (mac, mut listener) = choosing(mac());
        listener.key_pressed(keys(K, "⌃⌥"), false);
        let_go(&mut listener, keys(K, "⌃⌥"));
        listener.rest(&Action::Launcher);
        assert_eq!(mac.now(), []);

        listener.choose(Action::Launcher, "page").expect("chooses");
        let heard = listener.key_pressed(keys(K, "⌃⌥"), false);
        assert_eq!(heard.ended, Some(("page", End::Changed)));
        let_go(&mut listener, keys(K, "⌃⌥"));
        assert_works(&mac, &mut listener, keys(K, "⌃⌥").hotkey);
    }

    #[test]
    fn a_hotkey_chosen_before_it_is_listened_for_works_at_once() {
        for pressed in [keys(K, "⌃⌥"), Hotkey::OPTION_SPACE.into()] {
            let (mac, mut listener) = keeping(mac());
            listener.choose(Action::Launcher, "page").expect("chooses");
            let heard = listener.key_pressed(pressed, false);
            assert_eq!(heard.ended, Some(("page", End::Changed)));
            let_go(&mut listener, pressed);
            assert_works(&mac, &mut listener, pressed.hotkey);
            assert_eq!(listener.listen(|_| true), []);
            assert_given_back(&mac, pressed.hotkey);
        }
    }

    #[test]
    fn stopping_before_it_is_listened_for_registers_nothing() {
        let (mac, mut listener) = keeping(mac());
        listener.choose(Action::Launcher, "page").expect("chooses");
        assert_eq!(listener.stop(), Some(("page", End::Left)));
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
            assert_eq!(heard.ended, Some(("page", End::Changed)));
            let_go(&mut listener, pressed);
            assert_given_back(&mac, pressed.hotkey);
            assert_works(&mac, &mut listener, pressed.hotkey);
        }
    }

    #[test]
    fn a_shortcut_of_macos_becomes_the_hotkey_too() {
        let (mac, mut listener) = choosing(mac());
        let id = mac.id_of(command_space().hotkey);
        assert_eq!(
            listener.hotkey_pressed(id).ended,
            Some(("page", End::Changed))
        );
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
        assert_eq!(heard.ended, Some(("again", End::Changed)));
        let_go(&mut listener, keys(K, "⌘"));
        listener.choose(Action::Launcher, "back").expect("chooses");
        let id = mac.id_of(command_space().hotkey);
        assert_eq!(
            listener.hotkey_pressed(id).ended,
            Some(("back", End::Changed))
        );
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
        assert_eq!(heard.ended, Some(("page", End::Refused)));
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
        assert_eq!(heard.ended, Some(("page", End::Stopped)));
        listener.key_released(ESCAPE);
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn tab_ends_it_and_goes_on_to_the_next_field() {
        for held in ["", "⇧"] {
            let (mac, mut listener) = choosing(mac());
            let heard = listener.key_pressed(keys(TAB, held), false);
            assert!(!heard.kept);
            assert_eq!(heard.ended, Some(("page", End::Left)));
            assert_given_back(&mac, Hotkey::OPTION_SPACE);
        }
    }

    #[test]
    fn stopping_ends_it_with_the_hotkey_as_it_was() {
        let (mac, mut listener) = choosing(mac());
        assert_eq!(listener.stop(), Some(("page", End::Left)));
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
        assert_eq!(heard.ended, Some(("page", End::Same)));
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
        assert_eq!(heard.ended, Some(("page", End::Same)));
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
        assert_eq!(heard.ended, Some(("again", End::Changed)));
    }

    fn history_keys() -> Keys {
        keys(V, "⇧⌘")
    }

    /// With a hotkey of the history too.
    fn both(mac: FakeMac) -> (Rc<FakeMac>, Listening) {
        let mac = Rc::new(mac);
        let mut listener = Listener::new(Rc::clone(&mac));
        let without = listener.start([
            (Action::Launcher, Kept::First(Hotkey::OPTION_SPACE)),
            (Action::History, Kept::First(history_keys().hotkey)),
        ]);
        assert_eq!(without, []);
        (mac, listener)
    }

    fn both_listening(mac: FakeMac) -> (Rc<FakeMac>, Listening) {
        let (mac, mut listener) = both(mac);
        assert!(
            listener
                .listen(|_| true)
                .iter()
                .all(|(_, came)| came.is_ok())
        );
        (mac, listener)
    }

    fn hotkeys(listener: &Listening) -> [Option<Hotkey>; 2] {
        [Action::Launcher, Action::History].map(|action| listener.hotkey(&action))
    }

    /// Presses the keys the history has as the hotkey of the launcher is chosen.
    fn press_what_history_has(mac: &FakeMac, listener: &mut Listening) {
        listener.choose(Action::Launcher, "page").expect("chooses");
        let heard = listener.hotkey_pressed(mac.id_of(history_keys().hotkey));
        assert_eq!(heard, in_use(history_keys(), Action::History));
        // They are let go, which ends nothing.
        listener.hotkey_released(mac.id_of(history_keys().hotkey));
        listener.modifiers_released();
        assert!(mac.watching.get());
    }

    fn in_use(keys: Keys, by: Action) -> Heard<Action, Asked> {
        let hotkey = keys.hotkey;
        Heard {
            in_use: Some(("page", InUse { hotkey, by })),
            ..Heard::kept(true)
        }
    }

    #[test]
    fn each_hotkey_does_what_it_is_for() {
        let (mac, mut listener) = both_listening(mac());
        for (hotkey, action) in [
            (Hotkey::OPTION_SPACE, Action::Launcher),
            (history_keys().hotkey, Action::History),
        ] {
            assert_eq!(listener.hotkey_pressed(mac.id_of(hotkey)).act, Some(action));
        }
    }

    #[test]
    fn a_hotkey_macos_does_not_take_keeps_no_other_from_working() {
        let (mac, mut listener) = both(FakeMac {
            fails: Some(Hotkey::OPTION_SPACE),
            ..mac()
        });
        let came = listener.listen(|_| true);
        assert_eq!(
            came,
            [
                (Action::Launcher, Err("no".to_owned())),
                (Action::History, Ok(()))
            ]
        );
        assert_eq!(mac.now(), [history_keys().hotkey]);
        assert_eq!(
            hotkeys(&listener),
            [Some(Hotkey::OPTION_SPACE), Some(history_keys().hotkey)]
        );
    }

    #[test]
    fn a_first_hotkey_another_action_has_stays_with_that_one() {
        let taken = history_keys().hotkey;
        let mut listener: Listening = Listener::new(Rc::new(mac()));
        let without = listener.start([
            (Action::History, Kept::First(taken)),
            (Action::Launcher, Kept::Chosen(Some(taken))),
        ]);
        assert_eq!(without, [Action::History]);
        assert_eq!(hotkeys(&listener), [Some(taken), None]);
        // Two that come with the same one.
        let mut listener: Listening = Listener::new(Rc::new(mac()));
        let without = listener.start([
            (Action::Launcher, Kept::First(taken)),
            (Action::History, Kept::First(taken)),
        ]);
        assert_eq!(without, [Action::History]);
    }

    #[test]
    fn an_action_the_user_chose_to_have_none_has_none() {
        let mac = Rc::new(mac());
        let mut listener: Listening = Listener::new(Rc::clone(&mac));
        let without = listener.start([(Action::History, Kept::Chosen(None))]);
        assert_eq!(without, []);
        assert_eq!(listener.hotkey(&Action::History), None);
        assert_eq!(listener.listen(|_| true), []);
        assert_eq!(mac.now(), []);
    }

    #[test]
    fn keys_another_action_has_are_told_of_and_the_next_can_be_pressed() {
        let (mac, mut listener) = both_listening(mac());
        press_what_history_has(&mac, &mut listener);
        assert_eq!(
            hotkeys(&listener),
            [Some(Hotkey::OPTION_SPACE), Some(history_keys().hotkey)]
        );
        let heard = listener.key_pressed(keys(K, "⌘"), false);
        assert_eq!(heard.ended, Some(("page", End::Changed)));
        let_go(&mut listener, keys(K, "⌘"));
        assert_eq!(
            hotkeys(&listener),
            [Some(keys(K, "⌘").hotkey), Some(history_keys().hotkey)]
        );
    }

    /// As in the first start, where macOS would take them.
    #[test]
    fn keys_another_action_has_are_told_of_before_they_are_listened_for() {
        let (_mac, mut listener) = both(mac());
        listener.choose(Action::Launcher, "page").expect("chooses");
        assert_eq!(
            listener.key_pressed(history_keys(), false),
            in_use(history_keys(), Action::History)
        );
    }

    #[test]
    fn keys_in_use_and_then_escape_or_tab_leave_everything_as_it_was() {
        for (key, end) in [(ESCAPE, End::Stopped), (TAB, End::Left)] {
            let (mac, mut listener) = both_listening(mac());
            press_what_history_has(&mac, &mut listener);
            let heard = listener.key_pressed(keys(key, ""), false);
            assert_eq!(heard.ended, Some(("page", end)));
            listener.key_released(key);
            assert_eq!(
                hotkeys(&listener),
                [Some(Hotkey::OPTION_SPACE), Some(history_keys().hotkey)]
            );
            assert_eq!(listener.replace(), None);
        }
    }

    #[test]
    fn replacing_takes_the_hotkey_from_the_action_that_had_it() {
        let taken = Some(("page", End::TakenFrom(Action::History)));
        let button = |listener: &mut Listening| listener.replace();
        let enter = |listener: &mut Listening| {
            let heard = listener.key_pressed(keys(RETURN, ""), false);
            assert!(heard.kept);
            assert!(listener.key_released(RETURN));
            heard.ended
        };
        for replace in [button, enter] {
            let (mac, mut listener) = both_listening(mac());
            press_what_history_has(&mac, &mut listener);
            assert_eq!(replace(&mut listener), taken);
            assert_eq!(hotkeys(&listener), [Some(history_keys().hotkey), None]);
            assert_given_back(&mac, history_keys().hotkey);
            assert_works(&mac, &mut listener, history_keys().hotkey);
        }
    }

    #[test]
    fn what_changed_is_kept_and_the_one_that_lost_its_hotkey_first() {
        let chosen = Action::Launcher;
        for unchanged in [End::Stopped, End::Left, End::Refused, End::Same] {
            assert_eq!(unchanged.to_keep(&chosen), []);
        }
        assert_eq!(End::Changed.to_keep(&chosen), [Action::Launcher]);
        assert_eq!(
            End::TakenFrom(Action::History).to_keep(&chosen),
            [Action::History, Action::Launcher]
        );
    }

    /// Registering them anew could fail with neither action left with them.
    #[test]
    fn replacing_leaves_the_keys_registered_all_along() {
        let (mac, mut listener) = both_listening(mac());
        let id = mac.id_of(history_keys().hotkey);
        press_what_history_has(&mac, &mut listener);
        listener.replace();
        assert_eq!(mac.id_of(history_keys().hotkey), id);
    }

    #[test]
    fn replacing_works_before_they_are_listened_for() {
        let (mac, mut listener) = both(mac());
        listener.choose(Action::Launcher, "page").expect("chooses");
        listener.key_pressed(history_keys(), false);
        assert_eq!(
            listener.replace(),
            Some(("page", End::TakenFrom(Action::History)))
        );
        assert_eq!(hotkeys(&listener), [Some(history_keys().hotkey), None]);
        assert_works(&mac, &mut listener, history_keys().hotkey);
        assert_eq!(listener.listen(|_| true), []);
    }

    #[test]
    fn replacing_with_keys_macos_does_not_take_leaves_both_as_they_were() {
        let (mac, mut listener) = both(FakeMac {
            fails: Some(history_keys().hotkey),
            ..mac()
        });
        listener.listen(|_| true);
        listener.choose(Action::Launcher, "page").expect("chooses");
        listener.key_pressed(history_keys(), false);
        assert_eq!(listener.replace(), Some(("page", End::Refused)));
        assert_eq!(
            hotkeys(&listener),
            [Some(Hotkey::OPTION_SPACE), Some(history_keys().hotkey)]
        );
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn the_hotkey_of_the_launcher_is_never_taken() {
        let (mac, mut listener) = both_listening(mac());
        listener.choose(Action::History, "page").expect("chooses");
        let heard = listener.hotkey_pressed(mac.id_of(Hotkey::OPTION_SPACE));
        assert_eq!(heard, in_use(Hotkey::OPTION_SPACE.into(), Action::Launcher));
        assert_eq!(listener.replace(), None);
        assert_eq!(
            listener.key_pressed(keys(RETURN, ""), false),
            Heard::kept(true)
        );
        assert!(mac.watching.get());
        assert_eq!(
            hotkeys(&listener),
            [Some(Hotkey::OPTION_SPACE), Some(history_keys().hotkey)]
        );
    }

    #[test]
    fn return_does_nothing_when_the_keys_are_not_in_use() {
        let (mac, mut listener) = both_listening(mac());
        listener.choose(Action::Launcher, "page").expect("chooses");
        assert_eq!(
            listener.key_pressed(keys(RETURN, ""), false),
            Heard::kept(true)
        );
        assert!(mac.watching.get());
    }

    #[test]
    fn removed_the_hotkey_does_nothing_and_another_can_have_it() {
        let button = |listener: &mut Listening| listener.remove();
        let delete = |listener: &mut Listening| {
            let heard = listener.key_pressed(keys(DELETE, ""), false);
            assert!(heard.kept);
            assert!(listener.key_released(DELETE));
            heard.ended
        };
        let forward = |listener: &mut Listening| {
            let heard = listener.key_pressed(keys(FORWARD_DELETE, "fn"), false);
            assert!(listener.key_released(FORWARD_DELETE));
            heard.ended
        };
        for remove in [button, delete, forward] {
            let (mac, mut listener) = both_listening(mac());
            listener.choose(Action::History, "page").expect("chooses");
            assert_eq!(remove(&mut listener), Some(("page", End::Changed)));
            assert_eq!(hotkeys(&listener), [Some(Hotkey::OPTION_SPACE), None]);
            assert_given_back(&mac, Hotkey::OPTION_SPACE);
            assert_eq!(listener.listen(|_| true), []);

            listener.choose(Action::Launcher, "page").expect("chooses");
            let heard = listener.key_pressed(history_keys(), false);
            assert_eq!(heard.ended, Some(("page", End::Changed)));
        }
    }

    #[test]
    fn keys_that_leave_end_it_and_do_nothing_more_while_they_are_held() {
        let (mac, mut listener) = choosing(mac());
        assert_eq!(listener.asked(), Some(&"page"));
        let heard = listener.leave_with(keys(K, "⌘"));
        assert!(heard.kept);
        assert_eq!(heard.ended, Some(("page", End::Left)));
        assert_eq!(listener.asked(), None);
        assert!(listener.key_pressed(keys(K, "⌘"), true).kept);
        let_go(&mut listener, keys(K, "⌘"));
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn a_hotkey_is_removed_with_nothing_being_chosen() {
        let (mac, mut listener) = both_listening(mac());
        assert!(listener.forget(&Action::History));
        assert_eq!(hotkeys(&listener), [Some(Hotkey::OPTION_SPACE), None]);
        assert_given_back(&mac, Hotkey::OPTION_SPACE);
        assert!(!listener.forget(&Action::History));
        assert!(!listener.forget(&Action::Launcher));
        assert_works(&mac, &mut listener, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn the_hotkey_of_the_launcher_is_never_removed() {
        let (mac, mut listener) = choosing(mac());
        assert_eq!(listener.remove(), None);
        for (key, held) in [(DELETE, ""), (FORWARD_DELETE, "fn")] {
            assert_eq!(
                listener.key_pressed(keys(key, held), false),
                Heard::kept(true)
            );
        }
        assert!(mac.watching.get());
        assert_eq!(
            listener.hotkey(&Action::Launcher),
            Some(Hotkey::OPTION_SPACE)
        );
    }

    #[test]
    fn an_action_without_a_hotkey_gets_one() {
        let (mac, mut listener) = listening(mac());
        listener.choose(Action::History, "page").expect("chooses");
        let heard = listener.key_pressed(history_keys(), false);
        assert_eq!(heard.ended, Some(("page", End::Changed)));
        let_go(&mut listener, history_keys());
        let heard = listener.hotkey_pressed(mac.id_of(history_keys().hotkey));
        assert_eq!(heard.act, Some(Action::History));
    }

    #[test]
    fn with_nothing_chosen_there_is_nothing_to_replace_or_remove() {
        let (mac, mut listener) = both_listening(mac());
        assert_eq!(listener.replace(), None);
        assert_eq!(listener.remove(), None);
        assert_eq!(mac.now().len(), 2);
    }

    /// Each app on the Mac can have one.
    #[test]
    fn the_one_that_has_the_keys_is_found_among_many() {
        let names: Vec<&'static str> = (0..60)
            .map(|at| &*Box::leak(format!("app {at}").into_boxed_str()))
            .collect();
        let given = |at: usize| keys(u16::try_from(at).expect("a key"), "⌃⌥").hotkey;
        let mac = Rc::new(mac());
        let mut listener: Listening = Listener::new(Rc::clone(&mac));
        listener.start(
            names
                .iter()
                .enumerate()
                .map(|(at, name)| (Action::App(name), Kept::Chosen(Some(given(at))))),
        );
        listener.listen(|_| true);
        listener
            .choose(Action::App(names[7]), "page")
            .expect("chooses");
        let heard = listener.hotkey_pressed(mac.id_of(given(42)));
        assert_eq!(heard, in_use(given(42).into(), Action::App(names[42])));
        listener.replace();
        assert_eq!(listener.hotkey(&Action::App(names[42])), None);
        assert_eq!(listener.hotkey(&Action::App(names[7])), Some(given(42)));
        assert_eq!(mac.now().len(), 59);
    }
}
