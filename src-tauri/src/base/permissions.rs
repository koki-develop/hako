//! The permissions the user gives Hako in System Settings: whether each is
//! given, what macOS calls it there, and what pressing its switch does. macOS
//! keeps them and tells nobody when one changes, so it is asked each time.

mod asking;
mod control;
mod finder;
mod platform;
pub mod steps;
mod waiting;

pub use asking::answer_if_asked;

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

use crate::base::{items, windows};
use crate::support::system::{self, Version, on_main_thread};
use crate::support::{clipboard, preferences};
use control::Control;
use finder::Finder;
use steps::Steps;

/// The macOS that has the user add an app by hand to let it control others, and
/// lets them allow it for some apps alone.
const ADDED_BY_HAND: Version = Version::new(27, 3);

/// The label `tauri.conf.json` gives the window with the permissions alone.
const LABEL: &str = "permissions";

/// The name under which it is kept that macOS was asked for the screen.
const ASKED_TO_SEE_SCREEN: &str = "askedToSeeScreen";

/// What to do once the window with the permissions is gone.
#[derive(Default)]
pub struct AfterClosing(Mutex<Option<Next>>);

/// What the window with the permissions asks for.
#[derive(Default)]
pub struct Needed(Mutex<&'static [Permission]>);

/// Who else goes by the permissions, and is told each time that they were read. On the
/// main thread.
pub struct Told(pub Vec<fn(&AppHandle)>);

type Next = Box<dyn FnOnce(&AppHandle) + Send>;

/// Something macOS lets an app do only once the user allows it. One is added
/// here, in what follows and in the page (`src/shared/ui/Permissions.tsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    /// To press keys in other apps and to move their windows, all of them.
    ControlApps,
    /// To read what other apps copied without the user being asked each time.
    ReadClipboard,
    /// To have the Finder move files.
    ControlFinder,
    /// To take pictures of the windows of other apps, and to read their titles.
    SeeScreen,
}

impl Permission {
    /// What the first start asks for. Once the user lets an app see the screen, macOS
    /// offers to open it anew, which would end the welcome halfway.
    const AT_FIRST: [Self; 3] = [Self::ControlApps, Self::ReadClipboard, Self::ControlFinder];

    /// What System Settings calls it.
    fn name(self, macos: Version) -> &'static str {
        match self {
            Self::ControlApps if macos >= ADDED_BY_HAND => "システムとアプリの保護の上書き",
            Self::ControlApps if macos >= Version::new(27, 0) => {
                "デバイスの制御とデータへのアクセス"
            }
            Self::ControlApps => "アクセシビリティ",
            Self::ReadClipboard => "ほかのアプリからペースト",
            Self::ControlFinder => "オートメーション",
            Self::SeeScreen => "画面収録とシステムオーディオ録音",
        }
    }

    /// Where it is in System Settings.
    fn address(self) -> &'static str {
        match self {
            Self::ControlApps => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            Self::ReadClipboard => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Pasteboard"
            }
            Self::ControlFinder => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation"
            }
            Self::SeeScreen => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
        }
    }

    /// Asks macOS anew what the user chose, where it only tells what is remembered
    /// otherwise. Not on the main thread.
    fn look(self) {
        match self {
            Self::ControlApps | Self::SeeScreen => control::look(),
            Self::ReadClipboard => {}
            Self::ControlFinder => {
                finder::look();
            }
        }
    }
}

/// What the page shows of a permission.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    permission: Permission,
    name_in_settings: &'static str,
    given: bool,
}

/// What macOS does with permissions.
trait Mac {
    fn version(&self) -> Version;
    fn control(&self) -> Control;
    fn access(&self) -> clipboard::Access;
    fn finder(&self) -> Finder;
    fn sees_screen(&self) -> bool;
    /// Whether macOS was ever asked for that, which it asks the user about once.
    fn has_asked_to_see_screen(&self) -> bool;
    /// Has macOS ask the user, which leads them to System Settings.
    fn ask_to_see_screen(&self);
    /// Has macOS ask the user, which leads them to System Settings before
    /// [`ADDED_BY_HAND`]. From then on it lists Hako among the apps that asked
    /// lately, for the user to add from there.
    fn ask_to_control_apps(&self);
    /// Has macOS ask the user, and does what is left once they answered.
    fn ask_to_read_clipboard(&self, then: fn(&Self));
    /// Has macOS ask the user, whose answer is all it takes.
    fn ask_to_control_finder(&self);
    fn open_settings(&self, permission: Permission);
    /// Waits for the user to give it.
    fn wait_for(&self, permission: Permission);

    fn is_given(&self, permission: Permission) -> bool {
        match permission {
            Permission::ControlApps => self.control() == Control::All,
            Permission::ReadClipboard => self.access().lets_read(),
            Permission::ControlFinder => self.finder() == Finder::Allowed,
            Permission::SeeScreen => self.sees_screen(),
        }
    }
}

fn read(mac: &impl Mac, permissions: &[Permission]) -> Vec<State> {
    permissions
        .iter()
        .map(|&permission| State {
            permission,
            name_in_settings: permission.name(mac.version()),
            given: mac.is_given(permission),
        })
        .collect()
}

/// Leads the user to where they give the permission, or take it back. Hako
/// cannot do either.
fn press(mac: &impl Mac, permission: Permission) {
    if mac.is_given(permission) {
        mac.open_settings(permission);
        return;
    }
    match permission {
        Permission::ControlApps if mac.version() >= ADDED_BY_HAND => {
            mac.ask_to_control_apps();
            lead_to_settings(mac, permission);
        }
        Permission::ControlApps => {
            // It asks each time until the permission is given, also a user who
            // said no.
            mac.ask_to_control_apps();
            mac.wait_for(permission);
        }
        Permission::ReadClipboard if mac.access() == clipboard::Access::NotAskedYet => {
            // What they answer is for that one time, so they are led on
            // whichever it is, and not before: the steps would show beside a
            // System Settings that is open for something else.
            mac.ask_to_read_clipboard(|mac| lead_to_settings(mac, Permission::ReadClipboard));
        }
        Permission::SeeScreen if !mac.has_asked_to_see_screen() => {
            mac.ask_to_see_screen();
            mac.wait_for(permission);
        }
        // It asks once.
        Permission::ControlFinder if mac.finder() == Finder::NotAskedYet => {
            mac.ask_to_control_finder();
        }
        Permission::ReadClipboard | Permission::ControlFinder | Permission::SeeScreen => {
            lead_to_settings(mac, permission);
        }
    }
}

fn lead_to_settings(mac: &impl Mac, permission: Permission) {
    mac.open_settings(permission);
    mac.wait_for(permission);
}

/// The steps to the permission in System Settings, or nothing where macOS leads
/// the user by itself.
fn steps_for(mac: &impl Mac, permission: Permission) -> Option<Steps> {
    match permission {
        Permission::ControlApps if mac.version() < ADDED_BY_HAND => None,
        Permission::ControlApps if mac.version() > ADDED_BY_HAND => Some(Steps::AllowAllApps),
        Permission::ControlApps if mac.control() == Control::Some => Some(Steps::AddAgain),
        Permission::ControlApps => Some(Steps::Add),
        Permission::ReadClipboard => Some(Steps::AllowReading),
        Permission::ControlFinder => Some(Steps::AllowFinder),
        // Hako is in the list with a switch.
        Permission::SeeScreen => None,
    }
}

struct Here {
    app: AppHandle,
    /// The label of the window with the switches.
    asker: String,
}

impl Here {
    fn new(app: &AppHandle, asker: &str) -> Self {
        Self {
            app: app.clone(),
            asker: asker.to_owned(),
        }
    }
}

impl Mac for Here {
    fn version(&self) -> Version {
        system::version()
    }

    fn control(&self) -> Control {
        control::known()
    }

    fn access(&self) -> clipboard::Access {
        clipboard::access()
    }

    fn finder(&self) -> Finder {
        finder::known()
    }

    fn sees_screen(&self) -> bool {
        control::sees_screen()
    }

    fn has_asked_to_see_screen(&self) -> bool {
        preferences::read(ASKED_TO_SEE_SCREEN).unwrap_or(false)
    }

    fn ask_to_see_screen(&self) {
        if let Err(error) = preferences::write(ASKED_TO_SEE_SCREEN, &true) {
            log::error!("failed to keep that macOS was asked for the screen: {error}");
        }
        // It answers without waiting for the user.
        platform::ask_to_see_screen();
    }

    fn ask_to_control_apps(&self) {
        control::ask();
    }

    fn ask_to_read_clipboard(&self, then: fn(&Self)) {
        let here = Self::new(&self.app, &self.asker);
        let asked_at = steps::turn(&self.app);
        std::thread::spawn(move || {
            clipboard::ask_by_reading();
            let app = here.app.clone();
            let asked = app.run_on_main_thread(move || {
                // The user may have gone on without an answer, or pressed again.
                if steps::turn(&here.app) == asked_at
                    && here.app.get_webview_window(&here.asker).is_some()
                {
                    then(&here);
                }
            });
            if let Err(error) = asked {
                log::error!("failed to open System Settings: {error}");
            }
        });
    }

    fn ask_to_control_finder(&self) {
        finder::ask();
    }

    fn open_settings(&self, permission: Permission) {
        match system::open_address(permission.address()) {
            Ok(()) => log::info!("opened System Settings for {permission:?}"),
            Err(error) => log::error!("failed to open System Settings: {error}"),
        }
    }

    fn wait_for(&self, permission: Permission) {
        steps::wait_for(&self.app, permission, &self.asker);
    }
}

/// The permissions the window asks for as they are: what is needed where one is
/// missing, and all of them on the first start.
#[tauri::command]
pub async fn read_permissions(app: AppHandle, window: WebviewWindow) -> Result<Vec<State>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let here = Here::new(&app, window.label());
        let needed = if window.label() == LABEL {
            *needed(&app)
        } else {
            &Permission::AT_FIRST
        };
        look(needed);
        // The clipboard has to be asked there.
        on_main_thread(&app, move || {
            tell(&here.app);
            read(&here, needed)
        })
    })
    .await
    .map_err(|error| error.to_string())?
    .ok_or_else(|| "Hako is quitting".to_owned())
}

/// The user pressed the switch of the permission in the window.
#[tauri::command]
pub fn press_permission(app: AppHandle, window: WebviewWindow, permission: Permission) {
    log::info!("the switch of {permission:?} was pressed");
    press(&Here::new(&app, window.label()), permission);
}

/// The window no longer shows the switches: nobody waits for a permission.
#[tauri::command]
pub fn leave_permissions(app: AppHandle) {
    steps::stop_waiting(&app);
}

/// Asks macOS for these permissions as they are now, for [`are_given`]. It takes a
/// moment, so not on the main thread.
pub fn look(needed: &[Permission]) {
    let both = needed.contains(&Permission::ControlApps) && needed.contains(&Permission::SeeScreen);
    for permission in needed {
        // One answer tells of the two.
        if !(both && *permission == Permission::SeeScreen) {
            permission.look();
        }
    }
}

/// Whether the user lets Hako control all apps, for a process that just started.
pub fn may_control_apps() -> bool {
    control::start().control == Control::All
}

/// Tells what goes by the permissions that they were read. On the main thread.
fn tell(app: &AppHandle) {
    items::permissions_read(app);
    for tell in &app.state::<Told>().0 {
        tell(app);
    }
}

/// Asks macOS for these permissions as they are now, and does `then` on the main
/// thread once it answered.
pub fn once_read(
    app: &AppHandle,
    needed: impl AsRef<[Permission]> + Send + 'static,
    then: impl FnOnce(&AppHandle) + Send + 'static,
) {
    let app = app.clone();
    std::thread::spawn(move || {
        look(needed.as_ref());
        let handle = app.clone();
        let asked = app.run_on_main_thread(move || {
            tell(&handle);
            then(&handle);
        });
        if let Err(error) = asked {
            log::error!("failed to go on once the permissions were read: {error}");
        }
    });
}

/// Whether the user gave these permissions, as macOS said when Hako last asked
/// ([`look`]). On the main thread.
pub fn are_given(app: &AppHandle, needed: &[Permission]) -> bool {
    let here = Here::new(app, LABEL);
    needed.iter().all(|&permission| here.is_given(permission))
}

/// The permissions the window with them asks for.
pub fn asked_for(app: &AppHandle) -> &'static [Permission] {
    *needed(app)
}

/// Opens the window with the permissions something needs, in the place of the
/// launcher. On the main thread.
pub fn open(app: &AppHandle, needed: &'static [Permission]) {
    *self::needed(app) = needed;
    windows::open(app, LABEL);
}

/// Asks macOS whether the user gave these permissions now. Not on the main thread.
pub fn read_now(app: &AppHandle, needed: &'static [Permission]) -> bool {
    look(needed);
    let here = app.clone();
    on_main_thread(app, move || are_given(&here, needed)).unwrap_or(false)
}

pub fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL).is_some()
}

pub fn has_keyboard(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL)
        .is_some_and(|window| window.is_focused().unwrap_or(false))
}

/// Closes the window with the permissions, and does `next` once it is gone.
pub fn close_and(app: &AppHandle, next: impl FnOnce(&AppHandle) + Send + 'static) {
    after_closing(app, Some(Box::new(next)));
    close(app);
}

/// The user is done with the window with the permissions.
#[tauri::command]
pub fn permissions_finished(app: AppHandle) {
    close(&app);
}

/// To be called once Hako has left the Dock for a window that closed
/// (`windows.rs`), or it would take the keyboard from the launcher.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() == LABEL
        && matches!(event, WindowEvent::Destroyed)
        && let Some(next) = after_closing(window.app_handle(), None)
    {
        next(window.app_handle());
    }
}

/// Closes the window with the permissions.
pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL)
        && let Err(error) = window.close()
    {
        log::error!("failed to close the window of {LABEL}: {error}");
    }
}

/// Sets what to do once the window is gone, and gives what was set before.
fn after_closing(app: &AppHandle, next: Option<Next>) -> Option<Next> {
    let state = app.state::<AfterClosing>();
    let mut set = state.0.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::replace(&mut set, next)
}

fn needed(app: &AppHandle) -> MutexGuard<'_, &'static [Permission]> {
    app.state::<Needed>()
        .inner()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Records which permissions Hako has, once as it starts.
pub fn record() {
    let macos = system::version();
    let allowed = control::start();
    log::info!(
        "on macOS {}.{}, the apps Hako may control: {:?}, may see the screen: {}",
        macos.major,
        macos.minor,
        allowed.control,
        allowed.sees_screen
    );
    finder::start();
    if macos >= ADDED_BY_HAND && !platform::tells_all_apps_from_some() {
        log::error!("macOS cannot tell whether Hako may control all apps or some alone");
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    const ALL: [Permission; 4] = [
        Permission::ControlApps,
        Permission::ReadClipboard,
        Permission::ControlFinder,
        Permission::SeeScreen,
    ];

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Did {
        AskToControl,
        AskToRead,
        AskToControlFinder,
        AskToSee,
        Open(Permission),
        Wait(Permission),
    }

    struct Fake {
        version: Version,
        control: Control,
        access: clipboard::Access,
        finder: Finder,
        sees_screen: bool,
        has_asked_to_see_screen: Cell<bool>,
        did: RefCell<Vec<Did>>,
    }

    impl Fake {
        fn on(major: u64, minor: u64) -> Self {
            Self {
                version: Version::new(major, minor),
                control: Control::None,
                access: clipboard::Access::NotAskedYet,
                finder: Finder::NotAskedYet,
                sees_screen: false,
                has_asked_to_see_screen: Cell::new(false),
                did: RefCell::default(),
            }
        }

        /// What pressing the switch did.
        fn press(&self, permission: Permission) -> Vec<Did> {
            press(self, permission);
            self.did.take()
        }

        fn did(&self, did: Did) {
            self.did.borrow_mut().push(did);
        }
    }

    impl Mac for Fake {
        fn version(&self) -> Version {
            self.version
        }

        fn control(&self) -> Control {
            self.control
        }

        fn access(&self) -> clipboard::Access {
            self.access
        }

        fn finder(&self) -> Finder {
            self.finder
        }

        fn sees_screen(&self) -> bool {
            self.sees_screen
        }

        fn has_asked_to_see_screen(&self) -> bool {
            self.has_asked_to_see_screen.get()
        }

        fn ask_to_see_screen(&self) {
            self.has_asked_to_see_screen.set(true);
            self.did(Did::AskToSee);
        }

        fn ask_to_control_apps(&self) {
            self.did(Did::AskToControl);
        }

        fn ask_to_read_clipboard(&self, then: fn(&Self)) {
            self.did(Did::AskToRead);
            then(self);
        }

        fn ask_to_control_finder(&self) {
            self.did(Did::AskToControlFinder);
        }

        fn open_settings(&self, permission: Permission) {
            self.did(Did::Open(permission));
        }

        fn wait_for(&self, permission: Permission) {
            self.did(Did::Wait(permission));
        }
    }

    #[test]
    fn calls_a_permission_what_that_macos_does() {
        let name = |major, minor| Permission::ControlApps.name(Version::new(major, minor));
        assert_eq!(name(15, 7), "アクセシビリティ");
        assert_eq!(name(26, 7), "アクセシビリティ");
        assert_eq!(name(27, 0), "デバイスの制御とデータへのアクセス");
        assert_eq!(name(27, 2), "デバイスの制御とデータへのアクセス");
        assert_eq!(name(27, 3), "システムとアプリの保護の上書き");
        assert_eq!(name(28, 0), "システムとアプリの保護の上書き");
    }

    #[test]
    fn gives_the_page_every_permission_by_the_names_it_knows() {
        let mac = Fake {
            access: clipboard::Access::AlwaysAllowed,
            ..Fake::on(27, 2)
        };
        assert_eq!(
            serde_json::to_value(read(&mac, &ALL)).expect("JSON"),
            serde_json::json!([
                {
                    "permission": "controlApps",
                    "nameInSettings": "デバイスの制御とデータへのアクセス",
                    "given": false,
                },
                {
                    "permission": "readClipboard",
                    "nameInSettings": "ほかのアプリからペースト",
                    "given": true,
                },
                {
                    "permission": "controlFinder",
                    "nameInSettings": "オートメーション",
                    "given": false,
                },
                {
                    "permission": "seeScreen",
                    "nameInSettings": "画面収録とシステムオーディオ録音",
                    "given": false,
                },
            ])
        );
    }

    #[test]
    fn gives_the_page_what_is_needed_alone() {
        let shown = read(&Fake::on(26, 7), &[Permission::ReadClipboard]);
        let permissions: Vec<_> = shown.iter().map(|state| state.permission).collect();
        assert_eq!(permissions, [Permission::ReadClipboard]);
    }

    #[test]
    fn macos_asks_and_leads_to_system_settings_each_time() {
        for (major, minor) in [(26, 7), (27, 2)] {
            let mac = Fake::on(major, minor);
            for _ in 0..2 {
                assert_eq!(
                    mac.press(Permission::ControlApps),
                    [Did::AskToControl, Did::Wait(Permission::ControlApps)]
                );
            }
        }
    }

    #[test]
    fn system_settings_opens_at_once_where_an_app_is_added_by_hand() {
        for (major, minor) in [(27, 3), (27, 4), (28, 0)] {
            assert_eq!(
                Fake::on(major, minor).press(Permission::ControlApps),
                [
                    Did::AskToControl,
                    Did::Open(Permission::ControlApps),
                    Did::Wait(Permission::ControlApps),
                ]
            );
        }
    }

    #[test]
    fn macos_asks_about_the_clipboard_once_and_system_settings_opens_after_the_answer() {
        let mut mac = Fake::on(27, 2);
        let led = [
            Did::Open(Permission::ReadClipboard),
            Did::Wait(Permission::ReadClipboard),
        ];
        assert_eq!(
            mac.press(Permission::ReadClipboard),
            [Did::AskToRead, led[0], led[1]]
        );
        for access in [clipboard::Access::Asks, clipboard::Access::Denied] {
            mac.access = access;
            assert_eq!(mac.press(Permission::ReadClipboard), led);
        }
    }

    #[test]
    fn macos_asks_about_the_finder_once_and_system_settings_opens_after_a_no() {
        let mut mac = Fake::on(27, 2);
        assert_eq!(
            mac.press(Permission::ControlFinder),
            [Did::AskToControlFinder]
        );
        mac.finder = Finder::Denied;
        assert_eq!(
            mac.press(Permission::ControlFinder),
            [
                Did::Open(Permission::ControlFinder),
                Did::Wait(Permission::ControlFinder),
            ]
        );
    }

    #[test]
    fn macos_asks_about_the_screen_once_and_system_settings_opens_from_then_on() {
        let see = Permission::SeeScreen;
        let mac = Fake::on(26, 7);
        assert_eq!(mac.press(see), [Did::AskToSee, Did::Wait(see)]);
        for _ in 0..2 {
            assert_eq!(mac.press(see), [Did::Open(see), Did::Wait(see)]);
        }
    }

    #[test]
    fn a_permission_that_is_given_is_taken_back_in_system_settings() {
        for permission in ALL {
            for (major, minor) in [(26, 7), (27, 2), (27, 3)] {
                let mac = Fake {
                    control: Control::All,
                    access: clipboard::Access::AlwaysAllowed,
                    finder: Finder::Allowed,
                    sees_screen: true,
                    ..Fake::on(major, minor)
                };
                assert_eq!(mac.press(permission), [Did::Open(permission)]);
            }
        }
    }

    #[test]
    fn controlling_some_apps_alone_is_as_good_as_none() {
        let mac = Fake {
            control: Control::Some,
            ..Fake::on(27, 3)
        };
        assert!(!mac.is_given(Permission::ControlApps));
        assert_eq!(
            mac.press(Permission::ControlApps),
            [
                Did::AskToControl,
                Did::Open(Permission::ControlApps),
                Did::Wait(Permission::ControlApps),
            ]
        );
    }

    #[test]
    fn the_steps_are_those_of_that_macos_and_of_what_is_allowed() {
        let steps = |major, minor, control| {
            let mac = Fake {
                control,
                ..Fake::on(major, minor)
            };
            steps_for(&mac, Permission::ControlApps)
        };
        assert_eq!(steps(26, 7, Control::None), None);
        assert_eq!(steps(27, 2, Control::None), None);
        assert_eq!(steps(27, 3, Control::None), Some(Steps::Add));
        assert_eq!(steps(27, 3, Control::Some), Some(Steps::AddAgain));
        assert_eq!(steps(27, 4, Control::None), Some(Steps::AllowAllApps));
        assert_eq!(steps(28, 0, Control::Some), Some(Steps::AllowAllApps));
        for (major, minor) in [(26, 7), (27, 2), (28, 0)] {
            assert_eq!(
                steps_for(&Fake::on(major, minor), Permission::ReadClipboard),
                Some(Steps::AllowReading)
            );
            assert_eq!(
                steps_for(&Fake::on(major, minor), Permission::ControlFinder),
                Some(Steps::AllowFinder)
            );
        }
    }
}
