//! Bringing one window to the front, with the keyboard. What is public does so for
//! no window on another desktop, and since macOS 14 only as a wish.

use std::thread::sleep;
use std::time::{Duration, Instant};

use objc2_application_services::AXUIElement;

use super::ax::{self, Focused};
use super::front_to_back;
use super::private::{Functions, functions};
use crate::features::switcher::order::{App, Id};
use crate::features::switcher::windows::Window;

/// How long an app that answers has to say that it uses the window, once it is in
/// front. It took up to 24 ms on the Macs of CI. One that uses another instead, as
/// when it asks something there, goes on doing so.
const TAKES: Duration = Duration::from_millis(600);
const LOOKS_EVERY: Duration = Duration::from_millis(5);

/// How long after a switch another app can still be over the window, which macOS 26
/// now and then leaves so.
const SETTLES: Duration = Duration::from_millis(100);

/// Brings the window to the front, and says why the user cannot type in it when they
/// cannot. Off the main thread, as its app is asked. `goes_on` says whether the user
/// still wants it: after the next switch, the rest of this one would undo that. `from`
/// is the app that was in front.
pub fn bring(
    window: &Window,
    from: Option<App>,
    goes_on: impl Fn() -> bool,
) -> Result<(), &'static str> {
    let functions = functions().ok_or("this macOS has no way to do so")?;
    let app = ax::app(window.app);
    let serial = functions
        .serial_of(window.app)
        .ok_or("its app is no longer running")?;
    // On a second display, a desktop shows that is not the active one.
    let shows = front_to_back().iter().any(|(id, _)| *id == window.id);
    let desktop = functions.active_desktop();
    let elsewhere = !window.in_the_dock && !shows && !window.desktops.contains(&desktop);

    if window.in_the_dock {
        // An app lists those in the Dock wherever they were.
        let element =
            ax::listed_window(functions, &app, window.id).ok_or("its app does not list it")?;
        if !ax::take_out_of_the_dock(&element) {
            return Err("it stays in the Dock");
        }
        if !goes_on() {
            return Err(NO_LONGER_WANTED);
        }
    }
    // An app in front already goes on using the window it uses, until the other is raised.
    let own = if elsewhere && from == Some(window.app) {
        let element = ax::window_anywhere(functions, window.app, window.id, &goes_on);
        if !goes_on() {
            return Err(NO_LONGER_WANTED);
        }
        Some(element.ok_or("its app does not have it")?)
    } else {
        None
    };
    functions.set_front(serial, window.id);
    functions.give_keyboard(serial, window.id);
    let used = if let Some(element) = own {
        ax::raise(&element);
        once_used(functions, &app, window.id, &goes_on).map(|_| ())
    } else if elsewhere {
        // Without raising it, it has the keyboard but its desktop does not show.
        once_used(functions, &app, window.id, &goes_on)
            .or_else(|why| {
                // As when a dialog in it has the keyboard.
                goes_on()
                    .then(|| ax::window_anywhere(functions, window.app, window.id, &goes_on))
                    .flatten()
                    .ok_or(why)
            })
            .and_then(|element| {
                ax::raise(&element)
                    .then_some(())
                    .ok_or("its app does not raise it")
            })
    } else {
        let listed = ax::listed_window(functions, &app, window.id);
        if let Some(element) = &listed {
            ax::raise(element);
        }
        once_used(functions, &app, window.id, &goes_on).map(|element| {
            raise_again_when_covered(window.id, &element, &goes_on);
        })
    };
    if elsewhere
        && let Some(from) = from.filter(|from| *from != window.app)
        && let Some(from) = functions.serial_of(from)
        && window
            .desktops
            .iter()
            .any(|to| functions.share_a_display(desktop, *to))
    {
        // The desktop left behind would remember the app the user goes to, and have
        // its windows in front when they come back.
        functions.set_front_of_desktop(desktop, from);
    }
    used
}

const NO_LONGER_WANTED: &str = "the user went on to another";

/// The window as its app has it, once the app uses it.
fn once_used(
    functions: &Functions,
    app: &AXUIElement,
    window: Id,
    goes_on: impl Fn() -> bool,
) -> Result<ax::Element, &'static str> {
    let mut answers_since = None;
    while goes_on() {
        match ax::focused_window(functions, app) {
            Focused::Window(used, element) if used == window => return Ok(element),
            // Its window has the keyboard already, so there is no going back.
            Focused::NoAnswer => {}
            _ if answers_since.get_or_insert_with(Instant::now).elapsed() > TAKES => {
                return Err("its app uses another of its windows");
            }
            _ => {}
        }
        sleep(LOOKS_EVERY);
    }
    Err(NO_LONGER_WANTED)
}

fn raise_again_when_covered(window: Id, element: &AXUIElement, goes_on: impl Fn() -> bool) {
    sleep(SETTLES);
    let in_front = front_to_back().first().map(|(id, _)| *id);
    if goes_on() && in_front != Some(window) {
        ax::raise(element);
    }
}
