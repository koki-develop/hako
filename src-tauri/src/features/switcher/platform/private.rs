//! The functions of macOS that are not public, or are but in no header any more.
//! AltTab, DockDoor and yabai use the same ones. They are looked up as Hako runs,
//! as naming one that macOS does not have would stop Hako from starting.

use std::ffi::{CStr, c_void};
use std::sync::OnceLock;

use objc2_application_services::AXUIElement;
use objc2_core_foundation::{
    CFArray, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGMouseButton};

use crate::features::switcher::order::{App, Id};
use crate::support::system::{self, Version};

/// The first macOS the switcher was tried on.
const FROM: Version = Version::new(26, 0);

/// How macOS names a process here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Serial {
    high: u32,
    low: u32,
}

macro_rules! functions {
    ($($(#[$doc:meta])* $name:ident = $symbol:literal: $type:ty;)*) => {
        /// All of them, as one without the others is of no use.
        pub struct Functions {
            $($(#[$doc])* $name: $type,)*
        }

        fn look_up() -> Result<Functions, &'static CStr> {
            // SAFETY: loading a framework of macOS that AppKit has loaded already
            // runs nothing new, and the name ends with a zero.
            unsafe { libc::dlopen(SKYLIGHT.as_ptr(), libc::RTLD_NOW) };
            Ok(Functions {
                $($name: {
                    // SAFETY: the name ends with a zero.
                    let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, $symbol.as_ptr()) };
                    if found.is_null() {
                        return Err($symbol);
                    }
                    // SAFETY: it is the address of a function, and the type is the
                    // one AltTab and yabai call it with.
                    unsafe { std::mem::transmute::<*mut c_void, $type>(found) }
                },)*
            })
        }
    };
}

const SKYLIGHT: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";

/// What a function that copies gives, which is to be let go of.
type Copied = *mut CFType;

functions! {
    connection = c"SLSMainConnectionID": extern "C-unwind" fn() -> u32;
    active_desktop = c"SLSGetActiveSpace": extern "C-unwind" fn(u32) -> u64;
    desktops_of = c"SLSCopySpacesForWindows": unsafe extern "C-unwind" fn(u32, i32, &CFArray) -> Copied;
    displays = c"SLSCopyManagedDisplaySpaces": unsafe extern "C-unwind" fn(u32) -> Copied;
    query = c"SLSWindowQueryWindows": unsafe extern "C-unwind" fn(u32, &CFArray, i32) -> Copied;
    results = c"SLSWindowQueryResultCopyWindows": unsafe extern "C-unwind" fn(&CFType) -> Copied;
    advance = c"SLSWindowIteratorAdvance": unsafe extern "C-unwind" fn(&CFType) -> bool;
    window_id = c"SLSWindowIteratorGetWindowID": unsafe extern "C-unwind" fn(&CFType) -> Id;
    parent = c"SLSWindowIteratorGetParentID": unsafe extern "C-unwind" fn(&CFType) -> Id;
    tags = c"SLSWindowIteratorGetTags": unsafe extern "C-unwind" fn(&CFType) -> u64;
    attributes = c"SLSWindowIteratorGetAttributes": unsafe extern "C-unwind" fn(&CFType) -> u64;
    serial_of = c"GetProcessForPID": unsafe extern "C-unwind" fn(App, *mut Serial) -> i32;
    set_front = c"_SLPSSetFrontProcessWithOptions": unsafe extern "C-unwind" fn(*const Serial, Id, u32) -> i32;
    post = c"SLPSPostEventRecordTo": unsafe extern "C-unwind" fn(*const Serial, *const u8) -> i32;
    set_front_of_desktop = c"SLSSpaceSetFrontPSN": unsafe extern "C-unwind" fn(u32, u64, Serial) -> i32;
    window_of = c"_AXUIElementGetWindow": unsafe extern "C-unwind" fn(&AXUIElement, *mut Id) -> i32;
    element_of = c"_AXUIElementCreateWithRemoteToken": unsafe extern "C-unwind" fn(&CFData) -> Copied;
}

/// Whether this macOS has all the switcher needs.
pub fn is_there() -> bool {
    functions().is_some()
}

pub fn functions() -> Option<&'static Functions> {
    static FUNCTIONS: OnceLock<Option<Functions>> = OnceLock::new();
    FUNCTIONS
        .get_or_init(|| {
            if system::version() < FROM {
                return None;
            }
            look_up()
                .inspect_err(|missing| {
                    log::error!(
                        "macOS has no {} for the switcher",
                        missing.to_string_lossy()
                    );
                })
                .ok()
        })
        .as_ref()
}

/// What the window server says of a window.
pub struct Fact {
    pub id: Id,
    pub parent: Id,
    pub tags: u64,
    pub attributes: u64,
}

impl Functions {
    pub fn active_desktop(&self) -> u64 {
        (self.active_desktop)((self.connection)())
    }

    /// `windows` are numbers of windows.
    pub fn facts(&self, windows: &CFArray) -> Vec<Fact> {
        let mut facts = Vec::new();
        let count = i32::try_from(windows.count()).unwrap_or(i32::MAX);
        // SAFETY: it takes an array of numbers and how many there are, and gives
        // what is to be let go of, as `Copied` says.
        let asked = unsafe { owned((self.query)((self.connection)(), windows, count)) };
        // SAFETY: it takes what the query gave.
        let found = asked.and_then(|asked| unsafe { owned((self.results)(&asked)) });
        let Some(found) = found else {
            return facts;
        };
        // SAFETY: these take what the function before gave, and read the window it
        // has come to.
        unsafe {
            while (self.advance)(&found) {
                facts.push(Fact {
                    id: (self.window_id)(&found),
                    parent: (self.parent)(&found),
                    tags: (self.tags)(&found),
                    attributes: (self.attributes)(&found),
                });
            }
        }
        facts
    }

    /// The numbers of the desktops a window is on. `window` holds its number alone.
    pub fn desktops_of(&self, window: &CFArray) -> Option<CFRetained<CFArray>> {
        /// Those that show and those that do not, of whichever kind.
        const ALL: i32 = 7;
        // SAFETY: it takes an array of numbers and gives another.
        unsafe { owned((self.desktops_of)((self.connection)(), ALL, window)) }?
            .downcast()
            .ok()
    }

    /// Whether both desktops are of the same display, so that showing one hides the other.
    pub fn share_a_display(&self, one: u64, other: u64) -> bool {
        type Named = CFDictionary<CFString, CFType>;
        // SAFETY: it takes the number of the connection alone, and gives an array with a
        // dictionary for each display.
        let displays = unsafe { owned((self.displays)((self.connection)())) }
            .and_then(|displays| displays.downcast::<CFArray>().ok());
        let Some(displays) = displays else {
            return false;
        };
        // SAFETY: the keys of the dictionaries are strings, and under this one is an array
        // of dictionaries like them, one for each desktop.
        let displays = unsafe { displays.cast_unchecked::<Named>() };
        displays.iter().any(|display| {
            let desktops = display.get(&CFString::from_static_str("Spaces"));
            let Some(desktops) = desktops.and_then(|all| all.downcast::<CFArray>().ok()) else {
                return false;
            };
            // SAFETY: as above.
            let desktops = unsafe { desktops.cast_unchecked::<Named>() };
            let has = |wanted: u64| {
                desktops.iter().any(|desktop| {
                    desktop
                        .get(&CFString::from_static_str("id64"))
                        .and_then(|id| id.downcast_ref::<CFNumber>()?.as_i64())
                        .is_some_and(|id| u64::try_from(id) == Ok(wanted))
                })
            };
            has(one) && has(other)
        })
    }

    pub fn window_of(&self, element: &AXUIElement) -> Option<Id> {
        let mut id = 0;
        // SAFETY: it writes one number to where the pointer says.
        let status = unsafe { (self.window_of)(element, &mut id) };
        (status == 0 && id != 0).then_some(id)
    }

    /// What the app numbered so of all it shows, windows and what is in them, whether it has
    /// that or not. It is not asked.
    pub fn element_of(&self, app: App, number: u64) -> Option<CFRetained<AXUIElement>> {
        let mut token = [0; 20];
        token[..4].copy_from_slice(&app.to_ne_bytes());
        token[8..12].copy_from_slice(&0x636f_636f_u32.to_ne_bytes());
        token[12..].copy_from_slice(&number.to_ne_bytes());
        // SAFETY: it reads those bytes, and gives an element or nothing.
        unsafe { owned((self.element_of)(&CFData::from_bytes(&token))) }?
            .downcast()
            .ok()
    }

    pub fn serial_of(&self, app: App) -> Option<Serial> {
        let mut serial = Serial::default();
        // SAFETY: it writes the two numbers of a process to where the pointer says.
        let status = unsafe { (self.serial_of)(app, &mut serial) };
        (status == 0).then_some(serial)
    }

    /// Brings the app to the front, with this one of its windows.
    pub fn set_front(&self, app: Serial, window: Id) {
        /// As the user does it: macOS does not let an app do so by itself.
        const BY_THE_USER: u32 = 0x200;
        // SAFETY: it reads the two numbers of a process.
        unsafe { (self.set_front)(&app, window, BY_THE_USER) };
    }

    /// Gives the window the keyboard: tells its app of a click far outside of it,
    /// which clicks nothing.
    pub fn give_keyboard(&self, app: Serial, window: Id) {
        const PRESSED: u8 = 1;
        const LET_GO: u8 = 2;
        let state = CGEventSourceStateID::CombinedSessionState;
        let drags = CGEventSource::button_state(state, CGMouseButton::Left);
        for kind in [PRESSED, LET_GO] {
            let record = click(window, kind, drags);
            // SAFETY: it reads as many bytes as the record says at its start.
            unsafe { (self.post)(&app, record.as_ptr()) };
        }
    }

    /// Has a desktop that does not show remember which app is in front there.
    pub fn set_front_of_desktop(&self, desktop: u64, app: Serial) {
        // SAFETY: all it takes is numbers.
        unsafe { (self.set_front_of_desktop)((self.connection)(), desktop, app) };
    }
}

/// An event as the window server passes it on. What is where in it was read from
/// AltTab's source.
///
/// `drags` is whether the left button of the mouse is down. An app ends the drag of a file at
/// a click that says it is not.
fn click(window: Id, kind: u8, drags: bool) -> [u8; 0x100] {
    const FAR_OUTSIDE: f64 = 300_000.0;
    let mut record = [0; 0x100];
    // How long it is.
    record[0x04] = 0xf8;
    record[0x08] = kind;
    record[0x3a] = 0x10;
    record[0xc4] = drags.into();
    for at in [0x10, 0x18, 0x20, 0x28] {
        record[at..at + 8].copy_from_slice(&FAR_OUTSIDE.to_ne_bytes());
    }
    record[0x3c..0x40].copy_from_slice(&window.to_ne_bytes());
    record
}

/// # Safety
///
/// It came from a function that hands over what it gives.
unsafe fn owned(copied: Copied) -> Option<CFRetained<CFType>> {
    // SAFETY: as the caller says.
    std::ptr::NonNull::new(copied).map(|copied| unsafe { CFRetained::from_raw(copied) })
}
