//! The global hotkeys, each of which does an [`Action`], and choosing another
//! by pressing it, which any page can ask for.

mod apps;
pub mod key;
mod listener;
mod platform;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::slice;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::async_runtime::{Sender, channel};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

use crate::app::{commands, welcome};
use crate::base::items::{self, Items};
use crate::base::{launcher, opening, permissions};
use crate::features::window_management::{self, Place};
use crate::features::{clipboard, switcher};
use crate::support::beep::beep;
use crate::support::search::Searchable;
use crate::support::{keyboard, preferences};
use apps::{App, AppHotkeys};
use key::{Hotkey, Keys};
use listener::{End, Heard, Kept, Listener, Purpose};
use platform::{ThisMac, Told};

/// What a hotkey does. A new one is added here, in [`Action::ALL`] and in the
/// `Action` of `src/shared/page/backend.ts`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// Shows the launcher, or hides it when it is showing.
    Launcher,
    /// The same, with the clipboard history.
    ClipboardHistory,
    /// Lists the windows to go to one, for as long as its modifiers are held.
    Switcher,
    /// Moves the window the user works in there.
    #[serde(untagged)]
    MoveWindow(Place),
    /// Brings an app to the front, which it stays in when it is there. The page
    /// passes the id of its item in the place of a name.
    #[serde(untagged)]
    App(App),
}

impl Action {
    /// All but the apps, which are as many as the user gave a hotkey.
    const ALL: [Action; 8] = [
        Action::Launcher,
        Action::ClipboardHistory,
        Action::Switcher,
        Action::MoveWindow(Place::LeftHalf),
        Action::MoveWindow(Place::RightHalf),
        Action::MoveWindow(Place::TopHalf),
        Action::MoveWindow(Place::BottomHalf),
        Action::MoveWindow(Place::Maximized),
    ];

    /// Those that this macOS has what they need for.
    fn all_there() -> impl Iterator<Item = Action> {
        let is_there = |action: &Action| *action != Action::Switcher || switcher::is_there();
        Action::ALL.into_iter().filter(is_there)
    }

    /// The name its hotkey is kept under.
    fn setting(&self) -> &'static str {
        match self {
            Action::Launcher => "launcherHotkey",
            Action::ClipboardHistory => "clipboardHistoryHotkey",
            Action::Switcher => "switcherHotkey",
            Action::MoveWindow(Place::LeftHalf) => "leftHalfHotkey",
            Action::MoveWindow(Place::RightHalf) => "rightHalfHotkey",
            Action::MoveWindow(Place::TopHalf) => "topHalfHotkey",
            Action::MoveWindow(Place::BottomHalf) => "bottomHalfHotkey",
            Action::MoveWindow(Place::Maximized) => "maximizedHotkey",
            Action::App(_) => apps::SETTING,
        }
    }

    /// The id of the item of the launcher that does the same, which its hotkey shows on.
    fn item(&self) -> Option<String> {
        match self {
            Action::Launcher => None,
            Action::ClipboardHistory => Some(commands::id(commands::CLIPBOARD_HISTORY)),
            Action::Switcher => Some(commands::id(commands::SWITCH_WINDOWS)),
            Action::MoveWindow(place) => window_management::item(*place),
            Action::App(given) => Some(given.id()),
        }
    }

    fn default_hotkey(&self) -> Option<Hotkey> {
        match self {
            Action::Launcher => Some(Hotkey::OPTION_SPACE),
            Action::ClipboardHistory => Some(Hotkey::SHIFT_COMMAND_V),
            Action::Switcher => Some(Hotkey::OPTION_TAB),
            Action::MoveWindow(place) => Some(Hotkey::control_option(match place {
                Place::LeftHalf => key::LEFT,
                Place::RightHalf => key::RIGHT,
                Place::TopHalf => key::UP,
                Place::BottomHalf => key::DOWN,
                Place::Maximized => key::RETURN,
            })),
            Action::App(_) => None,
        }
    }

    fn run(&self, app: &AppHandle) {
        match self {
            Action::Launcher => {
                log::info!("the hotkey of the launcher was pressed");
                if !welcome::hotkey_pressed(app) {
                    launcher::toggle(app, launcher::Screen::Items);
                }
            }
            Action::ClipboardHistory => {
                log::info!("the hotkey of the clipboard history was pressed");
                clipboard::screen::toggle(app);
            }
            Action::Switcher => {
                let hotkey = listener(app).hotkey(self);
                if let Some(hotkey) = hotkey {
                    switcher::press(app, hotkey);
                }
            }
            Action::MoveWindow(place) => {
                log::info!("the hotkey to move a window was pressed: {place:?}");
                window_management::move_by_hotkey(app, *place);
            }
            Action::App(opened) => {
                log::info!("the hotkey of an app was pressed");
                opening::open_by_hotkey(app, PathBuf::from(opened.path()));
            }
        }
    }
}

impl Purpose for Action {
    /// Without the one of the launcher, Hako could only be opened by its icon.
    fn always_has_one(&self) -> bool {
        match self {
            Action::Launcher => true,
            Action::ClipboardHistory => false,
            Action::Switcher => false,
            Action::MoveWindow(_) => false,
            Action::App(_) => false,
        }
    }
}

/// What the hotkey of each action in [`Action::ALL`] reads as, or nothing for one
/// without.
pub type Names = BTreeMap<Action, Option<String>>;

/// Keys pressed to become a hotkey that another action has.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InUse {
    hotkey: String,
    by: Action,
    /// What the app is called that has it, if one has. The page has the other names.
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

impl From<&End<Action>> for How {
    fn from(end: &End<Action>) -> How {
        match end {
            End::Same | End::Changed | End::TakenFrom(_) => How::Chosen,
            End::Stopped => How::Stopped,
            End::Left => How::Left,
            End::Refused => How::Refused,
        }
    }
}

/// What the settings list of the apps for what was typed.
#[derive(Debug, Serialize)]
pub struct AppRows {
    rows: Vec<AppRow>,
    /// Whether the apps have been looked for yet. Until then there are no rows.
    complete: bool,
}

#[derive(Debug, Serialize)]
struct AppRow {
    /// What the page names the app by when it asks for a hotkey.
    id: Action,
    name: String,
    /// The address of its icon, or nothing for an app that is gone.
    icon: Option<String>,
    hotkey: Option<String>,
}

/// The hotkey of an item of the launcher.
#[derive(Debug, Serialize)]
pub struct OfItem {
    /// What the page names it by when it asks for a hotkey.
    id: Action,
    hotkey: Option<String>,
}

#[derive(Clone)]
struct Asked {
    action: Action,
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
    listener: Mutex<Listener<ThisMac, Action, Asked>>,
    /// The ones of apps as they are kept.
    apps: Mutex<AppHotkeys>,
}

impl State {
    pub fn new() -> State {
        State {
            listener: Mutex::new(Listener::new(ThisMac)),
            apps: Mutex::default(),
        }
    }
}

/// Gets the hotkeys ready, for the user to see and choose. They do nothing until
/// [`listen`], or until the user has chosen one.
pub fn start(app: &AppHandle) -> Result<(), String> {
    let kept = Action::all_there().map(|action| {
        let kept = match (preferences::read(action.setting()), action.default_hotkey()) {
            (None, Some(first)) => Kept::First(first),
            (chosen, _) => Kept::Chosen(chosen.flatten()),
        };
        (action, kept)
    });
    let given = AppHotkeys::read(preferences::read(apps::SETTING).unwrap_or_default());
    let of_apps = given
        .each()
        .map(|(given, hotkey)| (Action::App(given), Kept::Chosen(Some(hotkey))));
    let without = listener(app).start(kept.into_iter().chain(of_apps));
    *app_hotkeys(app) = given;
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
    listen_for(app, |action| *action == Action::Launcher);
}

/// Has the one of the launcher do nothing until it is listened for again.
pub fn rest_the_launcher(app: &AppHandle) {
    listener(app).rest(&Action::Launcher);
}

fn listen_for(app: &AppHandle, wanted: impl Fn(&Action) -> bool) {
    let came = listener(app).listen(wanted);
    if came.iter().any(|(_, registered)| registered.is_ok()) {
        log::info!("registered the global hotkeys");
    }
    for (action, registered) in came {
        if let Err(error) = registered {
            log::error!("failed to register the hotkey of {action:?}: {error}");
        }
    }
}

/// Leaves the keys to the list of the switcher, which has some that can be the hotkey of
/// something else, until [`give_back`]. `extra` is one that is its own alone.
pub fn give_to_switcher(app: &AppHandle, extra: Option<Hotkey>) {
    let stay = |action: &Action| matches!(action, Action::Launcher | Action::Switcher);
    listener(app).pause(stay, extra);
}

pub fn give_back(app: &AppHandle) {
    listener(app).resume();
}

/// On the main thread.
pub fn names(app: &AppHandle) -> Names {
    let listener = listener(app);
    Action::all_there()
        .map(|action| {
            let hotkey = listener.hotkey(&action);
            (action, hotkey.map(name))
        })
        .collect()
}

/// What the hotkeys read as that do the same as an item of the launcher, by its id. On
/// the main thread.
pub fn names_by_item(app: &AppHandle) -> HashMap<String, String> {
    listener(app)
        .hotkeys()
        .filter_map(|(action, hotkey)| Some((action.item()?, name(hotkey))))
        .collect()
}

/// On the main thread.
fn name(hotkey: Hotkey) -> String {
    hotkey.name(keyboard::printed)
}

/// Has the next key the user presses in the window become the hotkey of the
/// action, and answers with how that ended. One that another action has is told of
/// `in_use`, and the next is waited for. An app gets one only while it is there.
#[tauri::command]
pub async fn choose_hotkey(
    window: WebviewWindow,
    action: Action,
    in_use: Channel<InUse>,
) -> Result<Ended, String> {
    let app = window.app_handle().clone();
    if let Action::App(given) = &action
        && name_of(&app, given).is_none()
    {
        log::error!(
            "failed to start choosing a hotkey: {} is gone",
            given.path()
        );
        return Err("the app is not there".to_owned());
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
pub fn remove_hotkey_of(app: AppHandle, action: Action) -> Names {
    forget(&app, &action);
    names(&app)
}

/// Leaves the app at `path` without a hotkey, as it was uninstalled. On the main thread.
pub fn on_uninstalled(app: &AppHandle, path: &str) {
    forget(app, &Action::App(App::at(path)));
}

fn forget(app: &AppHandle, action: &Action) {
    if listener(app).forget(action) {
        keep(app, slice::from_ref(action));
    }
}

/// The apps `query` finds, the one with the closest name first. On the main thread.
#[tauri::command]
pub fn search_app_hotkeys(app: AppHandle, items: tauri::State<Items>, query: String) -> AppRows {
    let listed = items.of_kind(crate::features::apps::KIND);
    if !listed.complete {
        return AppRows {
            rows: Vec::new(),
            complete: false,
        };
    }
    let found = apps::found(&listed.items, &app_hotkeys(&app), &query);
    AppRows {
        rows: found
            .into_iter()
            .map(|row| AppRow {
                hotkey: row.hotkey.map(name),
                id: Action::App(row.app),
                name: row.name,
                icon: row.icon,
            })
            .collect(),
        complete: true,
    }
}

/// What the launcher shows of an item that can have a hotkey, which is an app it
/// lists. Nothing for any other.
#[tauri::command]
pub fn hotkey_of_item(app: AppHandle, id: String) -> Option<OfItem> {
    let given = App::try_from(id).ok()?;
    name_of(&app, &given)?;
    let action = Action::App(given);
    let hotkey = listener(&app).hotkey(&action);
    Some(OfItem {
        id: action,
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

fn is_choosing_in_launcher(listener: &Listener<ThisMac, Action, Asked>) -> bool {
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
            Told::HotkeyPressed(id) if listener.is_extra(id) => {
                drop(listener);
                switcher::press_back(app);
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
    if let Some((asked, listener::InUse { hotkey, by })) = in_use {
        // A page that is gone is told nothing.
        let _ = asked.in_use.send(InUse {
            hotkey: name(hotkey),
            app: match &by {
                Action::App(given) => app_hotkeys(app).name(given).map(str::to_owned),
                _ => None,
            },
            replaceable: !by.always_has_one(),
            by,
        });
    }
    ended_with(app, ended);
    if let Some(action) = act {
        action.run(app);
    }
    kept
}

fn ended_with(app: &AppHandle, ended: Option<(Asked, End<Action>)>) {
    if let Some((asked, end)) = ended {
        answer(app, asked, end);
    }
}

fn answer(app: &AppHandle, asked: Asked, end: End<Action>) {
    keep(app, &end.to_keep(&asked.action));
    let how = How::from(&end);
    if how == How::Refused {
        beep();
    }
    if how == How::Chosen && asked.action == Action::Launcher {
        welcome::hotkey_chosen(app, &asked.window);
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
fn keep(app: &AppHandle, actions: &[Action]) {
    for action in actions {
        let hotkey = listener(app).hotkey(action);
        let kept = match action {
            Action::App(given) => keep_of_app(app, given, hotkey),
            _ => preferences::write(action.setting(), &hotkey),
        };
        match kept {
            Ok(()) => log::info!("kept what the hotkey is now: {}", action.setting()),
            Err(error) => log::error!("failed to keep the hotkey that was chosen: {error}"),
        }
    }
    if !actions.is_empty() {
        items::changed(app);
    }
}

fn keep_of_app(app: &AppHandle, given: &App, hotkey: Option<Hotkey>) -> Result<(), String> {
    let mut hotkeys = app_hotkeys(app);
    match hotkey {
        Some(hotkey) => {
            // It can go while its hotkey is chosen.
            let name = name_of(app, given).unwrap_or_else(|| given.path().to_owned());
            hotkeys.give(given, &name, hotkey);
        }
        None => hotkeys.remove(given),
    }
    preferences::write(apps::SETTING, &*hotkeys)
}

/// What the app is called, if it is there.
fn name_of(app: &AppHandle, given: &App) -> Option<String> {
    let listed = app.state::<Items>().of_kind(crate::features::apps::KIND);
    let item = listed.items.iter().find(|item| item.id() == given.id())?;
    Some(item.name().to_owned())
}

fn app_hotkeys(app: &AppHandle) -> MutexGuard<'_, AppHotkeys> {
    app.state::<State>()
        .inner()
        .apps
        .lock()
        .expect("the hotkeys never get poisoned")
}

fn listener(app: &AppHandle) -> MutexGuard<'_, Listener<ThisMac, Action, Asked>> {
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
    use crate::app::commands::Commands;
    use crate::base::items::Source;

    fn slack() -> Action {
        serde_json::from_value(json!("app:/Applications/Slack.app")).expect("an action")
    }

    /// Under another name, the hotkey the user chose would be gone after an
    /// update.
    #[test]
    fn a_hotkey_is_kept_under_the_name_it_always_was() {
        assert_eq!(
            Action::ALL.map(|action| action.setting()),
            [
                "launcherHotkey",
                "clipboardHistoryHotkey",
                "switcherHotkey",
                "leftHalfHotkey",
                "rightHalfHotkey",
                "topHalfHotkey",
                "bottomHalfHotkey",
                "maximizedHotkey",
            ]
        );
        assert_eq!(slack().setting(), "appHotkeys");
    }

    /// Under an id the launcher does not list, the hotkey would show nowhere.
    #[test]
    fn a_hotkey_shows_on_the_item_that_does_the_same() {
        let listed: Vec<String> = [
            Commands::all().listed(),
            window_management::Actions::new().listed(),
        ]
        .iter()
        .flat_map(|listed| listed.items.iter().map(|item| item.id().to_owned()))
        .collect();
        let ids = Action::ALL.map(|action| action.item());
        assert_eq!(
            ids.each_ref().map(Option::as_deref),
            [
                None,
                Some("command:clipboard-history"),
                Some("command:switch-windows"),
                Some("window:leftHalf"),
                Some("window:rightHalf"),
                Some("window:topHalf"),
                Some("window:bottomHalf"),
                Some("window:maximized"),
            ]
        );
        for id in ids.into_iter().flatten() {
            assert!(listed.contains(&id), "{id}");
        }
        assert_eq!(
            slack().item().as_deref(),
            Some("app:/Applications/Slack.app")
        );
    }

    #[test]
    fn the_page_names_an_action_or_the_item_of_an_app() {
        for name in ["launcher", "leftHalf", "app:/Applications/Slack.app"] {
            let action: Action = serde_json::from_value(json!(name)).expect("an action");
            assert_eq!(serde_json::to_value(action).expect("JSON"), json!(name));
        }
        assert!(serde_json::from_value::<Action>(json!("setting:sound")).is_err());
    }

    #[test]
    fn the_first_hotkeys_are_those_the_design_has() {
        let printed = |_| Some("v".to_owned());
        assert_eq!(
            Action::ALL.map(|action| {
                let first = action.default_hotkey().expect("a hotkey");
                first.name(printed)
            }),
            [
                "⌥ Space",
                "⇧ ⌘ V",
                "⌥ ⇥",
                "⌃ ⌥ ←",
                "⌃ ⌥ →",
                "⌃ ⌥ ↑",
                "⌃ ⌥ ↓",
                "⌃ ⌥ ↩"
            ]
        );
    }

    #[test]
    fn tells_the_page_what_has_the_keys_by_the_names_it_knows() {
        let of_actions = Action::ALL.map(|by| {
            let in_use = InUse {
                hotkey: "⌥ Space".to_owned(),
                replaceable: !by.always_has_one(),
                by,
                app: None,
            };
            serde_json::to_value(in_use).expect("JSON")
        });
        let names = [
            "launcher",
            "clipboardHistory",
            "switcher",
            "leftHalf",
            "rightHalf",
            "topHalf",
            "bottomHalf",
            "maximized",
        ];
        assert_eq!(
            of_actions,
            names.map(|name| json!({
                "hotkey": "⌥ Space",
                "by": name,
                "app": null,
                "replaceable": name != "launcher",
            }))
        );
        let of_app = InUse {
            hotkey: "⌥ S".to_owned(),
            replaceable: !slack().always_has_one(),
            by: slack(),
            app: Some("Slack".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(of_app).expect("JSON"),
            json!({
                "hotkey": "⌥ S",
                "by": "app:/Applications/Slack.app",
                "app": "Slack",
                "replaceable": true,
            })
        );
    }

    #[test]
    fn tells_the_page_how_choosing_ended_by_the_names_it_knows() {
        let ended = [
            (End::Same, "chosen"),
            (End::Changed, "chosen"),
            (End::TakenFrom(slack()), "chosen"),
            (End::Stopped, "stopped"),
            (End::Left, "left"),
            (End::Refused, "refused"),
        ];
        for (end, name) in ended {
            let ended = Ended {
                how: How::from(&end),
                hotkeys: [(Action::Launcher, None)].into(),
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
            id: slack(),
            hotkey: None,
        };
        assert_eq!(
            serde_json::to_value(of_item).expect("JSON"),
            json!({ "id": "app:/Applications/Slack.app", "hotkey": null })
        );
    }

    #[test]
    fn tells_the_page_of_the_rows_by_the_names_it_knows() {
        let row = AppRow {
            id: slack(),
            name: "Slack".to_owned(),
            icon: None,
            hotkey: Some("⌥ S".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(AppRows {
                rows: vec![row],
                complete: true
            })
            .expect("JSON"),
            json!({
                "rows": [{
                    "id": "app:/Applications/Slack.app",
                    "name": "Slack",
                    "icon": null,
                    "hotkey": "⌥ S",
                }],
                "complete": true,
            })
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
