//! Moves the window the user works in, whichever app it is of, to a half of its
//! display or all over it.

mod actions;
mod moving;
mod platform;
mod target;

use std::cell::RefCell;

use tauri::AppHandle;

use crate::base::launcher;
use crate::base::permissions::{self, Permission};
use crate::support::beep::beep;
pub use actions::{Actions, item};
use moving::{Moved, Mover, Stays};
use platform::Front;
pub use target::Place;

/// What Hako needs for it.
const NEEDED: [Permission; 1] = [Permission::ControlApps];

thread_local! {
    /// Used on the main thread alone.
    static MOVER: RefCell<Mover<Front>> = const { RefCell::new(Mover::new()) };
}

/// The user pressed the hotkey. On the main thread.
pub fn move_by_hotkey(app: &AppHandle, place: Place) {
    move_window(app, place, |_| {});
}

/// Moves the window of the app the user is in, once the launcher is gone. The alert
/// sounds when it cannot be moved, as nothing else says so. `then` hears whether the
/// window is where it was sent, and is dropped when no app got the keyboard.
fn move_window(app: &AppHandle, place: Place, then: impl FnOnce(bool) + Send + 'static) {
    if launcher::is_over_a_window(app) {
        launcher::hide(app);
        if permissions::has_keyboard(app) {
            leave_the_permissions(app);
        } else {
            say(Err(Stays::BehindHako));
        }
        then(false);
        return;
    }
    let handle = app.clone();
    launcher::leave(app, move || {
        // What was known is enough where they are given, as an app that Hako may not
        // control says so. Asked anew each time, one press could pass another.
        if permissions::are_given(&handle, &NEEDED) {
            match send(place) {
                Err(Stays::NotAllowed) => {}
                sent => {
                    then(say(sent));
                    return;
                }
            }
        }
        permissions::once_read(&handle, NEEDED, move |app| {
            if permissions::are_given(app, &NEEDED) {
                then(say(send(place)));
            } else {
                permissions::open(app, &NEEDED);
                then(false);
            }
        });
    });
}

/// The window with the permissions is in front. Once the user gave them it goes, and no
/// window is moved: the one that comes to the front then may be of System Settings, and
/// the user did not see it when they pressed the keys.
fn leave_the_permissions(app: &AppHandle) {
    let needed = permissions::asked_for(app);
    permissions::once_read(app, needed, move |app| {
        if permissions::are_given(app, needed) {
            permissions::close(app);
        } else {
            say(Err(Stays::BehindHako));
        }
    });
}

fn send(place: Place) -> Result<Moved, Stays> {
    let window = Front::find()?;
    MOVER.with_borrow_mut(|mover| mover.send(window, place, &platform::around()))
}

/// Whether the window is where it was sent.
fn say(sent: Result<Moved, Stays>) -> bool {
    match sent {
        Ok(moved) => {
            log::info!("moved a window: {moved:?}");
            true
        }
        Err(why) => {
            log::info!("a window was not moved: {why:?}");
            beep();
            false
        }
    }
}
