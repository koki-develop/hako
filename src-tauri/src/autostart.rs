//! Starting Hako at login. macOS keeps whether it does, and the user can switch
//! it off in System Settings too, so it is asked each time and Hako keeps
//! nothing of its own.

mod platform;

use std::fs;
use std::path::PathBuf;

use tauri::{AppHandle, Manager};

/// The file by which Hako 0.3.0 and earlier had macOS start it at login, under
/// the user's home folder. It stays there when the user switches Hako off in
/// System Settings.
const OLD_FILE: &str = "Library/LaunchAgents/Hako.plist";

/// The argument that file has Hako started with.
const LOGIN_ARG: &str = "--login";

/// Whether macOS starts an app at login.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    On,
    Off,
    /// The app asked for it, and the user has it switched off in System
    /// Settings: only they can switch it on again, there.
    Denied,
}

/// What macOS keeps of starting Hako at login.
trait LoginItems {
    fn status(&self) -> Status;
    fn register(&self) -> Result<(), String>;
    fn unregister(&self) -> Result<(), String>;
    /// Opens the place in System Settings where the user can switch it on.
    fn open_settings(&self);
    /// What macOS says of the file of an older Hako, when it is there.
    fn old_status(&self) -> Option<Status>;
    fn remove_old(&self) -> Result<(), String>;
}

struct Mac {
    old_file: PathBuf,
}

impl Mac {
    fn new(app: &AppHandle) -> Result<Self, String> {
        let home = app
            .path()
            .home_dir()
            .map_err(|error| format!("could not find the home folder: {error}"))?;
        Ok(Self {
            old_file: home.join(OLD_FILE),
        })
    }
}

impl LoginItems for Mac {
    fn status(&self) -> Status {
        platform::status()
    }

    fn register(&self) -> Result<(), String> {
        platform::register()
    }

    fn unregister(&self) -> Result<(), String> {
        platform::unregister()
    }

    fn open_settings(&self) {
        platform::open_settings();
    }

    fn old_status(&self) -> Option<Status> {
        self.old_file
            .exists()
            .then(|| platform::status_of_file(&self.old_file))
    }

    fn remove_old(&self) -> Result<(), String> {
        fs::remove_file(&self.old_file)
            .map_err(|error| format!("could not delete {}: {error}", self.old_file.display()))
    }
}

/// Registers Hako, and gives what macOS says of it then. That alone tells
/// whether it is on: macOS may take the registration and still deny it.
fn register(items: &impl LoginItems) -> Result<Status, String> {
    let registered = items.register();
    match (items.status(), registered) {
        (Status::Off, Err(error)) => Err(error),
        (Status::Off, Ok(())) => Err("macOS did not keep it".to_owned()),
        (status, _) => Ok(status),
    }
}

/// Has macOS no longer start Hako. It refuses when the user has taken Hako off
/// its list already, which is what was asked for.
fn unregister(items: &impl LoginItems) -> Result<Status, String> {
    let unregistered = items.unregister();
    match (items.status(), unregistered) {
        (Status::On, Err(error)) => Err(error),
        (status, _) => Ok(status),
    }
}

fn set(items: &impl LoginItems, on: bool) -> Result<Status, String> {
    let status = if on {
        register(items)?
    } else {
        unregister(items)?
    };
    // Left there when it could not be carried over, it would start Hako
    // whatever the user has just chosen.
    if items.old_status().is_some() {
        items.remove_old()?;
    }
    if on && status == Status::Denied {
        items.open_settings();
    }
    Ok(status)
}

/// Has macOS start Hako in the way of today when an older one had it do so, and
/// says what came of it. Nothing when there is nothing of an older Hako.
fn carry_over(items: &impl LoginItems) -> Result<Option<Status>, String> {
    let Some(old) = items.old_status() else {
        return Ok(None);
    };
    // Switched off in System Settings, it stays off.
    if old != Status::Denied && register(items)? != Status::On {
        // The file goes on starting Hako, and the next start tries again.
        return Err("macOS denies it".to_owned());
    }
    items.remove_old()?;
    Ok(Some(items.status()))
}

/// Whether macOS starts Hako at login.
pub fn is_enabled() -> bool {
    platform::status() == Status::On
}

/// Has macOS start Hako at login, or no longer, and gives what macOS says then.
/// When only the user can switch it on, System Settings opens for them to.
pub fn set_enabled(app: &AppHandle, on: bool) -> Result<Status, String> {
    set(&Mac::new(app)?, on)
}

/// Takes over from a Hako of 0.3.0 or earlier. This Hako may be the one its
/// file started, which goes on running without it.
pub fn start(app: &AppHandle) {
    match Mac::new(app).and_then(|mac| carry_over(&mac)) {
        Ok(None) => {}
        Ok(Some(status)) => {
            log::info!("carried over starting at login from an older Hako: {status:?}");
        }
        Err(error) => {
            log::error!("failed to carry over starting at login from an older Hako: {error}");
        }
    }
}

/// Whether macOS started this Hako at login: it says so as it does, and the
/// file of an older Hako by the arguments. It is only known while Hako starts.
pub fn launched_at_login<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    platform::launched_as_login_item() || has_login_argument(args)
}

fn has_login_argument<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|arg| arg.as_ref() == LOGIN_ARG)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    /// macOS, as far as starting Hako at login goes.
    struct Fake {
        status: Cell<Status>,
        /// What it says once Hako is registered.
        registered: Status,
        /// What registering answers, whatever comes of it.
        answer: Result<(), String>,
        old: Cell<Option<Status>>,
        done: RefCell<Vec<&'static str>>,
    }

    impl Fake {
        fn new(old: Option<Status>, registered: Status) -> Self {
            Self {
                status: Cell::new(Status::Off),
                registered,
                answer: Ok(()),
                old: Cell::new(old),
                done: RefCell::default(),
            }
        }

        fn done(&self) -> Vec<&'static str> {
            self.done.borrow().clone()
        }
    }

    impl LoginItems for Fake {
        fn status(&self) -> Status {
            self.status.get()
        }

        fn register(&self) -> Result<(), String> {
            self.done.borrow_mut().push("register");
            self.status.set(self.registered);
            self.answer.clone()
        }

        fn unregister(&self) -> Result<(), String> {
            self.done.borrow_mut().push("unregister");
            if self.status.replace(Status::Off) == Status::Off {
                return Err("not permitted".to_owned());
            }
            Ok(())
        }

        fn open_settings(&self) {
            self.done.borrow_mut().push("open settings");
        }

        fn old_status(&self) -> Option<Status> {
            self.old.get()
        }

        fn remove_old(&self) -> Result<(), String> {
            self.done.borrow_mut().push("remove old");
            self.old.set(None);
            Ok(())
        }
    }

    #[test]
    fn carries_over_what_was_on_before_the_old_file_goes() {
        let items = Fake::new(Some(Status::On), Status::On);
        assert_eq!(carry_over(&items), Ok(Some(Status::On)));
        assert_eq!(items.done(), ["register", "remove old"]);
    }

    #[test]
    fn leaves_off_what_was_switched_off_in_system_settings() {
        let items = Fake::new(Some(Status::Denied), Status::On);
        assert_eq!(carry_over(&items), Ok(Some(Status::Off)));
        assert_eq!(items.done(), ["remove old"]);
    }

    #[test]
    fn carries_over_nothing_without_an_older_hako() {
        let items = Fake::new(None, Status::On);
        assert_eq!(carry_over(&items), Ok(None));
        assert!(items.done().is_empty());
    }

    #[test]
    fn keeps_the_old_file_while_macos_does_not_start_hako_without_it() {
        for registered in [Status::Off, Status::Denied] {
            let items = Fake::new(Some(Status::On), registered);
            assert!(carry_over(&items).is_err());
            assert_eq!(items.done(), ["register"]);
        }
    }

    #[test]
    fn turns_on() {
        let items = Fake::new(None, Status::On);
        assert_eq!(set(&items, true), Ok(Status::On));
        assert_eq!(items.done(), ["register"]);
    }

    #[test]
    fn opens_system_settings_when_only_the_user_can_turn_it_on() {
        // macOS 27 takes the registration, and the documentation has it fail.
        for answer in [Ok(()), Err("not permitted".to_owned())] {
            let items = Fake {
                answer,
                ..Fake::new(None, Status::Denied)
            };
            assert_eq!(set(&items, true), Ok(Status::Denied));
            assert_eq!(items.done(), ["register", "open settings"]);
        }
    }

    #[test]
    fn says_why_it_could_not_be_turned_on() {
        let items = Fake {
            answer: Err("no room".to_owned()),
            ..Fake::new(None, Status::Off)
        };
        assert_eq!(set(&items, true), Err("no room".to_owned()));
        assert_eq!(items.done(), ["register"]);
    }

    #[test]
    fn turns_off() {
        let items = Fake::new(None, Status::On);
        items.status.set(Status::On);
        assert_eq!(set(&items, false), Ok(Status::Off));
        assert_eq!(items.done(), ["unregister"]);
    }

    #[test]
    fn turns_off_what_was_taken_off_the_list_already() {
        let items = Fake::new(None, Status::On);
        assert_eq!(set(&items, false), Ok(Status::Off));
    }

    #[test]
    fn a_choice_does_away_with_an_old_file_that_was_not_carried_over() {
        for on in [true, false] {
            let items = Fake::new(Some(Status::On), Status::On);
            set(&items, on).expect("changed");
            assert_eq!(items.old.get(), None);
        }
    }

    #[test]
    fn has_the_argument_of_an_old_file_among_others() {
        assert!(has_login_argument(["hako", "--verbose", "--login"]));
        assert!(!has_login_argument(["hako"]));
        assert!(!has_login_argument(["hako", "--login-later"]));
    }
}
