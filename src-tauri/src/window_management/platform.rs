//! What only macOS can do for moving a window: find the one the user works in, read
//! and change it through accessibility, and tell how much of each display it can take.
//!
//! All of it is on the main thread, as in Rectangle: Apple is said to allow
//! accessibility there alone (<https://developer.apple.com/forums/thread/94878>). The
//! app answers itself, and holds Hako up as long as it takes, so it has a second.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSRunningApplication, NSScreen, NSWorkspace};
    use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
    use objc2_core_foundation::{
        CFBoolean, CFPreferencesCopyAppValue, CFPreferencesGetAppBooleanValue, CFRetained,
        CFString, CFType, CGPoint, CGRect, CGSize,
    };

    use crate::placement::{Frame, Point};
    use crate::window_management::moving::{Around, Stays, Window};
    use crate::window_management::target::{Screen, Side};

    /// How long an app has for each answer, in seconds. macOS keeps it for each element.
    const WAIT: f32 = 1.0;

    const FOCUSED_WINDOW: &str = "AXFocusedWindow";
    const FULL_SCREEN: &str = "AXFullScreen";
    const POSITION: &str = "AXPosition";
    const ROLE: &str = "AXRole";
    const SIZE: &str = "AXSize";
    /// What assistive technology turns on for an app to say more of itself.
    const TALKATIVE: &str = "AXEnhancedUserInterface";

    /// The role of a window. A sheet has another, and so has the desktop, which the
    /// Finder gives as its window when it has no other.
    const WINDOW: &str = "AXWindow";

    /// The window the user works in, of the app in front.
    pub struct Front {
        app: Element,
        window: Element,
    }

    impl Front {
        pub fn find() -> Result<Self, Stays> {
            let app = NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                // Hako cannot reach its own windows this way.
                .filter(|app| *app != NSRunningApplication::currentApplication())
                .ok_or(Stays::NoWindow)?;
            // SAFETY: it takes the number of a process, and one that is gone gives an
            // element that answers nothing.
            let app =
                Element::new(unsafe { AXUIElement::new_application(app.processIdentifier()) });
            let window = app
                .read(FOCUSED_WINDOW)?
                .and_then(|window| window.downcast::<AXUIElement>().ok())
                .ok_or(Stays::NoWindow)?;
            Ok(Self {
                app,
                window: Element::new(window),
            })
        }
    }

    impl PartialEq for Front {
        fn eq(&self, other: &Self) -> bool {
            self.window.0 == other.window.0
        }
    }

    impl Window for Front {
        fn is_a_window(&self) -> Result<bool, Stays> {
            let role = self.window.read(ROLE)?;
            Ok(role
                .and_then(|role| role.downcast::<CFString>().ok())
                .is_some_and(|role| role.to_string() == WINDOW))
        }

        fn is_full_screen(&self) -> Result<bool, Stays> {
            self.window.is_on(FULL_SCREEN)
        }

        fn can_move(&self) -> Result<bool, Stays> {
            self.window.can_write(POSITION)
        }

        fn can_change_size(&self) -> Result<bool, Stays> {
            self.window.can_write(SIZE)
        }

        fn frame(&self) -> Result<Frame, Stays> {
            let mut at = CGPoint::default();
            let mut size = CGSize::default();
            self.window.read_into(
                POSITION,
                AXValueType::CGPoint,
                NonNull::from(&mut at).cast(),
            )?;
            self.window
                .read_into(SIZE, AXValueType::CGSize, NonNull::from(&mut size).cast())?;
            Ok(Frame {
                x: at.x,
                y: at.y,
                width: size.width,
                height: size.height,
            })
        }

        fn move_to(&self, corner: Point) -> Result<(), Stays> {
            let mut at = CGPoint::new(corner.x, corner.y);
            let to = NonNull::from(&mut at).cast();
            self.window.write_from(POSITION, AXValueType::CGPoint, to)
        }

        fn resize(&self, width: f64, height: f64) -> Result<(), Stays> {
            let mut size = CGSize::new(width, height);
            let to = NonNull::from(&mut size).cast();
            match self.window.write_from(SIZE, AXValueType::CGSize, to) {
                Err(Stays::Refused) => Ok(()),
                resized => resized,
            }
        }

        fn is_talkative(&self) -> Result<bool, Stays> {
            self.app.is_on(TALKATIVE)
        }

        fn make_talkative(&self, on: bool) -> Result<(), Stays> {
            self.app.write(TALKATIVE, CFBoolean::new(on))
        }
    }

    /// Something of another app that accessibility tells of.
    struct Element(CFRetained<AXUIElement>);

    impl Element {
        fn new(element: CFRetained<AXUIElement>) -> Self {
            // Of this element alone: set for the whole of macOS, it would be the limit
            // of all that Hako ever asks. SAFETY: the time is not negative.
            unsafe { element.set_messaging_timeout(WAIT) };
            Self(element)
        }

        /// What the attribute is, or nothing when the element has none.
        fn read(&self, attribute: &'static str) -> Result<Option<CFRetained<CFType>>, Stays> {
            let mut found: *const CFType = std::ptr::null();
            // SAFETY: it writes to where the pointer says what is to be let go of, or
            // nothing when it fails.
            let status = unsafe {
                self.0.copy_attribute_value(
                    &CFString::from_static_str(attribute),
                    NonNull::from(&mut found),
                )
            };
            match answered(status) {
                Ok(()) => Ok(NonNull::new(found.cast_mut())
                    // SAFETY: as above.
                    .map(|found| unsafe { CFRetained::from_raw(found) })),
                Err(Stays::Refused) => Ok(None),
                Err(error) => Err(error),
            }
        }

        fn is_on(&self, attribute: &'static str) -> Result<bool, Stays> {
            Ok(self
                .read(attribute)?
                .and_then(|value| value.downcast::<CFBoolean>().ok())
                .is_some_and(|value| value.as_bool()))
        }

        /// Reads what is of that type into where the pointer says, which is to have
        /// room for it.
        fn read_into(
            &self,
            attribute: &'static str,
            of: AXValueType,
            to: NonNull<c_void>,
        ) -> Result<(), Stays> {
            let value = self
                .read(attribute)?
                .and_then(|value| value.downcast::<AXValue>().ok())
                .ok_or(Stays::Refused)?;
            // SAFETY: it writes nothing when the value is of another type.
            if unsafe { value.value(of, to) } {
                Ok(())
            } else {
                Err(Stays::Refused)
            }
        }

        fn can_write(&self, attribute: &'static str) -> Result<bool, Stays> {
            let mut can = 0;
            // SAFETY: it writes the answer to where the pointer says.
            let status = unsafe {
                self.0.is_attribute_settable(
                    &CFString::from_static_str(attribute),
                    NonNull::from(&mut can),
                )
            };
            match answered(status) {
                Ok(()) => Ok(can != 0),
                Err(Stays::Refused) => Ok(false),
                Err(error) => Err(error),
            }
        }

        /// Writes what is of that type and at the pointer.
        fn write_from(
            &self,
            attribute: &'static str,
            of: AXValueType,
            from: NonNull<c_void>,
        ) -> Result<(), Stays> {
            // SAFETY: the callers point to what is of the type.
            let value = unsafe { AXValue::new(of, from) }.ok_or(Stays::Refused)?;
            self.write(attribute, &value)
        }

        fn write(&self, attribute: &'static str, value: &CFType) -> Result<(), Stays> {
            // SAFETY: each attribute gets a value of the type it has.
            answered(unsafe {
                self.0
                    .set_attribute_value(&CFString::from_static_str(attribute), value)
            })
        }
    }

    fn answered(status: AXError) -> Result<(), Stays> {
        match status {
            AXError::Success => Ok(()),
            AXError::APIDisabled => Err(Stays::NotAllowed),
            AXError::CannotComplete => Err(Stays::NoAnswer),
            _ => Err(Stays::Refused),
        }
    }

    /// Asked each time, as the Dock comes and goes.
    pub fn around() -> Around {
        Around {
            screens: MainThreadMarker::new().map_or_else(Vec::new, screens),
            stage_list: stage_list(),
        }
    }

    fn screens(mtm: MainThreadMarker) -> Vec<Screen> {
        let screens = NSScreen::screens(mtm);
        // AppKit counts from the bottom of the primary display, which is the first.
        let Some(bottom) = screens.firstObject().map(|first| first.frame().size.height) else {
            return Vec::new();
        };
        let from_the_top = |frame: CGRect| Frame {
            x: frame.origin.x,
            y: bottom - frame.origin.y - frame.size.height,
            width: frame.size.width,
            height: frame.size.height,
        };
        screens
            .iter()
            .map(|screen| Screen {
                frame: from_the_top(screen.frame()),
                usable: from_the_top(screen.visibleFrame()),
            })
            .collect()
    }

    /// Where the list of Stage Manager shows, which is the side the Dock is not on.
    /// Whether apps are in it takes more to find out than it is worth: the list shows
    /// again with the next one, over the window.
    fn stage_list() -> Option<Side> {
        const DOMAIN: &str = "com.apple.WindowManager";
        let shows = is_on(DOMAIN, "GloballyEnabled") && !is_on(DOMAIN, "AutoHide");
        shows.then(|| {
            let dock = CFPreferencesCopyAppValue(
                &CFString::from_static_str("orientation"),
                &CFString::from_static_str("com.apple.dock"),
            );
            let is_left = dock
                .and_then(|side| side.downcast::<CFString>().ok())
                .is_some_and(|side| side.to_string() == "left");
            if is_left { Side::Right } else { Side::Left }
        })
    }

    /// Whether the setting is on. One nobody changed is off.
    fn is_on(domain: &'static str, setting: &'static str) -> bool {
        // SAFETY: null is allowed where macOS would say whether the setting is there.
        unsafe {
            CFPreferencesGetAppBooleanValue(
                &CFString::from_static_str(setting),
                &CFString::from_static_str(domain),
                std::ptr::null_mut(),
            )
        }
    }
}

/// Linux builds are for checking and testing the code, and have no windows to move.
#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::placement::{Frame, Point};
    use crate::window_management::moving::{Around, Stays, Window};

    #[derive(PartialEq)]
    pub enum Front {}

    impl Front {
        pub fn find() -> Result<Self, Stays> {
            Err(Stays::NoWindow)
        }
    }

    impl Window for Front {
        fn is_a_window(&self) -> Result<bool, Stays> {
            match *self {}
        }

        fn is_full_screen(&self) -> Result<bool, Stays> {
            match *self {}
        }

        fn can_move(&self) -> Result<bool, Stays> {
            match *self {}
        }

        fn can_change_size(&self) -> Result<bool, Stays> {
            match *self {}
        }

        fn frame(&self) -> Result<Frame, Stays> {
            match *self {}
        }

        fn move_to(&self, _corner: Point) -> Result<(), Stays> {
            match *self {}
        }

        fn resize(&self, _width: f64, _height: f64) -> Result<(), Stays> {
            match *self {}
        }

        fn is_talkative(&self) -> Result<bool, Stays> {
            match *self {}
        }

        fn make_talkative(&self, _on: bool) -> Result<(), Stays> {
            match *self {}
        }
    }

    pub fn around() -> Around {
        Around {
            screens: Vec::new(),
            stage_list: None,
        }
    }
}

pub use imp::{Front, around};
