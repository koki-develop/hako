//! What only macOS can do for the launcher, besides its panel (`panel.rs`):
//! tell which material the window effect put behind the page, finish the panel
//! to it, tell when the page has drawn, tell whether Hako is in front and when
//! it no longer is, tell when another app has the keyboard after it, and take it
//! out of hiding.

/// The material behind the page, which `tauri.conf.json` asks for and Tauri
/// puts there before `setup` runs. Linux has none.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Material {
    /// macOS 26 and later.
    LiquidGlass,
    /// What Tauri falls back to where Liquid Glass is not there.
    Hud,
    None,
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::ptr::NonNull;
    use std::rc::Rc;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{MainThreadMarker, msg_send, sel};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
        NSApplicationDidResignActiveNotification, NSColor, NSGlassEffectView, NSView,
        NSWindowDidResignKeyNotification, NSWorkspace,
        NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::{NSArray, NSNotification, NSNotificationCenter, NSNotificationName};

    use tauri::WebviewWindow;

    use super::Material;
    use crate::launcher::panel;

    /// What adding an observer returns.
    type Observer = Retained<ProtocolObject<dyn NSObjectProtocol>>;

    /// Hears one notification of macOS, once.
    struct Once {
        center: Retained<NSNotificationCenter>,
        observer: Rc<RefCell<Option<Observer>>>,
    }

    impl Once {
        /// Calls `then` when `center` tells of it, on the main thread, where
        /// AppKit posts all that Hako asks for here.
        fn new(
            center: Retained<NSNotificationCenter>,
            name: &NSNotificationName,
            of: Option<&AnyObject>,
            then: impl FnOnce() + 'static,
        ) -> Once {
            let then = Cell::new(Some(then));
            let observer: Rc<RefCell<Option<Observer>>> = Rc::default();
            let once = Once {
                center: center.clone(),
                observer: Rc::clone(&observer),
            };
            let heard = Once {
                center: center.clone(),
                observer: Rc::clone(&observer),
            };
            let block = RcBlock::new(move |_: NonNull<NSNotification>| {
                // First, as the block may go with the observer.
                let then = then.take();
                heard.stop();
                if let Some(then) = then {
                    then();
                }
            });
            // SAFETY: the block runs on the main thread, as no queue is given,
            // and the object is of the type the notification is about.
            let token = unsafe {
                center.addObserverForName_object_queue_usingBlock(Some(name), of, None, &block)
            };
            observer.replace(Some(token));
            once
        }

        fn stop(&self) {
            if let Some(observer) = self.observer.take() {
                // SAFETY: it is what adding the observer returned.
                unsafe { self.center.removeObserver((*observer).as_ref()) };
            }
        }
    }

    /// Waiting for the app the user came from to have the keyboard.
    struct Leaving {
        waits: Vec<Once>,
        /// How many of them are not over.
        left: usize,
        then: Box<dyn FnOnce()>,
    }

    thread_local! {
        /// Used on the main thread alone.
        static LEAVING: RefCell<Option<Leaving>> = const { RefCell::new(None) };
    }

    /// Calls `then` on the main thread once the page has drawn what it holds
    /// now, also while its window is hidden. What the page itself hears of its
    /// frames stops while nobody sees it, and the API of WebKit has nothing for
    /// this, so it asks with a method that is not part of it. That is looked up
    /// first, as calling it where macOS does not have it would stop Hako: `then`
    /// is called at once there, and the window can show a frame too early.
    pub fn once_drawn(
        window: &WebviewWindow,
        then: impl FnOnce() + Send + 'static,
    ) -> tauri::Result<()> {
        window.with_webview(move |webview| {
            // SAFETY: Tauri hands out its WKWebView, on the main thread.
            let webview: &NSObject = unsafe { &*webview.inner().cast() };
            if !webview.respondsToSelector(sel!(_doAfterNextPresentationUpdate:)) {
                log::error!("WebKit cannot tell when the page has drawn");
                then();
                return;
            }
            // WebKit calls the block once.
            let then = Cell::new(Some(then));
            let block = RcBlock::new(move || {
                if let Some(then) = then.take() {
                    then();
                }
            });
            // SAFETY: the method takes a block without arguments, which it keeps,
            // and returns nothing.
            let () = unsafe { msg_send![webview, _doAfterNextPresentationUpdate: &*block] };
        })
    }

    /// Tells which material is behind the page. With Liquid Glass, it clips
    /// the panel to its rounded corners, which the glass leaves square for
    /// the shadow, and tints the glass by `tint` toward black in dark mode and
    /// toward white in light mode: on its own the glass takes the brightness of
    /// what is behind it, and the text on it would not read over a page of the
    /// other brightness. macOS has the glass follow what is behind it only
    /// while the window is as tall as the input alone, and the glass keeps what
    /// it followed when the window grows: the launcher shows at its full
    /// height, so its glass follows the desktop only once a search lists
    /// nothing.
    pub fn finish(radius: f64, tint: f64) -> Result<Material, String> {
        let content = panel::content()?;
        let subviews = content.subviews();
        // The class is looked up by its name first: where macOS does not have
        // it, naming it as a type would stop Hako.
        let glass = AnyClass::get(c"NSGlassEffectView").and_then(|_| {
            subviews
                .iter()
                .find_map(|view| view.downcast::<NSGlassEffectView>().ok())
        });
        if let Some(glass) = glass {
            clip(&content, radius)?;
            glass.setTintColor(Some(&self::tint(tint)));
            panel::redraw_shadow()?;
            return Ok(Material::LiquidGlass);
        }
        let hud = AnyClass::get(c"NSVisualEffectView")
            .is_some_and(|class| subviews.iter().any(|view| view.isKindOfClass(class)));
        Ok(if hud { Material::Hud } else { Material::None })
    }

    /// Whether Hako is the app in front.
    pub fn is_in_front() -> bool {
        MainThreadMarker::new().is_some_and(|mtm| NSApplication::sharedApplication(mtm).isActive())
    }

    /// Calls `then` once Hako is not the app in front, which may be now.
    pub fn once_not_in_front(then: impl FnOnce() + 'static) {
        if !is_in_front() {
            then();
            return;
        }
        // SAFETY: the name is a constant of AppKit.
        let name = unsafe { NSApplicationDidResignActiveNotification };
        Once::new(NSNotificationCenter::defaultCenter(), name, None, then);
    }

    /// Calls `then` once the launcher, which is about to hide, has lost the
    /// keyboard: the app in front has it then. Where Hako itself is in front, as
    /// when the user opened it from the Finder, another app has to come there
    /// first.
    pub fn once_left(then: impl FnOnce() + 'static) -> Result<(), String> {
        stop_waiting_to_leave();
        let panel = panel::window()?;
        // SAFETY: the names are constants of AppKit.
        let (lost, came) = unsafe {
            (
                NSWindowDidResignKeyNotification,
                NSWorkspaceDidActivateApplicationNotification,
            )
        };
        let center = NSNotificationCenter::defaultCenter();
        let mut waits = vec![Once::new(center, lost, Some(&panel), one_is_over)];
        if is_in_front() {
            let center = NSWorkspace::sharedWorkspace().notificationCenter();
            waits.push(Once::new(center, came, None, one_is_over));
        }
        LEAVING.replace(Some(Leaving {
            left: waits.len(),
            waits,
            then: Box::new(then),
        }));
        Ok(())
    }

    fn one_is_over() {
        let over = LEAVING.with_borrow_mut(|leaving| {
            leaving.take_if(|leaving| {
                leaving.left -= 1;
                leaving.left == 0
            })
        });
        if let Some(over) = over {
            if is_in_front() {
                log::error!("Hako is still in front after the launcher");
            } else {
                (over.then)();
            }
        }
    }

    /// Says whether it was still waiting.
    pub fn stop_waiting_to_leave() -> bool {
        let Some(leaving) = LEAVING.take() else {
            return false;
        };
        leaving.waits.iter().for_each(Once::stop);
        true
    }

    /// Has macOS take Hako as an app that is not hidden, without bringing it to
    /// the front. The panel shows either way, but macOS tells assistive
    /// technology of no window of an app that is hidden.
    pub fn unhide() {
        if let Some(mtm) = MainThreadMarker::new() {
            let app = NSApplication::sharedApplication(mtm);
            if app.isHidden() {
                app.unhideWithoutActivation();
            }
        }
    }

    fn clip(content: &NSView, radius: f64) -> Result<(), String> {
        content.setWantsLayer(true);
        let layer = content
            .layer()
            .ok_or("the launcher's content has no layer")?;
        layer.setCornerRadius(radius);
        layer.setMasksToBounds(true);
        Ok(())
    }

    /// Black at `alpha` in dark mode and white at `alpha` in light mode, so
    /// that the glass stays dark or light whatever is behind it. macOS asks
    /// again each time the appearance changes, and the appearances with more
    /// contrast count as their light or dark.
    fn tint(alpha: f64) -> Retained<NSColor> {
        let dark = NSColor::colorWithWhite_alpha(0.0, alpha);
        let light = NSColor::colorWithWhite_alpha(1.0, alpha);
        let provider = RcBlock::new(move |appearance: NonNull<NSAppearance>| {
            // SAFETY: AppKit passes the appearance it asks for, valid for the
            // call, and the names are constants of AppKit.
            let (appearance, aqua, dark_aqua) = unsafe {
                (
                    appearance.as_ref(),
                    NSAppearanceNameAqua,
                    NSAppearanceNameDarkAqua,
                )
            };
            let is_dark = appearance
                .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[aqua, dark_aqua]))
                .is_some_and(|name| *name == *dark_aqua);
            NonNull::from(if is_dark { &*dark } else { &*light })
        });
        // SAFETY: the block returns one of the two colours it holds, which
        // live as long as the block, and the colour made keeps the block.
        unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
    }
}

/// Linux builds are for checking and testing the code, and have no material.
#[cfg(not(target_os = "macos"))]
mod imp {
    use tauri::WebviewWindow;

    use super::Material;

    pub fn once_drawn(
        _window: &WebviewWindow,
        then: impl FnOnce() + Send + 'static,
    ) -> tauri::Result<()> {
        then();
        Ok(())
    }

    pub fn finish(_radius: f64, _tint: f64) -> Result<Material, String> {
        Ok(Material::None)
    }

    pub fn is_in_front() -> bool {
        false
    }

    pub fn once_not_in_front(then: impl FnOnce() + 'static) {
        then();
    }

    pub fn once_left(_then: impl FnOnce() + 'static) -> Result<(), String> {
        Ok(())
    }

    pub fn stop_waiting_to_leave() -> bool {
        false
    }

    pub fn unhide() {}
}

pub use imp::{
    finish, is_in_front, once_drawn, once_left, once_not_in_front, stop_waiting_to_leave, unhide,
};
