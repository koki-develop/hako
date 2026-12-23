//! What only macOS can do for the launcher, besides its panel (`panel.rs`):
//! tell which material the window effect put behind the page, finish the panel
//! to it, tell when the page has drawn, tell whether Hako is in front, take it
//! out of hiding, and tell which version of macOS it runs on.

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
    use std::cell::Cell;
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, NSObject, NSObjectProtocol};
    use objc2::{MainThreadMarker, msg_send, sel};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSColor,
        NSGlassEffectView, NSView,
    };
    use objc2_foundation::{NSArray, NSProcessInfo};

    use tauri::WebviewWindow;

    use super::Material;
    use crate::launcher::panel;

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

    /// TRY: what the layers of the page are, which tells how WebKit draws it.
    pub fn layers(window: &WebviewWindow) {
        fn walk(layer: &NSObject, into: &mut Vec<String>) {
            let name = layer.class().name().to_string_lossy().into_owned();
            if !into.contains(&name) {
                into.push(name);
            }
            // SAFETY: each is a CALayer, whose sublayers are CALayers or nothing.
            let below: Option<Retained<NSArray<NSObject>>> = unsafe { msg_send![layer, sublayers] };
            for layer in below.iter().flat_map(|below| below.iter()) {
                walk(&layer, into);
            }
        }
        let asked = window.with_webview(|webview| {
            // SAFETY: Tauri hands out its WKWebView, on the main thread.
            let view: &NSObject = unsafe { &*webview.inner().cast() };
            // SAFETY: the layer of a view, or nothing.
            let layer: Option<Retained<NSObject>> = unsafe { msg_send![view, layer] };
            let mut names = Vec::new();
            if let Some(layer) = layer {
                walk(&layer, &mut names);
            }
            log::info!("TRY: layers {names:?}");
        });
        if let Err(error) = asked {
            log::error!("TRY: {error}");
        }
    }

    /// TRY: puts the window on the screen clear, or gives it back.
    pub fn clear(window: &WebviewWindow, clear: bool) {
        let Ok(pointer) = window.ns_window() else {
            return;
        };
        // SAFETY: Tauri hands out its NSWindow, on the main thread.
        let window: &objc2_app_kit::NSWindow = unsafe { &*pointer.cast() };
        window.setAlphaValue(if clear { 0.0 } else { 1.0 });
        window.setIgnoresMouseEvents(clear);
        if clear {
            window.orderFrontRegardless();
        }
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

    /// The major version of macOS Hako runs on.
    pub fn macos_version() -> u64 {
        let major = NSProcessInfo::processInfo()
            .operatingSystemVersion()
            .majorVersion;
        u64::try_from(major).unwrap_or(0)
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

    pub fn clear(_window: &WebviewWindow, _clear: bool) {}

    pub fn layers(_window: &WebviewWindow) {}

    pub fn finish(_radius: f64, _tint: f64) -> Result<Material, String> {
        Ok(Material::None)
    }

    pub fn is_in_front() -> bool {
        false
    }

    pub fn unhide() {}

    /// Linux is no version of macOS.
    pub fn macos_version() -> u64 {
        0
    }
}

pub use imp::{clear, finish, is_in_front, layers, macos_version, once_drawn, unhide};
