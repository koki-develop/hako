//! What only macOS can do for moving a window: find the one the user works in, read
//! and change it through accessibility, and tell where the list of Stage Manager is.
//!
//! All of it is on the main thread, as in Rectangle: Apple is said to allow
//! accessibility there alone (<https://developer.apple.com/forums/thread/94878>). The
//! app answers itself, and holds Hako up as long as it takes, so it has a second.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;
    use std::ptr::NonNull;
    use std::time::Instant;

    use objc2_app_kit::{NSRunningApplication, NSWorkspace};
    use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
    use objc2_core_foundation::{
        CFBoolean, CFPreferencesCopyAppValue, CFPreferencesGetAppBooleanValue, CFRetained,
        CFString, CFType, CGPoint, CGSize,
    };

    use crate::features::window_management::moving::{Around, Stays, Window};
    use crate::features::window_management::target::Side;
    use crate::support::displays;
    use crate::support::placement::{Frame, Point};
    use crate::support::system::accessibility::{self, FOCUSED_WINDOW, succeeded};

    /// How long an app has for each answer, in seconds.
    const WAIT: f32 = 1.0;

    const FULL_SCREEN: &str = "AXFullScreen";
    const POSITION: &str = "AXPosition";
    const SIZE: &str = "AXSize";
    /// What assistive technology turns on for an app to say more of itself.
    const TALKATIVE: &str = "AXEnhancedUserInterface";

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
            let app = Element(accessibility::app(app.processIdentifier(), WAIT));
            let window = app
                .read(FOCUSED_WINDOW)?
                .and_then(|window| window.downcast::<AXUIElement>().ok())
                .ok_or(Stays::NoWindow)?;
            Ok(Self {
                app,
                window: Element(accessibility::in_time(window, WAIT)),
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
            let is_a_window = unless_refused(ask("reading", "what it is", || {
                accessibility::is_a_window(&self.window.0)
            }))?;
            Ok(is_a_window.unwrap_or(false))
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
    struct Element(accessibility::Element);

    impl Element {
        /// What the attribute is, or nothing when the element has none.
        fn read(&self, attribute: &'static str) -> Result<Option<CFRetained<CFType>>, Stays> {
            let value = ask("reading", attribute, || {
                accessibility::value(&self.0, attribute)
            });
            Ok(unless_refused(value)?.flatten())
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
            let asked = ask("whether it takes", attribute, || {
                // SAFETY: it writes the answer to where the pointer says.
                succeeded(unsafe {
                    self.0.is_attribute_settable(
                        &CFString::from_static_str(attribute),
                        NonNull::from(&mut can),
                    )
                })
            });
            Ok(unless_refused(asked)?.is_some_and(|()| can != 0))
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
            ask("changing", attribute, || {
                accessibility::write(&self.0, attribute, value)
            })
        }
    }

    /// Asks the app for something, or to change it. The record tells what an app gave no answer
    /// to, and whether it took its time or macOS gave up at once, as with one that just starts.
    fn ask<T>(
        doing: &str,
        what: &str,
        ask: impl FnOnce() -> Result<T, AXError>,
    ) -> Result<T, Stays> {
        let since = Instant::now();
        ask().map_err(|status| match status {
            AXError::APIDisabled => Stays::NotAllowed,
            AXError::CannotComplete => {
                let waited = since.elapsed().as_millis();
                log::info!("no answer from the app in front on {doing} {what}, after {waited} ms");
                Stays::NoAnswer
            }
            _ => Stays::Refused,
        })
    }

    /// Nothing when the app refused, as one does what it does not have.
    fn unless_refused<T>(answer: Result<T, Stays>) -> Result<Option<T>, Stays> {
        match answer {
            Ok(answer) => Ok(Some(answer)),
            Err(Stays::Refused) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Asked each time, as the Dock comes and goes.
    pub fn around() -> Around {
        Around {
            screens: displays::screens(),
            stage_list: stage_list(),
        }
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
    use crate::features::window_management::moving::{Around, Stays, Window};
    use crate::support::displays;
    use crate::support::placement::{Frame, Point};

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
            screens: displays::screens(),
            stage_list: None,
        }
    }
}

pub use imp::{Front, around};
