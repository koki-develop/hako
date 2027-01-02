//! What an app says of the text that is selected in it, through accessibility.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use objc2_app_kit::{NSRunningApplication, NSWorkspace};
    use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
    use objc2_core_foundation::{CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
    use tauri::AppHandle;

    use crate::features::translation::card::reading::{App, Look, Selected};
    use crate::support::keyboard;
    use crate::support::placement::{Frame, Point};
    use crate::support::system::accessibility::{self, Element, FOCUSED_WINDOW};

    /// How long an app has for each answer, in seconds.
    const WAIT: f32 = 1.0;

    /// What has the keyboard in an app.
    const FOCUSED: &str = "AXFocusedUIElement";
    const SUBROLE: &str = "AXSubrole";
    const PASSWORD: &str = "AXSecureTextField";
    const ROLE: &str = "AXRole";
    /// What the user presses to scroll: the bar, or a part of it.
    const SCROLL_BAR: &str = "AXScrollBar";
    const SCROLL_AREA: &str = "AXScrollArea";
    const PARENT: &str = "AXParent";
    const WINDOW: &str = "AXWindow";
    const POSITION: &str = "AXPosition";
    const SIZE: &str = "AXSize";
    const SELECTED: &str = "AXSelectedText";
    /// The range of what is selected, and what says where a range is: as WebKit and Chromium
    /// have it, and as the text fields of AppKit do.
    const RANGES: [(&str, &str); 2] = [
        ("AXSelectedTextMarkerRange", "AXBoundsForTextMarkerRange"),
        ("AXSelectedTextRange", "AXBoundsForRange"),
    ];

    /// The number of the process of the app in front, when that is not Hako, whose own
    /// windows cannot be read this way. On the main thread.
    pub fn app_in_front() -> Option<i32> {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        (app != NSRunningApplication::currentApplication()).then(|| app.processIdentifier())
    }

    pub struct Front {
        process: i32,
        app: Element,
        _hako: AppHandle,
        /// What has the text, once that was found.
        part: Option<Part>,
    }

    /// Something in an app, with the text that is selected in it.
    struct Part {
        element: Element,
        text: String,
        /// The range, and what says where it is.
        place: Option<(&'static str, &'static str)>,
        window: Option<Element>,
        /// What scrolls that it is in.
        areas: Vec<Element>,
    }

    impl Front {
        pub fn new(hako: AppHandle, process: i32) -> Front {
            Front {
                process,
                app: accessibility::app(process, WAIT),
                _hako: hako,
                part: None,
            }
        }
    }

    impl App for Front {
        fn find(&mut self) -> Option<Selected> {
            if keyboard::is_secured() {
                return None;
            }
            let element = part_of(&self.app, FOCUSED)?;
            if text_of(&element, SUBROLE).as_deref() == Some(PASSWORD) {
                return None;
            }
            let text = text_of(&element, SELECTED).filter(|text| !text.trim().is_empty())?;
            let part = Part::new(element, text);
            let at = part.in_sight()?;
            let selected = Selected {
                process: self.process,
                text: part.text.clone(),
                at,
            };
            self.part = Some(part);
            Some(selected)
        }

        fn look(&mut self) -> Look {
            let Some(part) = &self.part else {
                return Look::Untold;
            };
            part.look(&self.app)
        }

        fn scrolls_at(&self, point: Point) -> bool {
            let mut found: *const AXUIElement = std::ptr::null();
            // SAFETY: it writes to where the pointer says what is to be let go of, or nothing
            // when it fails.
            let status = unsafe {
                self.app.copy_element_at_position(
                    point.x as f32,
                    point.y as f32,
                    NonNull::from(&mut found),
                )
            };
            // SAFETY: as above.
            let found = NonNull::new(found.cast_mut())
                .filter(|_| status == AXError::Success)
                .map(|found| unsafe { CFRetained::from_raw(found) });
            let is_a_bar =
                |element: &AXUIElement| text_of(element, ROLE).as_deref() == Some(SCROLL_BAR);
            found.is_some_and(|at| {
                is_a_bar(&at) || part_of(&at, PARENT).is_some_and(|around| is_a_bar(&around))
            })
        }
    }

    impl Part {
        fn new(element: Element, text: String) -> Part {
            let place = RANGES
                .into_iter()
                .find(|way| bounds(&element, *way).is_some_and(|at| at.width > 0.0));
            let mut areas = Vec::new();
            let mut around = part_of(&element, PARENT);
            while let Some(one) = around {
                around = part_of(&one, PARENT);
                if text_of(&one, ROLE).as_deref() == Some(SCROLL_AREA) {
                    areas.push(one);
                }
            }
            let window = part_of(&element, WINDOW);
            Part {
                element,
                text,
                place,
                window,
                areas,
            }
        }

        fn look(&self, app: &Element) -> Look {
            match read_text(&self.element, SELECTED) {
                Ok(Some(text)) if text == self.text => {}
                // What had it is gone, or something else is selected there.
                Ok(_) | Err(AXError::InvalidUIElement) => return Look::Gone,
                // It is busy, and answers the next time.
                Err(_) => return Look::At(None),
            }
            // That of another tab says so too, and is in no window while that shows.
            let front = part_of(app, FOCUSED_WINDOW);
            if self.window.is_some() && front != part_of(&self.element, WINDOW) {
                return Look::At(None);
            }
            Look::At(self.in_sight())
        }

        /// The part of the text that is in sight: in its window, and in all that scrolls
        /// around it.
        fn in_sight(&self) -> Option<Frame> {
            let text = bounds(&self.element, self.place?)?;
            let around = self.window.iter().chain(&self.areas);
            let shown = around
                .filter_map(|one| frame(one))
                .try_fold(text, |text, around| text.within(around))?;
            // Chromium has one that is out of sight be a line at the edge.
            (shown.height > 1.0 && shown.width > 1.0).then_some(shown)
        }
    }

    /// Where the range that is selected is, which `place` says how to ask for.
    fn bounds(element: &AXUIElement, (range, of): (&'static str, &'static str)) -> Option<Frame> {
        let range = accessibility::value(element, range).ok()??;
        let bounds = accessibility::value_for(element, of, &range).ok()??;
        let bounds = bounds.downcast::<AXValue>().ok()?;
        let mut at = CGRect::default();
        read_into(&bounds, AXValueType::CGRect, NonNull::from(&mut at).cast())?;
        Some(Frame {
            x: at.origin.x,
            y: at.origin.y,
            width: at.size.width,
            height: at.size.height,
        })
    }

    fn frame(element: &AXUIElement) -> Option<Frame> {
        let read = |attribute| {
            let value = accessibility::value(element, attribute).ok()??;
            value.downcast::<AXValue>().ok()
        };
        let mut at = CGPoint::default();
        let mut size = CGSize::default();
        read_into(
            &*read(POSITION)?,
            AXValueType::CGPoint,
            NonNull::from(&mut at).cast(),
        )?;
        read_into(
            &*read(SIZE)?,
            AXValueType::CGSize,
            NonNull::from(&mut size).cast(),
        )?;
        Some(Frame {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
        })
    }

    /// Reads what is of that type into where the pointer says, which is to have room for it.
    fn read_into(value: &AXValue, of: AXValueType, to: NonNull<c_void>) -> Option<()> {
        // SAFETY: it writes nothing when the value is of another type.
        unsafe { value.value(of, to) }.then_some(())
    }

    fn part_of(element: &AXUIElement, attribute: &'static str) -> Option<Element> {
        let part = accessibility::value(element, attribute).ok()??;
        let part = part.downcast::<AXUIElement>().ok()?;
        Some(accessibility::in_time(part, WAIT))
    }

    fn text_of(element: &AXUIElement, attribute: &'static str) -> Option<String> {
        read_text(element, attribute).ok()?
    }

    fn read_text(
        element: &AXUIElement,
        attribute: &'static str,
    ) -> Result<Option<String>, AXError> {
        let text = accessibility::value(element, attribute)?;
        let text = text.and_then(|text: CFRetained<CFType>| text.downcast::<CFString>().ok());
        Ok(text.map(|text| text.to_string()))
    }
}

// Linux builds are for checking and testing the code.
#[cfg(not(target_os = "macos"))]
mod imp {
    use tauri::AppHandle;

    use crate::features::translation::card::reading::{App, Look, Selected};
    use crate::support::placement::Point;

    pub struct Front;

    impl Front {
        pub fn new(_hako: AppHandle, _process: i32) -> Front {
            Front
        }
    }

    impl App for Front {
        fn find(&mut self) -> Option<Selected> {
            None
        }

        fn look(&mut self) -> Look {
            Look::Untold
        }

        fn scrolls_at(&self, _point: Point) -> bool {
            false
        }
    }

    pub fn app_in_front() -> Option<i32> {
        None
    }
}

pub use imp::{Front, app_in_front};
