//! What an app says of its windows through accessibility. It answers itself, so
//! nothing here is called on the main thread: an app that hangs holds up the one
//! who asks for as long as [`WAIT`].

use std::ptr::NonNull;

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, kCFBooleanFalse};

use super::private::Functions;
use crate::switcher::order::{App, Id};

/// How long an app has to answer, in seconds. macOS keeps it for each element.
const WAIT: f32 = 1.0;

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
