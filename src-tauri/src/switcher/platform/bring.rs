//! Bringing one window to the front, with the keyboard. What is public does so for
//! no window on another desktop, and since macOS 14 only as a wish.

use std::thread::sleep;
use std::time::{Duration, Instant};

use objc2_application_services::AXUIElement;

use super::private::{Functions, functions};
use super::{ax, front_to_back};
use crate::switcher::order::{App, Id};
use crate::switcher::windows::Window;

/// How long an app has to say that it uses the window, once it is in front. It took
/// up to 24 ms on the Macs of CI.
const TAKES: Duration = Duration::from_millis(600);
const LOOKS_EVERY: Duration = Duration::from_millis(5);

/// How long after a switch another app can still be over the window, which macOS 26
/// now and then leaves so.
const SETTLES: Duration = Duration::from_millis(100);

/// Brings the window to the front. Off the main thread, as its app is asked. `goes_on`
/// says whether the user still wants it: after the next switch, the rest of this one
/// would undo that. `from` is the app that was in front.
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

    // An app lists those in the Dock wherever they were, and none on a desktop that
    // does not show.
    let mut element = (!elsewhere)
        .then(|| ax::listed_window(functions, &app, window.id))
        .flatten();
    if window.in_the_dock {
        let element = element.as_ref().ok_or("its app does not list it")?;
        if !ax::take_out_of_the_dock(element) {
            return Err("it stays in the Dock");
        }
    }
    if !goes_on() {
        return Ok(());
    }

    functions.set_front(serial, window.id);
    functions.give_keyboard(serial, window.id);
    if element.is_none() {
        element = once_used(functions, &app, window.id, &goes_on);
    }
    if !goes_on() {
        return Ok(());
    }
    // Without this, a window on another desktop has the keyboard but its desktop does
    // not show.
    let element = element.ok_or("its app does not say that it uses it")?;
    if !ax::raise(&element) {
        return Err("its app does not put it over its others");
    }
    if !elsewhere {
        raise_again_when_covered(window.id, &element, goes_on);
    } else if let Some(from) = from.filter(|from| *from != window.app)
        && let Some(from) = functions.serial_of(from)
    {
        // The desktop left behind would remember the app the user goes to, and have
        // its windows in front when they come back.
        functions.set_front_of_desktop(desktop, from);
    }
    Ok(())
}

/// The window as its app has it, once the app uses it.
fn once_used(
    functions: &Functions,
    app: &AXUIElement,
    window: Id,
    goes_on: impl Fn() -> bool,
) -> Option<ax::Element> {
    let asked = Instant::now();
    while goes_on() && asked.elapsed() < TAKES {
        if let Some((used, element)) = ax::focused_window(functions, app)
            && used == window
        {
            return Some(element);
        }
        sleep(LOOKS_EVERY);
    }
    None
}

fn raise_again_when_covered(window: Id, element: &AXUIElement, goes_on: impl Fn() -> bool) {
    sleep(SETTLES);
    let in_front = front_to_back().first().map(|(id, _)| *id);
    if goes_on() && in_front != Some(window) {
        ax::raise(element);
    }
}
