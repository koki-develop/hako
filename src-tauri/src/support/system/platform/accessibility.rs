//! What an app says of its windows through accessibility. The app answers itself, and
//! holds up the thread that asks for as long as it has for that. What an answer that did
//! not come means is for the one who asks.

use std::ptr::NonNull;

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFRetained, CFString, CFType};

/// The window of an app that has the keyboard, or would have it.
pub const FOCUSED_WINDOW: &str = "AXFocusedWindow";

const ROLE: &str = "AXRole";
/// The role of a window. A sheet has another, and so has the desktop, which the Finder
/// gives as its window when it has no other.
const WINDOW: &str = "AXWindow";

pub type Element = CFRetained<AXUIElement>;

/// The app, which has `wait` seconds for each answer.
pub fn app(process: i32, wait: f32) -> Element {
    // SAFETY: it takes the number of a process, and one that is gone gives an element
    // that answers nothing.
    in_time(unsafe { AXUIElement::new_application(process) }, wait)
}

/// The same element, whose app has `wait` seconds for each answer. macOS keeps it for this
/// element alone: set for the whole of macOS, it would be the limit of all that Hako ever
/// asks.
pub fn in_time(element: Element, wait: f32) -> Element {
    // SAFETY: the time is not negative.
    unsafe { element.set_messaging_timeout(wait) };
    element
}

/// What the attribute is, or nothing when it has no value.
pub fn value(
    element: &AXUIElement,
    attribute: &'static str,
) -> Result<Option<CFRetained<CFType>>, AXError> {
    let mut found: *const CFType = std::ptr::null();
    // SAFETY: it writes to where the pointer says what is to be let go of, or nothing
    // when it fails.
    let status = unsafe {
        element.copy_attribute_value(
            &CFString::from_static_str(attribute),
            NonNull::from(&mut found),
        )
    };
    succeeded(status)?;
    // SAFETY: as above.
    Ok(NonNull::new(found.cast_mut()).map(|found| unsafe { CFRetained::from_raw(found) }))
}

/// What the attribute is for something, such as where a range of a text is.
#[cfg(feature = "claude-code")]
pub fn value_for(
    element: &AXUIElement,
    attribute: &'static str,
    what: &CFType,
) -> Result<Option<CFRetained<CFType>>, AXError> {
    let mut found: *const CFType = std::ptr::null();
    // SAFETY: as in `value`, and an app refuses what is of a type it does not take.
    let status = unsafe {
        element.copy_parameterized_attribute_value(
            &CFString::from_static_str(attribute),
            what,
            NonNull::from(&mut found),
        )
    };
    succeeded(status)?;
    // SAFETY: as above.
    Ok(NonNull::new(found.cast_mut()).map(|found| unsafe { CFRetained::from_raw(found) }))
}

/// Gives the attribute the value, which is of the type it has.
pub fn write(
    element: &AXUIElement,
    attribute: &'static str,
    value: &CFType,
) -> Result<(), AXError> {
    // SAFETY: each caller gives a value of the type the attribute has.
    succeeded(unsafe { element.set_attribute_value(&CFString::from_static_str(attribute), value) })
}

/// Whether the attribute can be set.
#[cfg(feature = "claude-code")]
pub fn can_be_written(element: &AXUIElement, attribute: &'static str) -> bool {
    let mut can_be = 0;
    // SAFETY: it writes to where the pointer says.
    let status = unsafe {
        element.is_attribute_settable(
            &CFString::from_static_str(attribute),
            NonNull::from(&mut can_be),
        )
    };
    succeeded(status).is_ok() && can_be != 0
}

/// Whether it is a window, and not something in one or a sheet over it.
pub fn is_a_window(element: &AXUIElement) -> Result<bool, AXError> {
    Ok(value(element, ROLE)?
        .and_then(|role| role.downcast::<CFString>().ok())
        .is_some_and(|role| *role == *CFString::from_static_str(WINDOW)))
}

pub fn succeeded(status: AXError) -> Result<(), AXError> {
    if status == AXError::Success {
        Ok(())
    } else {
        Err(status)
    }
}
