//! The global hotkeys, and choosing another by pressing it, which any page can ask for.
//! What each does is registered as Hako starts: the one of the launcher here, the others
//! by [`State::new`].

pub mod key;
mod listener;
mod platform;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard};
use std::{iter, slice};
#[cfg(feature = "claude-code")]
use std::{thread, time::Duration};

use serde::{Deserialize, Serialize};
use tauri::async_runtime::{Sender, channel};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

use crate::base::items::{self, Items};
use crate::base::{ai, launcher, permissions};
use crate::support::beep::beep;
use crate::support::search::Searchable;
use crate::support::{keyboard, preferences};
use key::{Hotkey, Keys};
use listener::{End, Heard, Kept, Listener, Purpose};
use platform::{ThisMac, Told};

/// What the page calls the hotkey of the launcher, and the name it is kept under.
const LAUNCHER: &str = "launcher";
const SETTING_OF_THE_LAUNCHER: &str = "launcherHotkey";

/// What a hotkey is for, by the name that the page has for it: that of an [`Action`], or
/// the id of an item of the launcher that the user gave one ([`OfItems`]).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Name(String);

impl Name {
    fn is_launcher(&self) -> bool {
        self.0 == LAUNCHER
    }
}

impl From<&str> for Name {
    fn from(name: &str) -> Name {
        Name(name.to_owned())
    }
}

impl Purpose for Name {
    /// Without the one of the launcher, Hako could only be opened by its icon.
    fn always_has_one(&self) -> bool {
        self.is_launcher()
    }
}

/// What pressing a hotkey does, on the main thread.
pub type Pressed = Box<dyn Fn(&AppHandle, Hotkey) + Send + Sync>;

/// Something Hako does for a hotkey.
pub struct Action {
    /// What the page calls it (`Action` in `src/shared/page/backend.ts`).
    pub name: &'static str,
    /// The name its hotkey is kept under, so it never changes.
    pub setting: &'static str,
    /// Its hotkey until the user chooses one.
    pub first: Hotkey,
    /// The id of the item of the launcher that does the same, which its hotkey shows on.
    pub item: Option<String>,
    /// Whether it is of an AI feature: its hotkey is left to the apps while those are off.
    pub of_ai: bool,
    pub pressed: Pressed,
}

/// Keys that something has while it shows ([`lend`]), and what they do. On the main thread.
pub struct Extra {
    pub hotkey: Hotkey,
    pub pressed: fn(&AppHandle),
}

/// Items of the launcher of one kind, each of which the user can give a hotkey.
pub trait OfItems: Send + Sync {
    /// The kind of the items.
    fn kind(&self) -> &'static str;

    /// The name their hotkeys are kept under, for the record.
    fn setting(&self) -> &'static str;

    /// Reads the hotkeys as they are kept, each with the id of its item. Once, as Hako
    /// starts.
    fn read(&self) -> Vec<(String, Hotkey)>;

    /// Keeps the hotkey of the item with the `id`, or that it has none. `name` is what the
    /// item is called, if it is there.
    fn keep(&self, id: &str, name: Option<String>, hotkey: Option<Hotkey>) -> Result<(), String>;

    /// What the item was called when it was given its hotkey, if it has one.
    fn name(&self, id: &str) -> Option<String>;

    /// The hotkey of the item was pressed. On the main thread.
    fn pressed(&self, app: &AppHandle, id: &str);
}

/// Who else the hotkey of the launcher is for: the window of the first start, which asks for
/// it.
pub struct AlsoForTheLauncher {
    /// The hotkey was pressed. Says whether that was for the window, and the launcher stays
    /// as it is.
    pub pressed: fn(&AppHandle) -> bool,
    /// The user chose the hotkey, in the window with the label.
    pub chosen: fn(&AppHandle, &str),
}

/// What the hotkey of each [`Action`] reads as, or nothing for one
/// without.
pub type Names = BTreeMap<Name, Option<String>>;

/// Keys pressed to become a hotkey that another action has.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InUse {
    hotkey: String,
    by: Name,
    /// What the item is called that has it, if one has. The page has the other names, and
    /// calls it an app, as nothing else can have one.
    app: Option<String>,
    /// Whether it can be taken from that action ([`replace_hotkey`]).
    replaceable: bool,
}

/// How choosing a hotkey ended, and what the hotkeys are then.
#[derive(Clone, Debug, Serialize)]
pub struct Ended {
    how: How,
    hotkeys: Names,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum How {
    /// The hotkey is what the user asked for, which it may have been before.
    Chosen,
    /// The user stopped it, and is still where it was asked for.
    Stopped,
    /// The user went on to something else.
    Left,
    /// macOS did not take the keys.
    Refused,
}

impl From<&End<Name>> for How {
    fn from(end: &End<Name>) -> How {
        match end {
            End::Same | End::Changed | End::TakenFrom(_) => How::Chosen,
            End::Stopped => How::Stopped,
            End::Left => How::Left,
            End::Refused => How::Refused,
        }
    }
}

/// The hotkey of an item of the launcher.
#[derive(Debug, Serialize)]
pub struct OfItem {
    /// What the page names it by when it asks for a hotkey.
    id: Name,
    hotkey: Option<String>,
}

#[derive(Clone)]
struct Asked {
    action: Name,
    in_use: Channel<InUse>,
    /// The label of the window it was in.
    window: String,
    /// Is told once choosing ended.
    answer: Sender<Ended>,
}

impl Asked {
    fn in_launcher(&self) -> bool {
        self.window == launcher::WINDOW_LABEL
    }
}

pub struct State {
    listener: Mutex<Listener<ThisMac, Name, Asked>>,
    actions: Vec<Action>,
    of_items: Box<dyn OfItems>,
    also: AlsoForTheLauncher,
    /// What is lent, each with who has it.
    extras: Mutex<Vec<(&'static str, Extra)>>,
}

impl State {
    /// What the hotkeys do besides the one of the launcher. Of two actions with the same keys
    /// at first, the earlier one gets them, unless the user chose them for anything.
    pub fn new(
        actions: Vec<Action>,
        of_items: impl OfItems + 'static,
        also: AlsoForTheLauncher,
    ) -> State {
        let launcher = Action {
            name: LAUNCHER,
            setting: SETTING_OF_THE_LAUNCHER,
            first: Hotkey::OPTION_SPACE,
            item: None,
            of_ai: false,
            pressed: Box::new(|app, _| {
                log::info!("the hotkey of the launcher was pressed");
                if !(app.state::<State>().also.pressed)(app) {
                    launcher::toggle(app, launcher::Screen::Items);
                }
            }),
        };
        State {
            listener: Mutex::new(Listener::new(ThisMac)),
            actions: iter::once(launcher).chain(actions).collect(),
            of_items: Box::new(of_items),
            also,
            extras: Mutex::default(),
        }
    }

    fn action(&self, name: &Name) -> Option<&Action> {
        self.actions.iter().find(|action| action.name == name.0)
    }

    fn is_of_an_item(&self, name: &Name) -> bool {
        items::parse(&name.0).is_ok_and(|(kind, _)| kind == self.of_items.kind())
    }

    /// The id of the item of the launcher that does the same.
    fn item(&self, name: &Name) -> Option<String> {
        match self.action(name) {
            Some(action) => action.item.clone(),
            None => Some(name.0.clone()),
        }
    }

    /// The name its hotkey is kept under.
    fn setting(&self, name: &Name) -> &'static str {
        self.action(name)
            .map_or_else(|| self.of_items.setting(), |action| action.setting)
    }
}

/// Gets the hotkeys ready, for the user to see and choose. They do nothing until
/// [`listen`], or until the user has chosen one.
pub fn start(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<State>();
    let kept = state.actions.iter().map(|action| {
        let kept = match preferences::read(action.setting) {
            None => Kept::First(action.first),
            Some(chosen) => Kept::Chosen(chosen),
        };
        (action.name.into(), kept)
    });
    let of_items = state.of_items.read().into_iter();
    let of_items = of_items.map(|(id, hotkey)| (Name(id), Kept::Chosen(Some(hotkey))));
    let without = listener(app).start(kept.chain(of_items));
    // What was the first hotkey of an action does not become it later, when the
    // other action has let go of it.
    keep(app, &without);
    let handle = app.clone();
    platform::start(move |told| hear(&handle, told))
}

/// Starts listening for the hotkeys, or goes on when it did.
pub fn listen(app: &AppHandle) {
    listen_for(app, |_| true);
}

/// The same for the one of the launcher alone.
pub fn listen_for_the_launcher(app: &AppHandle) {
    listen_for(app, Name::is_launcher);
}

/// Has the one of the launcher do nothing until it is listened for again.
pub fn rest_the_launcher(app: &AppHandle) {
    listener(app).rest(&LAUNCHER.into());
}

/// The AI features were turned on or off, and the hotkeys of them with it.
pub fn ai_turned(app: &AppHandle) {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        let app = &handle;
        let state = app.state::<State>();
        let of_ai = state.actions.iter().filter(|action| action.of_ai);
        let of_ai: Vec<Name> = of_ai.map(|action| action.name.into()).collect();
        if ai::is_on(app) {
            listen_for(app, |name| of_ai.contains(name));
        } else {
            of_ai.iter().for_each(|name| listener(app).rest(name));
        }
    });
    if let Err(error) = asked {
        log::error!("failed to turn the hotkeys of the AI features on or off: {error}");
    }
}

fn listen_for(app: &AppHandle, wanted: impl Fn(&Name) -> bool) {
    let ai = ai::is_on(app);
    let state = app.state::<State>();
    let is_there = |name: &Name| ai || state.action(name).is_none_or(|action| !action.of_ai);
    let came = listener(app).listen(|name| wanted(name) && is_there(name));
    if came.iter().any(|(_, registered)| registered.is_ok()) {
        log::info!("registered the global hotkeys");
    }
    for (action, registered) in came {
        if let Err(error) = registered {
            log::error!("failed to register the hotkey of {}: {error}", action.0);
        }
    }
}

/// Leaves the keys to what the action with the `name` shows, which has some that can be the
/// hotkey of something else, until [`give_back`]. The hotkey of the launcher works on, and
/// that of the action, and so do the keys lent to it, which [`lend`] does next. Those lent
/// to anything else wait.
pub fn hold(app: &AppHandle, name: &'static str) {
    let stay = |action: &Name| action.is_launcher() || action.0 == name;
    listener(app).pause(name, stay);
}

/// Once the keys lent to it are given back, which can be those of a hotkey.
pub fn give_back(app: &AppHandle) {
    listener(app).resume();
}

/// Has the keys do something for what `to` shows, whichever app has the keyboard, in the
/// place of those it had before. Without any, it has none any more. On the main thread.
pub fn lend(app: &AppHandle, to: &'static str, lent: Vec<Extra>) {
    listener(app).lend(to, lent.iter().map(|extra| extra.hotkey));
    let mut extras = extras(app);
    extras.retain(|(of, _)| *of != to);
    extras.extend(lent.into_iter().map(|extra| (to, extra)));
}

/// How long the keys that were passed on are on their way to the app in front.
#[cfg(feature = "claude-code")]
const PASSES_ON: Duration = Duration::from_millis(100);

/// Has the app in front have the hotkey of the action, which had nothing to do for it: the
/// app can have something of its own on the same keys. On the main thread.
#[cfg(feature = "claude-code")]
pub fn pass_on(app: &AppHandle, name: &'static str, hotkey: Hotkey) {
    listener(app).rest(&name.into());
    if let Err(error) = keyboard::press(hotkey.key, hotkey.held()) {
        log::error!("failed to pass the keys of a hotkey on: {error}");
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(PASSES_ON);
        let handle = app.clone();
        let asked = app.run_on_main_thread(move || listen_for(&handle, |one| one.0 == name));
        if let Err(error) = asked {
            log::error!("failed to listen for a hotkey again: {error}");
        }
    });
}

/// On the main thread.
pub fn names(app: &AppHandle) -> Names {
    let listener = listener(app);
    let state = app.state::<State>();
    let each = state.actions.iter().map(|action| {
        let action = Name::from(action.name);
        let hotkey = listener.hotkey(&action);
        (action, hotkey.map(name))
    });
    each.collect()
}

/// What the hotkeys read as that do the same as an item of the launcher, by its id. On
/// the main thread.
pub fn names_by_item(app: &AppHandle) -> HashMap<String, String> {
    let state = app.state::<State>();
    listener(app)
        .hotkeys()
        .filter_map(|(action, hotkey)| Some((state.item(action)?, name(hotkey))))
        .collect()
}

/// What the hotkey reads as. On the main thread.
pub fn name(hotkey: Hotkey) -> String {
    hotkey.name(keyboard::printed)
}

/// Has the next key the user presses in the window become the hotkey of the
/// action, and answers with how that ended. One that another action has is told of
/// `in_use`, and the next is waited for. An item gets one only while it is there.
#[tauri::command]
pub async fn choose_hotkey(
    window: WebviewWindow,
    action: Name,
    in_use: Channel<InUse>,
) -> Result<Ended, String> {
    let app = window.app_handle().clone();
    if app.state::<State>().action(&action).is_none() && name_of(&app, &action).is_none() {
        log::error!("failed to start choosing a hotkey: {} is gone", action.0);
        return Err("what the hotkey is for is not there".to_owned());
    }
    let (answer, mut answered) = channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        stop(&handle);
        let asked = Asked {
            action: action.clone(),
            in_use,
            window: window.label().to_owned(),
            answer,
        };
        // It may have lost the keyboard since it asked, and nothing would stop
        // it then.
        let has_keyboard = if asked.in_launcher() {
            launcher::has_keyboard()
        } else {
            window.is_focused().unwrap_or(false)
        };
        if !has_keyboard {
            self::answer(&handle, asked, End::Left);
            return;
        }
        let started = listener(&handle).choose(action, asked);
        if let Err(error) = started {
            log::error!("failed to start choosing a hotkey: {error}");
        }
    })
    .map_err(|error| error.to_string())?;
    answered
        .recv()
        .await
        .ok_or_else(|| "no hotkey could be chosen".to_owned())
}

/// Leaves the hotkey as it is when one is being chosen.
#[tauri::command]
pub fn stop_choosing_hotkey(app: AppHandle) {
    stop(&app);
}

/// Has the keys that were in use become the hotkey that is being chosen, and
/// leaves the action that had them without one.
#[tauri::command]
pub fn replace_hotkey(app: AppHandle) {
    let ended = listener(&app).replace();
    ended_with(&app, ended);
}

/// Leaves the action whose hotkey is being chosen without one.
#[tauri::command]
pub fn remove_hotkey(app: AppHandle) {
    let ended = listener(&app).remove();
    ended_with(&app, ended);
}

/// Leaves the action without a hotkey, though none is being chosen for it, and
/// answers with the hotkeys as they are then. On the main thread.
#[tauri::command]
pub fn remove_hotkey_of(app: AppHandle, action: Name) -> Names {
    forget(&app, &action);
    names(&app)
}

/// Leaves the item with the `id` without a hotkey, as it is gone. On the main thread.
pub fn on_item_gone(app: &AppHandle, id: &str) {
    forget(app, &id.into());
}

fn forget(app: &AppHandle, action: &Name) {
    if listener(app).forget(action) {
        keep(app, slice::from_ref(action));
    }
}

/// What the launcher shows of an item that can have a hotkey and that it lists. Nothing for
/// any other.
#[tauri::command]
pub fn hotkey_of_item(app: AppHandle, id: String) -> Option<OfItem> {
    let id = Name(id);
    name_of(&app, &id)?;
    let hotkey = listener(&app).hotkey(&id);
    Some(OfItem {
        id,
        hotkey: hotkey.map(name),
    })
}

/// A window that loses the keyboard hears no more keys. The steps to a permission
/// never have it, and may close while a hotkey is chosen in another window.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == permissions::steps::WINDOW_LABEL {
        return;
    }
    if matches!(event, WindowEvent::Focused(false) | WindowEvent::Destroyed) {
        stop(window.app_handle());
    }
}

/// The launcher hears no more keys either.
pub fn on_launcher_hidden(app: &AppHandle) {
    if is_choosing_in_launcher(&listener(app)) {
        stop(app);
    }
}

fn is_choosing_in_launcher(listener: &Listener<ThisMac, Name, Asked>) -> bool {
    listener.asked().is_some_and(Asked::in_launcher)
}

/// The keys that open and close what can be done with an item of the launcher
/// (`OPEN_ACTIONS` in `src/launcher/keys.ts`). There they close it as well while a
/// hotkey is chosen.
fn closes_the_actions(keys: Keys) -> bool {
    name(keys.hotkey) == "⌘ K"
}

fn stop(app: &AppHandle) {
    let ended = listener(app).stop();
    ended_with(app, ended);
}

/// Returns whether no one else is to have the key.
fn hear(app: &AppHandle, told: Told) -> bool {
    // The lock is let go before anything is done.
    let heard = {
        let mut listener = listener(app);
        match told {
            Told::HotkeyPressed(id) if let Some((to, hotkey)) = listener.lent(id) => {
                drop(listener);
                let extras = extras(app);
                let found = extras
                    .iter()
                    .find(|(of, extra)| *of == to && extra.hotkey == hotkey);
                let pressed = found.map(|(_, extra)| extra.pressed);
                drop(extras);
                if let Some(pressed) = pressed {
                    pressed(app);
                }
                return true;
            }
            Told::HotkeyPressed(id) => listener.hotkey_pressed(id),
            Told::KeyPressed {
                keys,
                repeated: false,
            } if is_choosing_in_launcher(&listener) && closes_the_actions(keys) => {
                listener.leave_with(keys)
            }
            Told::KeyPressed { keys, repeated } => listener.key_pressed(keys, repeated),
            Told::HotkeyReleased(id) => {
                listener.hotkey_released(id);
                return true;
            }
            Told::KeyReleased(key) => return listener.key_released(key),
            Told::ModifiersReleased => {
                listener.modifiers_released();
                // The page counts what is held too.
                return false;
            }
        }
    };
    let Heard {
        kept,
        act,
        ended,
        in_use,
    } = heard;
    let state = app.state::<State>();
    if let Some((asked, listener::InUse { hotkey, by })) = in_use {
        // A page that is gone is told nothing.
        let _ = asked.in_use.send(InUse {
            hotkey: name(hotkey),
            app: state.of_items.name(&by.0),
            replaceable: !by.always_has_one(),
            by,
        });
    }
    ended_with(app, ended);
    if let Some(name) = act {
        press(app, &name);
    }
    kept
}

fn press(app: &AppHandle, name: &Name) {
    let state = app.state::<State>();
    let Some(action) = state.action(name) else {
        state.of_items.pressed(app, &name.0);
        return;
    };
    let hotkey = listener(app).hotkey(name);
    if let Some(hotkey) = hotkey {
        (action.pressed)(app, hotkey);
    }
}

fn ended_with(app: &AppHandle, ended: Option<(Asked, End<Name>)>) {
    if let Some((asked, end)) = ended {
        answer(app, asked, end);
    }
}

fn answer(app: &AppHandle, asked: Asked, end: End<Name>) {
    keep(app, &end.to_keep(&asked.action));
    let how = How::from(&end);
    if how == How::Refused {
        beep();
    }
    if how == How::Chosen && asked.action.is_launcher() {
        (app.state::<State>().also.chosen)(app, &asked.window);
    }
    // A page that is gone waits for no answer.
    let _ = asked.answer.try_send(Ended {
        how,
        hotkeys: names(app),
    });
}

/// Keeps the hotkeys of the actions as they are now, also when one has none. Every
/// change of a hotkey comes here, and the pages hear that the items changed, which show
/// theirs.
fn keep(app: &AppHandle, actions: &[Name]) {
    let state = app.state::<State>();
    for action in actions {
        // One that was chosen is listened for.
        if state.action(action).is_some_and(|action| action.of_ai) && !ai::is_on(app) {
            listener(app).rest(action);
        }
        let hotkey = listener(app).hotkey(action);
        let kept = match state.action(action) {
            Some(action) => preferences::write(action.setting, &hotkey),
            None => state.of_items.keep(&action.0, name_of(app, action), hotkey),
        };
        match kept {
            Ok(()) => log::info!("kept what the hotkey is now: {}", state.setting(action)),
            Err(error) => log::error!("failed to keep the hotkey that was chosen: {error}"),
        }
    }
    if !actions.is_empty() {
        items::changed(app);
    }
}

/// What the item is called that a hotkey is for, if it is there.
fn name_of(app: &AppHandle, id: &Name) -> Option<String> {
    let state = app.state::<State>();
    if !state.is_of_an_item(id) {
        return None;
    }
    let listed = app.state::<Items>().of_kind(state.of_items.kind());
    let item = listed.items.iter().find(|item| item.id() == id.0)?;
    Some(item.name().to_owned())
}

fn extras(app: &AppHandle) -> MutexGuard<'_, Vec<(&'static str, Extra)>> {
    app.state::<State>()
        .inner()
        .extras
        .lock()
        .expect("the hotkeys never get poisoned")
}

fn listener(app: &AppHandle) -> MutexGuard<'_, Listener<ThisMac, Name, Asked>> {
    app.state::<State>()
        .inner()
        .listener
        .lock()
        .expect("the hotkeys never get poisoned")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SLACK: &str = "app:/Applications/Slack.app";

    struct Apps;

    impl OfItems for Apps {
        fn kind(&self) -> &'static str {
            "app"
        }

        fn setting(&self) -> &'static str {
            "appHotkeys"
        }

        fn read(&self) -> Vec<(String, Hotkey)> {
            Vec::new()
        }

        fn keep(&self, _: &str, _: Option<String>, _: Option<Hotkey>) -> Result<(), String> {
            Ok(())
        }

        fn name(&self, _: &str) -> Option<String> {
            None
        }

        fn pressed(&self, _: &AppHandle, _: &str) {}
    }

    fn state() -> State {
        let history = Action {
            name: "clipboardHistory",
            setting: "clipboardHistoryHotkey",
            first: Hotkey::SHIFT_COMMAND_V,
            item: Some("command:clipboard-history".to_owned()),
            of_ai: false,
            pressed: Box::new(|_, _| {}),
        };
        let also = AlsoForTheLauncher {
            pressed: |_| false,
            chosen: |_, _| {},
        };
        State::new(vec![history], Apps, also)
    }

    /// Under another name, the hotkey the user chose would be gone after an update.
    #[test]
    fn the_launcher_comes_first_with_the_names_and_the_hotkey_it_always_had() {
        let launcher = &state().actions[0];
        assert_eq!(launcher.name, "launcher");
        assert_eq!(launcher.setting, "launcherHotkey");
        assert_eq!(launcher.first, Hotkey::OPTION_SPACE);
    }

    #[test]
    fn knows_an_action_by_its_name_and_an_item_by_its_id() {
        for (name, item, setting) in [
            ("launcher", None, "launcherHotkey"),
            (
                "clipboardHistory",
                Some("command:clipboard-history"),
                "clipboardHistoryHotkey",
            ),
            (SLACK, Some(SLACK), "appHotkeys"),
        ] {
            let (state, name) = (state(), Name::from(name));
            assert_eq!(state.item(&name).as_deref(), item);
            assert_eq!(state.setting(&name), setting);
            assert_eq!(state.is_of_an_item(&name), name.0 == SLACK);
        }
        for other in ["setting:sound", "app:", "leftHalf"] {
            assert!(!state().is_of_an_item(&other.into()), "{other}");
        }
    }

    #[test]
    fn the_page_names_what_a_hotkey_is_for_as_hako_does() {
        for name in ["launcher", "leftHalf", SLACK] {
            let read: Name = serde_json::from_value(json!(name)).expect("a name");
            assert_eq!(read, Name::from(name));
            assert_eq!(serde_json::to_value(read).expect("JSON"), json!(name));
        }
    }

    #[test]
    fn tells_the_page_what_has_the_keys_by_the_names_it_knows() {
        for (by, app, replaceable) in [
            (LAUNCHER, None, false),
            ("clipboardHistory", None, true),
            (SLACK, Some("Slack"), true),
        ] {
            let by = Name::from(by);
            let in_use = InUse {
                hotkey: "⌥ Space".to_owned(),
                replaceable: !by.always_has_one(),
                by: by.clone(),
                app: app.map(str::to_owned),
            };
            assert_eq!(
                serde_json::to_value(in_use).expect("JSON"),
                json!({
                    "hotkey": "⌥ Space",
                    "by": by.0,
                    "app": app,
                    "replaceable": replaceable,
                })
            );
        }
    }

    #[test]
    fn tells_the_page_how_choosing_ended_by_the_names_it_knows() {
        let ended = [
            (End::Same, "chosen"),
            (End::Changed, "chosen"),
            (End::TakenFrom(SLACK.into()), "chosen"),
            (End::Stopped, "stopped"),
            (End::Left, "left"),
            (End::Refused, "refused"),
        ];
        for (end, name) in ended {
            let ended = Ended {
                how: How::from(&end),
                hotkeys: [(LAUNCHER.into(), None)].into(),
            };
            assert_eq!(
                serde_json::to_value(ended).expect("JSON"),
                json!({ "how": name, "hotkeys": { "launcher": null } })
            );
        }
    }

    #[test]
    fn tells_the_launcher_of_the_hotkey_of_an_item_by_the_names_it_knows() {
        let of_item = OfItem {
            id: SLACK.into(),
            hotkey: None,
        };
        assert_eq!(
            serde_json::to_value(of_item).expect("JSON"),
            json!({ "id": "app:/Applications/Slack.app", "hotkey": null })
        );
    }

    /// `null` is what the user chose, and no setting is what nobody did.
    #[test]
    fn having_no_hotkey_is_kept_and_read_back_as_a_choice() {
        let none: Option<Hotkey> = None;
        let kept = serde_json::to_string(&none).expect("JSON");
        let read: Option<Hotkey> = serde_json::from_str(&kept).expect("read");
        assert_eq!(read, None);
        assert_eq!(kept, "null");
        // As an earlier Hako kept one.
        let read: Option<Hotkey> =
            serde_json::from_str(r#"{"key":49,"option":true}"#).expect("read");
        assert_eq!(read, Some(Hotkey::OPTION_SPACE));
    }
}
