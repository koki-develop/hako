//! The permissions the user gives Hako in System Settings: whether each is
//! given, what macOS calls it there, and what pressing its switch does. macOS
//! keeps them and tells nobody when one changes, so it is asked each time.

mod platform;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::system::{self, Version};
use crate::{clipboard, preferences};

/// Where Hako keeps that it had macOS ask for [`Permission::ControlApps`] once.
const ASKED: &str = "askedToControlApps";

/// The macOS that has the user add an app by hand to let it control others, and
/// lets them allow it for some apps alone.
const ADDED_BY_HAND: Version = Version::new(27, 3);

/// Something macOS lets an app do only once the user allows it. One is added
/// here, in what follows and in the page (`src/welcome/Permissions.tsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    /// To press keys in other apps, all of them.
    ControlApps,
    /// To read what other apps copied without the user being asked each time.
    ReadClipboard,
}

impl Permission {
    const ALL: [Self; 2] = [Self::ControlApps, Self::ReadClipboard];

    /// What System Settings calls it.
    fn name(self, macos: Version) -> &'static str {
        match self {
            Self::ControlApps if macos >= ADDED_BY_HAND => "システムとアプリの保護の上書き",
            Self::ControlApps if macos >= Version::new(27, 0) => {
                "デバイスの制御とデータへのアクセス"
            }
            Self::ControlApps => "アクセシビリティ",
            Self::ReadClipboard => "ほかのアプリからペースト",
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

/// What macOS does with permissions, and what Hako remembers of it.
trait Mac {
    fn version(&self) -> Version;
    fn is_given(&self, permission: Permission) -> bool;
    /// Has macOS ask the user, unless Hako is in its list already.
    fn ask_to_control_apps(&self);
    fn asked_to_control_apps(&self) -> bool;
    fn remember_asking(&self);
    /// Has macOS list Hako among the apps that asked lately, for the user to
    /// add from there.
    fn request_to_control_apps(&self);
    fn asked_to_read_clipboard(&self) -> bool;
    /// Has macOS ask the user, and opens System Settings once they answered:
    /// what they answer there is for that one time.
    fn ask_to_read_clipboard(&self);
    fn open_settings(&self, permission: Permission);
}

fn read(mac: &impl Mac) -> Vec<State> {
    Permission::ALL
        .into_iter()
        .map(|permission| State {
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
            mac.request_to_control_apps();
            mac.open_settings(permission);
        }
        Permission::ControlApps => {
            // Asked again too: macOS asks once more when the user has taken Hako
            // off its list, and otherwise does nothing.
            mac.ask_to_control_apps();
            if mac.asked_to_control_apps() {
                mac.open_settings(permission);
            } else {
                mac.remember_asking();
            }
        }
        Permission::ReadClipboard if mac.asked_to_read_clipboard() => {
            mac.open_settings(permission);
        }
        Permission::ReadClipboard => mac.ask_to_read_clipboard(),
    }
}

struct Here(AppHandle);

impl Mac for Here {
    fn version(&self) -> Version {
        system::version()
    }

    fn is_given(&self, permission: Permission) -> bool {
        match permission {
            Permission::ControlApps => platform::controls_apps(),
            Permission::ReadClipboard => clipboard::access().lets_read(),
        }
    }

    fn ask_to_control_apps(&self) {
        platform::ask_to_control_apps();
    }

    fn asked_to_control_apps(&self) -> bool {
        preferences::read(ASKED).unwrap_or(false)
    }

    fn remember_asking(&self) {
        if let Err(error) = preferences::write(ASKED, &true) {
            log::error!("failed to remember that macOS asked for a permission: {error}");
        }
    }

    fn request_to_control_apps(&self) {
        platform::request_to_control_apps();
    }

    fn asked_to_read_clipboard(&self) -> bool {
        clipboard::access() != clipboard::Access::NotAskedYet
    }

    fn ask_to_read_clipboard(&self) {
        let app = self.0.clone();
        std::thread::spawn(move || {
            clipboard::ask_by_reading();
            let here = Self(app.clone());
            let asked =
                app.run_on_main_thread(move || here.open_settings(Permission::ReadClipboard));
            if let Err(error) = asked {
                log::error!("failed to open System Settings: {error}");
            }
        });
    }

    fn open_settings(&self, permission: Permission) {
        match system::open_address(permission.address()) {
            Ok(()) => log::info!("opened System Settings for {permission:?}"),
            Err(error) => log::error!("failed to open System Settings: {error}"),
        }
    }
}

/// Every permission as it is. On the main thread, as the clipboard has to be
/// asked there.
#[tauri::command]
pub fn read_permissions(app: AppHandle) -> Vec<State> {
    read(&Here(app))
}

/// The user pressed the switch of the permission.
#[tauri::command]
pub fn press_permission(app: AppHandle, permission: Permission) {
    log::info!("the switch of {permission:?} was pressed");
    press(&Here(app), permission);
}

/// Records which permissions Hako has, once as it starts.
pub fn record(app: &AppHandle) {
    let macos = system::version();
    let here = Here(app.clone());
    log::info!(
        "on macOS {}.{}, controlling other apps is allowed: {}",
        macos.major,
        macos.minor,
        here.is_given(Permission::ControlApps)
    );
    if macos >= ADDED_BY_HAND && !platform::tells_all_apps_from_some() {
        log::error!("macOS cannot tell whether Hako may control all apps or some alone");
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Did {
        AskToControl,
        RequestToControl,
        AskToRead,
        Open(Permission),
    }

    struct Fake {
        version: Version,
        given: Vec<Permission>,
        asked_to_control: Cell<bool>,
        asked_to_read: bool,
        did: RefCell<Vec<Did>>,
    }

    impl Fake {
        fn on(major: u64, minor: u64) -> Self {
            Self {
                version: Version::new(major, minor),
                given: Vec::new(),
                asked_to_control: Cell::new(false),
                asked_to_read: false,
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

        fn is_given(&self, permission: Permission) -> bool {
            self.given.contains(&permission)
        }

        fn ask_to_control_apps(&self) {
            self.did(Did::AskToControl);
        }

        fn asked_to_control_apps(&self) -> bool {
            self.asked_to_control.get()
        }

        fn remember_asking(&self) {
            self.asked_to_control.set(true);
        }

        fn request_to_control_apps(&self) {
            self.did(Did::RequestToControl);
        }

        fn asked_to_read_clipboard(&self) -> bool {
            self.asked_to_read
        }

        fn ask_to_read_clipboard(&self) {
            self.did(Did::AskToRead);
        }

        fn open_settings(&self, permission: Permission) {
            self.did(Did::Open(permission));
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
            given: vec![Permission::ReadClipboard],
            ..Fake::on(27, 2)
        };
        assert_eq!(
            serde_json::to_value(read(&mac)).expect("JSON"),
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
            ])
        );
    }

    #[test]
    fn macos_asks_first_and_system_settings_opens_from_the_second_time_on() {
        for (major, minor) in [(26, 7), (27, 2)] {
            let mac = Fake::on(major, minor);
            assert_eq!(mac.press(Permission::ControlApps), [Did::AskToControl]);
            let again = [Did::AskToControl, Did::Open(Permission::ControlApps)];
            assert_eq!(mac.press(Permission::ControlApps), again);
            assert_eq!(mac.press(Permission::ControlApps), again);
        }
    }

    #[test]
    fn system_settings_opens_at_once_where_an_app_is_added_by_hand() {
        for (major, minor) in [(27, 3), (27, 4), (28, 0)] {
            assert_eq!(
                Fake::on(major, minor).press(Permission::ControlApps),
                [Did::RequestToControl, Did::Open(Permission::ControlApps)]
            );
        }
    }

    #[test]
    fn macos_asks_about_the_clipboard_once() {
        let mut mac = Fake::on(27, 2);
        assert_eq!(mac.press(Permission::ReadClipboard), [Did::AskToRead]);
        mac.asked_to_read = true;
        assert_eq!(
            mac.press(Permission::ReadClipboard),
            [Did::Open(Permission::ReadClipboard)]
        );
    }

    #[test]
    fn a_permission_that_is_given_is_taken_back_in_system_settings() {
        for permission in Permission::ALL {
            for (major, minor) in [(26, 7), (27, 2), (27, 3)] {
                let mac = Fake {
                    given: vec![permission],
                    ..Fake::on(major, minor)
                };
                assert_eq!(mac.press(permission), [Did::Open(permission)]);
            }
        }
    }
}
