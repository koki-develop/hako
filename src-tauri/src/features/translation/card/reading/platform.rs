//! What an app says of the text that is selected in it, through accessibility.

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use objc2_app_kit::{NSRunningApplication, NSWorkspace};
    use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
    use objc2_core_foundation::{
        CFBoolean, CFRange, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize,
    };
    use objc2_core_graphics::{CGError, CGEvent, CGGetDisplaysWithRect};
    use tauri::AppHandle;

    use crate::features::translation::card::borrowed;
    use crate::features::translation::card::place::line_at;
    use crate::features::translation::card::reading::{App, Look, Replaced, Selected, is_same};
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
    const BAR_OF_AREA: &str = "AXVerticalScrollBar";
    const PARENT: &str = "AXParent";
    /// A page, which a browser does not have in a part that scrolls.
    const PAGE: &str = "AXWebArea";
    /// What only Chromium has: it tells of a page that scrolls a third of a second late.
    const OF_CHROMIUM: &str = "ChromeAXNodeId";
    const WINDOW: &str = "AXWindow";
    const POSITION: &str = "AXPosition";
    const SIZE: &str = "AXSize";
    const SELECTED: &str = "AXSelectedText";
    /// All that is in a field. It can be set where the user can write.
    const VALUE: &str = "AXValue";
    /// The text of a range, which WebKit has in the place of `SELECTED` for a page.
    const TEXT_OF_RANGE: &str = "AXStringForTextMarkerRange";
    /// The app that gets the keys, which need not be the one in front: Spotlight never is.
    const FOCUSED_APP: &str = "AXFocusedApplication";
    /// What has an app that says nothing of its pages say all of it: Electron has the first,
    /// and Chromium the second.
    const TELLS_MORE: [&str; 2] = ["AXManualAccessibility", "AXEnhancedUserInterface"];

    /// How many parts deep a page is taken to be at most, from the text to the page.
    const DEEPEST: usize = 100;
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
        hako: AppHandle,
        /// What has the text, once that was found.
        part: Option<Part>,
        /// The text that the app copied while it said nothing of it, when it was asked to
        /// say more: it takes a few seconds until it does.
        copied: Option<String>,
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
        is_late: bool,
        is_field: bool,
        /// Another text is in the place of it, or was to be.
        is_pasted: bool,
    }

    impl Front {
        pub fn new(hako: AppHandle, process: i32) -> Front {
            Front {
                process,
                app: accessibility::app(process, WAIT),
                hako,
                part: None,
                copied: None,
            }
        }

        /// What is selected, as the app copies it.
        fn have_copied(&mut self, says_nothing: bool) -> Option<Selected> {
            // Without a window, there is nothing to copy, and the key for it would beep.
            let window = frame(&*part_of(&self.app, FOCUSED_WINDOW)?)?;
            log::info!("SAYS it copies");
            let borrowed::Copied {
                text,
                is_of_vs_code,
            } = borrowed::selected(&self.hako, self.process)?;
            // Firefox would say only what is selected from then on.
            if says_nothing && !is_of_vs_code && self.have_say_more() {
                self.copied = Some(text.clone());
            }
            Some(Selected {
                process: self.process,
                text,
                at: where_the_user_is(window),
            })
        }

        /// Says whether the app knows one of the ways, or may: Chromium takes its own and
        /// answers that it has no such thing.
        fn have_say_more(&self) -> bool {
            let [of_electron, of_chromium] = TELLS_MORE;
            let on = CFBoolean::new(true);
            accessibility::write(&self.app, of_electron, on).is_ok()
                || matches!(
                    accessibility::write(&self.app, of_chromium, on),
                    Ok(()) | Err(AXError::NotImplemented)
                )
        }

        /// The part with the text that was copied, once the app says more.
        fn find_copied(&mut self) {
            let Some(copied) = &self.copied else {
                log::info!("SAYS nothing was copied to look for");
                return;
            };
            let Some(element) = part_of(&self.app, FOCUSED) else {
                log::info!("SAYS no element yet");
                return;
            };
            log::info!(
                "SAYS then role {:?} selected {:?} same {:?} marker {:?} range {:?} field {}",
                text_of(&element, ROLE),
                selected_in(&element).map(|text| text.map(|text| text.len())),
                selected_in(&element).map(|text| text.map(|text| is_same(&text, copied))),
                bounds(&element, RANGES[0]),
                bounds(&element, RANGES[1]),
                accessibility::can_be_written(&element, VALUE)
            );
            if let Ok(Some(text)) = selected_in(&element)
                && is_same(&text, copied)
            {
                self.part = Some(Part::new(element, text));
                self.copied = None;
            }
        }
    }

    impl App for Front {
        fn find(&mut self) -> Option<Selected> {
            if keyboard::is_secured() || !self.has_keyboard() {
                return None;
            }
            let element = match accessibility::value(&self.app, FOCUSED) {
                Ok(focused) => focused.and_then(|one| one.downcast::<AXUIElement>().ok()),
                Err(AXError::NoValue) => None,
                Err(_) => return None,
            };
            let Some(element) = element.map(|one| accessibility::in_time(one, WAIT)) else {
                log::info!("SAYS no element has the keyboard");
                return self.have_copied(true);
            };
            // Firefox has its window have the keyboard.
            log::info!(
                "SAYS role {:?} selected {:?} marker {:?} range {:?}",
                text_of(&element, ROLE),
                selected_in(&element).map(|text| text.map(|text| text.len())),
                bounds(&element, RANGES[0]),
                bounds(&element, RANGES[1])
            );
            if accessibility::is_a_window(&element) == Ok(true) {
                return self.have_copied(false);
            }
            if text_of(&element, SUBROLE).as_deref() == Some(PASSWORD) {
                return None;
            }
            let text = selected_in(&element).ok()??;
            if text.trim().is_empty() {
                return None;
            }
            let part = Part::new(element, text);
            let at = if part.place.is_some() {
                part.in_sight()?
            } else {
                where_the_user_is(frame(part.window.as_ref()?)?)
            };
            let selected = Selected {
                process: self.process,
                text: part.text.clone(),
                at,
            };
            self.part = Some(part);
            Some(selected)
        }

        fn has_keyboard(&self) -> bool {
            !keys_go_elsewhere(self.process)
        }

        fn look(&mut self) -> Look {
            if self.part.is_none() {
                self.find_copied();
            }
            match &self.part {
                Some(part) => part.look(&self.app),
                None => Look::Untold,
            }
        }

        fn scrolls_at(&self, point: Point) -> bool {
            let bar = Some(SCROLL_BAR);
            outwards(part_at(&self.app, point))
                .take(2)
                .any(|one| text_of(&one, ROLE).as_deref() == bar)
        }

        fn is_late_at(&self, point: Point) -> bool {
            let Some(part) = self.part.as_ref().filter(|part| part.is_late) else {
                return false;
            };
            let turned = scrolls_in(part_at(&self.app, point));
            turned.is_some() && turned == scrolls_in(Some(part.element.clone()))
        }

        fn is_in_field(&self) -> Option<bool> {
            self.part.as_ref().map(|part| part.is_field)
        }

        fn replace(&mut self, with: &str) -> Replaced {
            let Some(part) = &mut self.part else {
                return Replaced::Not;
            };
            let (app, process) = (&self.app, self.process);
            let field = frame(&part.element);
            let before = || part.is_to_be_replaced(app, process);
            let is_there =
                |before: &String| text_of(&part.element, VALUE).is_some_and(|now| now != *before);
            let is_there = match borrowed::paste(&self.hako, process, with, before, is_there) {
                Some(Ok(is_there)) => is_there,
                Some(Err(why)) => return why,
                // The user copies something right now.
                None => return Replaced::Not,
            };
            // A field that takes nothing can have let go of what was selected all the same.
            part.is_pasted = true;
            if !is_there {
                return Replaced::Not;
            }
            let went_up = field
                .zip(frame(&part.element))
                .map_or(0.0, |(before, now)| (before.y - now.y).max(0.0));
            Replaced::With {
                end: before_the_caret(&part.element).filter(|end| end.height > 1.0),
                went_up,
            }
        }

        fn take_back(&mut self) {
            let is_there = self
                .part
                .as_ref()
                .is_some_and(|part| part.is_pasted && part.has_keyboard(&self.app, self.process));
            if !is_there || !borrowed::take_back(&self.hako, self.process) {
                log::info!("a translation is not taken back, as its field lost the keyboard");
            }
        }
    }

    impl Part {
        fn new(element: Element, text: String) -> Part {
            let place = RANGES
                .into_iter()
                .find(|way| bounds(&element, *way).is_some_and(|at| at.width > 0.0));
            let areas = outwards(part_of(&element, PARENT))
                .take(DEEPEST)
                .filter(|one| text_of(one, ROLE).as_deref() == Some(SCROLL_AREA))
                .collect();
            let window = part_of(&element, WINDOW);
            let is_field = accessibility::can_be_written(&element, VALUE);
            let is_late = matches!(accessibility::value(&element, OF_CHROMIUM), Ok(Some(_)));
            Part {
                element,
                text,
                place,
                window,
                areas,
                is_late,
                is_field,
                is_pasted: false,
            }
        }

        /// Whether the keys are for it. An app can have several fields with something selected.
        fn has_keyboard(&self, app: &Element, process: i32) -> bool {
            !keyboard::is_secured()
                && !keys_go_elsewhere(process)
                && part_of(app, FOCUSED).as_ref() == Some(&self.element)
        }

        /// Gives all that the field has, when what is pasted would be in the place of the text.
        fn is_to_be_replaced(&self, app: &Element, process: i32) -> Result<String, Replaced> {
            match self.look(app) {
                Look::Gone => return Err(Replaced::Gone),
                Look::At(None) => return Err(Replaced::Not),
                Look::At(Some(_)) | Look::Untold => {}
            }
            if !self.has_keyboard(app, process) {
                return Err(Replaced::Not);
            }
            text_of(&self.element, VALUE).ok_or(Replaced::Not)
        }

        fn look(&self, app: &Element) -> Look {
            match selected_in(&self.element) {
                Err(AXError::InvalidUIElement) => return Look::Gone,
                _ if self.is_pasted => {}
                Ok(Some(text)) if text == self.text => {}
                // What had it is gone, or something else is selected there.
                Ok(_) => return Look::Gone,
                // It is busy, and answers the next time.
                Err(_) => return Look::At(None),
            }
            let front = part_of(app, FOCUSED_WINDOW);
            if self.window.is_some() && front != part_of(&self.element, WINDOW) {
                return Look::At(None);
            }
            if self.place.is_none() {
                return Look::Untold;
            }
            let shown = self.in_sight();
            // That of another tab says so too, in Safari also in which window it is.
            let has_keyboard = part_of(app, FOCUSED).as_ref() == Some(&self.element);
            let shows = shown.is_some_and(|at| has_keyboard || self.is_at(app, at));
            let whole = || self.whole();
            Look::At(shows.then(whole).flatten())
        }

        /// Whether it is this that shows in the middle of the frame.
        fn is_at(&self, app: &Element, at: Frame) -> bool {
            let middle = Point {
                x: at.x + at.width / 2.0,
                y: at.y + at.height / 2.0,
            };
            outwards(part_at(app, middle))
                .take(DEEPEST)
                .any(|one| one == self.element)
        }

        /// Where the text is. Once the app pasted, it goes by the field.
        fn whole(&self) -> Option<Frame> {
            if self.is_pasted {
                frame(&self.element)
            } else {
                bounds(&self.element, self.place?)
            }
        }

        /// The part of the text that is in sight: in its window, and in all that scrolls
        /// around it. A window can be partly past the edge of the display.
        fn in_sight(&self) -> Option<Frame> {
            let text = self.whole()?;
            let window = self.window.as_deref().and_then(frame);
            let areas = self.areas.iter().filter_map(|one| seen_of(one));
            let shown = window
                .into_iter()
                .chain(areas)
                .try_fold(text, |text, around| text.within(around))?;
            // Chromium has one that is out of sight be a line at the edge.
            (shown.height > 1.0 && shown.width > 1.0 && is_on_a_display(shown)).then_some(shown)
        }
    }

    fn is_on_a_display(frame: Frame) -> bool {
        let rect = CGRect {
            origin: CGPoint {
                x: frame.x,
                y: frame.y,
            },
            size: CGSize {
                width: frame.width,
                height: frame.height,
            },
        };
        let mut count = 0;
        // SAFETY: it writes how many there are to where the pointer says, and none of them, as
        // there is room for none.
        let status = unsafe { CGGetDisplaysWithRect(rect, 0, std::ptr::null_mut(), &mut count) };
        // It is taken to be there when macOS does not say.
        status != CGError::Success || count > 0
    }

    /// Whether the keys go to another app than that with the process, which is not Hako.
    fn keys_go_elsewhere(process: i32) -> bool {
        // SAFETY: it takes nothing. Its time is left as it is, as it would be that of all.
        let everywhere = unsafe { AXUIElement::new_system_wide() };
        let Some(app) = part_of_as_it_is(&everywhere, FOCUSED_APP) else {
            return false;
        };
        let mut of = 0;
        // SAFETY: it writes the number of the process to where the pointer says.
        let status = unsafe { app.pid(NonNull::from(&mut of)) };
        status == AXError::Success && of != process && of.cast_unsigned() != std::process::id()
    }

    /// A line at the pointer, or in the middle of the window when that is elsewhere: for a text
    /// that no app says the place of.
    fn where_the_user_is(window: Frame) -> Frame {
        let at = pointer()
            .filter(|at| window.contains(*at))
            .unwrap_or(Point {
                x: window.x + window.width / 2.0,
                y: window.y + window.height / 2.0,
            });
        line_at(at)
    }

    /// Where the pointer is, in points from the top left corner of the primary display.
    fn pointer() -> Option<Point> {
        let now = CGEvent::new(None)?;
        let at = CGEvent::location(Some(&now));
        Some(Point { x: at.x, y: at.y })
    }

    /// The innermost part of the app that shows at the point.
    fn part_at(app: &Element, point: Point) -> Option<Element> {
        let mut found: *const AXUIElement = std::ptr::null();
        // SAFETY: it writes to where the pointer says what is to be let go of, or nothing
        // when it fails.
        let status = unsafe {
            app.copy_element_at_position(point.x as f32, point.y as f32, NonNull::from(&mut found))
        };
        accessibility::succeeded(status).ok()?;
        // SAFETY: as above.
        let found = unsafe { CFRetained::from_raw(NonNull::new(found.cast_mut())?) };
        Some(accessibility::in_time(found, WAIT))
    }

    /// The part, and each that it is in.
    fn outwards(part: Option<Element>) -> impl Iterator<Item = Element> {
        std::iter::successors(part, |one| part_of(one, PARENT))
    }

    /// The innermost page or part that scrolls which has the part.
    fn scrolls_in(part: Option<Element>) -> Option<Element> {
        outwards(part)
            .take(DEEPEST)
            .find(|one| matches!(text_of(one, ROLE).as_deref(), Some(PAGE | SCROLL_AREA)))
    }

    /// What is selected in the part, or nothing when nothing is.
    fn selected_in(part: &AXUIElement) -> Result<Option<String>, AXError> {
        match read_text(part, SELECTED) {
            Err(AXError::NoValue | AXError::AttributeUnsupported) => {}
            told => return told,
        }
        let (range, _) = RANGES[0];
        let text = accessibility::value(part, range).and_then(|range| match range {
            Some(range) => accessibility::value_for(part, TEXT_OF_RANGE, &range),
            None => Ok(None),
        });
        match text {
            Err(AXError::NoValue | AXError::AttributeUnsupported) => Ok(None),
            text => Ok(text?
                .and_then(|text| text.downcast::<CFString>().ok())
                .map(|text| text.to_string())),
        }
    }

    /// Where the range that is selected is, which `place` says how to ask for.
    fn bounds(element: &AXUIElement, (range, of): (&'static str, &'static str)) -> Option<Frame> {
        let range = accessibility::value(element, range).ok()??;
        bounds_of(element, of, &range)
    }

    /// Where the letter before the caret is. Of the caret itself, TextEdit says that it is a
    /// line further up.
    fn before_the_caret(field: &AXUIElement) -> Option<Frame> {
        let [_, (range, of)] = RANGES;
        let selected = accessibility::value(field, range).ok()??;
        let selected = selected.downcast::<AXValue>().ok()?;
        let mut caret = CFRange::new(0, 0);
        read_into(
            &selected,
            AXValueType::CFRange,
            NonNull::from(&mut caret).cast(),
        )?;
        if caret.location < 1 {
            return None;
        }
        let before = CFRange::new(caret.location - 1, 1);
        // SAFETY: it reads a range from where the pointer says.
        let before = unsafe { AXValue::new(AXValueType::CFRange, NonNull::from(&before).cast()) }?;
        bounds_of(field, of, &before)
    }

    fn bounds_of(element: &AXUIElement, of: &'static str, range: &CFType) -> Option<Frame> {
        let bounds = accessibility::value_for(element, of, range).ok()??;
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

    /// The part of what scrolls that shows. It can go on below the toolbar of its window, where
    /// the bar to scroll it does not.
    fn seen_of(area: &AXUIElement) -> Option<Frame> {
        let whole = frame(area)?;
        let bar = part_of(area, BAR_OF_AREA).and_then(|bar| frame(&bar));
        let Some(bar) = bar.filter(|bar| bar.height > 0.0 && whole.within(*bar).is_some()) else {
            return Some(whole);
        };
        whole.within(Frame {
            x: whole.x,
            width: whole.width,
            ..bar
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
        part_of_as_it_is(element, attribute).map(|part| accessibility::in_time(part, WAIT))
    }

    fn part_of_as_it_is(element: &AXUIElement, attribute: &'static str) -> Option<Element> {
        let part = accessibility::value(element, attribute).ok()??;
        part.downcast::<AXUIElement>().ok()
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

    use crate::features::translation::card::borrowed;
    use crate::features::translation::card::reading::{App, Look, Replaced, Selected};
    use crate::support::placement::{Frame, Point};

    pub struct Front {
        hako: AppHandle,
        process: i32,
    }

    impl Front {
        pub fn new(hako: AppHandle, process: i32) -> Front {
            Front { hako, process }
        }
    }

    impl App for Front {
        fn find(&mut self) -> Option<Selected> {
            Some(Selected {
                process: self.process,
                text: borrowed::selected(&self.hako, self.process)?.text,
                at: Frame::default(),
            })
        }

        fn has_keyboard(&self) -> bool {
            true
        }

        fn look(&mut self) -> Look {
            Look::Untold
        }

        fn is_late_at(&self, _point: Point) -> bool {
            false
        }

        fn is_in_field(&self) -> Option<bool> {
            None
        }

        fn replace(&mut self, with: &str) -> Replaced {
            match borrowed::paste(&self.hako, self.process, with, || Ok(()), |()| true) {
                Some(Ok(true)) => Replaced::With {
                    end: None,
                    went_up: 0.0,
                },
                Some(Err(why)) => why,
                Some(Ok(false)) | None => Replaced::Not,
            }
        }

        fn take_back(&mut self) {
            borrowed::take_back(&self.hako, self.process);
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
