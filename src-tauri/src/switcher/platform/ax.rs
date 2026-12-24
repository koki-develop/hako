//! What an app says of its windows through accessibility. It answers itself, so
//! nothing here is called on the main thread: an app that hangs holds up the one
//! who asks for as long as [`WAIT`].

use std::ptr::NonNull;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFRetained, CFString, CFType, Type, kCFBooleanFalse,
};

use super::private::Functions;
use crate::switcher::order::{App, Id};

/// How long an app has to answer, in seconds. macOS keeps it for each element.
const WAIT: f32 = 1.0;

/// How long to look for a window on another desktop.
const LOOKS_FOR: Duration = Duration::from_secs(1);

const ROLE: &str = "AXRole";
const A_WINDOW: &str = "AXWindow";
const FOCUSED_WINDOW: &str = "AXFocusedWindow";
const WINDOWS: &str = "AXWindows";
const IN_THE_DOCK: &str = "AXMinimized";
const RAISE: &str = "AXRaise";

pub type Element = CFRetained<AXUIElement>;

pub fn app(app: App) -> Element {
    // SAFETY: it takes the number of a process, and one that is gone gives an
    // element that answers nothing.
    in_time(unsafe { AXUIElement::new_application(app) })
}

fn in_time(element: Element) -> Element {
    // SAFETY: the time is not negative.
    unsafe { element.set_messaging_timeout(WAIT) };
    element
}

/// What an app said when asked for its window.
pub enum Focused {
    Window(Id, Element),
    /// It has none, or does not tell.
    Nothing,
    /// It is busy, hangs or is starting.
    NoAnswer,
}

/// The window of the app that has the keyboard, or would have it. An app says so of
/// a window on another desktop too, which it does not list.
pub fn focused_window(functions: &Functions, app: &AXUIElement) -> Focused {
    let window = match value(app, FOCUSED_WINDOW) {
        Ok(window) => window.downcast::<AXUIElement>().ok(),
        Err(AXError::CannotComplete) => return Focused::NoAnswer,
        Err(_) => None,
    };
    match window.and_then(|window| Some((functions.window_of(&window)?, window))) {
        Some((id, window)) => Focused::Window(id, in_time(window)),
        None => Focused::Nothing,
    }
}

/// The window among those the app lists: the ones on the desktop that shows, and all
/// those in the Dock.
pub fn listed_window(functions: &Functions, app: &AXUIElement, id: Id) -> Option<Element> {
    let windows = value(app, WINDOWS).ok()?.downcast::<CFArray>().ok()?;
    // SAFETY: this attribute is an array of elements.
    let windows = unsafe { windows.cast_unchecked::<AXUIElement>() };
    windows
        .iter()
        .find(|window| functions.window_of(window) == Some(id))
        .map(in_time)
}

/// The windows apps have told of, with their apps. An app that has long been running has its
/// windows under numbers too high to find again.
static TOLD: Mutex<Vec<Told>> = Mutex::new(Vec::new());

struct Told {
    id: Id,
    app: App,
    window: Element,
}

// SAFETY: an element says which window it is of and never changes, and accessibility can be
// asked on any thread.
unsafe impl Send for Told {}

fn told() -> MutexGuard<'static, Vec<Told>> {
    TOLD.lock().expect("the windows are never poisoned")
}

pub fn remember(id: Id, app: App, window: &AXUIElement) {
    let mut told = told();
    told.retain(|other| other.id != id);
    let window = in_time(window.retain());
    told.push(Told { id, app, window });
}

/// Forgets the windows of an app that is gone.
pub fn forget(app: App) {
    told().retain(|told| told.app != app);
}

/// The window, also on a desktop that does not show. An app does not list it then. Unless the
/// app told of it before, macOS has no way to ask for it but by the number the app has for it,
/// which only trying one after the other finds. AltTab does the same.
pub fn window_anywhere(
    functions: &Functions,
    app: App,
    id: Id,
    goes_on: impl Fn() -> bool,
) -> Option<Element> {
    let before = told()
        .iter()
        .find(|told| told.id == id)
        .map(|told| told.window.clone());
    // macOS can have given its number to another window.
    if let Some(window) = before.filter(|window| functions.window_of(window) == Some(id)) {
        return Some(window);
    }
    let until = Instant::now() + LOOKS_FOR;
    (0..)
        .take_while(|_| goes_on() && Instant::now() < until)
        .filter_map(|number| functions.element_of(app, number))
        .map(in_time)
        // What is in a window is said to be of that window too.
        .find(|element| functions.window_of(element) == Some(id) && is_a_window(element))
}

fn is_a_window(element: &AXUIElement) -> bool {
    let role = value(element, ROLE).ok();
    role.and_then(|role| role.downcast::<CFString>().ok())
        .is_some_and(|role| *role == *CFString::from_static_str(A_WINDOW))
}

/// Takes the window out of the Dock, and says whether the app did so.
pub fn take_out_of_the_dock(window: &AXUIElement) -> bool {
    // SAFETY: the constant is there as long as Core Foundation is, and this
    // attribute takes a boolean.
    unsafe {
        let no: Option<&CFBoolean> = kCFBooleanFalse;
        no.is_some_and(|no| {
            window.set_attribute_value(&CFString::from_static_str(IN_THE_DOCK), no)
                == AXError::Success
        })
    }
}

/// Puts the window over the others of its app, and shows its desktop.
pub fn raise(window: &AXUIElement) -> bool {
    // SAFETY: it takes the name of an action.
    unsafe { window.perform_action(&CFString::from_static_str(RAISE)) == AXError::Success }
}

fn value(element: &AXUIElement, attribute: &'static str) -> Result<CFRetained<CFType>, AXError> {
    let mut found: *const CFType = std::ptr::null();
    // SAFETY: it writes to where the pointer says what is to be let go of, or
    // nothing when it fails.
    let status = unsafe {
        element.copy_attribute_value(
            &CFString::from_static_str(attribute),
            NonNull::from(&mut found),
        )
    };
    NonNull::new(found.cast_mut())
        .filter(|_| status == AXError::Success)
        // SAFETY: as above.
        .map(|found| unsafe { CFRetained::from_raw(found) })
        .ok_or(status)
}
