//! What only macOS can do for the launcher window: tell which material the
//! window effect put behind the page, and finish the window to it.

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
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, NSObject, NSObjectProtocol};
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSGlassEffectView,
        NSView, NSWindow,
    };
    use objc2_foundation::{NSArray, NSObjectNSDelayedPerforming};
    use tauri::WebviewWindow;

    use super::Material;

    /// Tells which material is behind the page. With Liquid Glass, it clips
    /// the window to its rounded corners, which the glass leaves square for
    /// the shadow, and tints the glass by `tint` toward black in dark mode and
    /// toward white in light mode: on its own the glass takes the brightness of
    /// what is behind it, and the text on it would not read over a page of the
    /// other brightness.
    pub fn finish(window: &WebviewWindow, radius: f64, tint: f64) -> Result<Material, String> {
        let ns_window = ns_window(window)?;
        let content = ns_window
            .contentView()
            .ok_or("the launcher window has no content view")?;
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
            ns_window.invalidateShadow();
            return Ok(Material::LiquidGlass);
        }
        let hud = AnyClass::get(c"NSVisualEffectView")
            .is_some_and(|class| subviews.iter().any(|view| view.isKindOfClass(class)));
        Ok(if hud { Material::Hud } else { Material::None })
    }

    /// Has macOS draw the window's shadow again in the window's shape, now and
    /// once more on the next turn of the run loop, as the shape it reads now
    /// may still be the one before the change.
    pub fn redraw_shadow(window: &WebviewWindow) -> Result<(), String> {
        let ns_window = ns_window(window)?;
        ns_window.invalidateShadow();
        let object: &NSObject = &ns_window;
        // SAFETY: `invalidateShadow` is a method of NSWindow that takes no
        // argument, and nothing is passed. The run loop keeps the window until
        // it calls it.
        unsafe { object.performSelector_withObject_afterDelay(sel!(invalidateShadow), None, 0.0) };
        Ok(())
    }

    pub fn set_alpha(window: &WebviewWindow, alpha: f64) -> Result<(), String> {
        ns_window(window)?.setAlphaValue(alpha);
        Ok(())
    }

    pub fn debug(window: &WebviewWindow) -> String {
        match ns_window(window) {
            Ok(w) => format!(
                "visible {} alpha {} key {} ignores {} occlusion {} onActiveSpace {}",
                w.isVisible(),
                w.alphaValue(),
                w.isKeyWindow(),
                w.ignoresMouseEvents(),
                w.occlusionState().0,
                w.isOnActiveSpace()
            ),
            Err(e) => e,
        }
    }

    pub fn prewarm(window: &WebviewWindow, on: bool) -> Result<(), String> {
        let w = ns_window(window)?;
        if on {
            w.setAlphaValue(0.0);
            w.setIgnoresMouseEvents(true);
            w.orderFrontRegardless();
        } else {
            w.orderOut(None);
            w.setIgnoresMouseEvents(false);
            w.setAlphaValue(1.0);
        }
        Ok(())
    }

    /// The launcher's NSWindow, which is only to be touched on the main thread.
    fn ns_window(window: &WebviewWindow) -> Result<Retained<NSWindow>, String> {
        MainThreadMarker::new().ok_or("not on the main thread")?;
        let pointer = window.ns_window().map_err(|error| error.to_string())?;
        // SAFETY: Tauri hands out the NSWindow of the launcher, which stays
        // until Hako quits; retaining it keeps it for as long as it is used here.
        unsafe { Retained::retain(pointer.cast::<NSWindow>()) }
            .ok_or_else(|| "the launcher has no NSWindow".to_string())
    }

    fn clip(content: &NSView, radius: f64) -> Result<(), String> {
        content.setWantsLayer(true);
        let layer = content
            .layer()
            .ok_or("the launcher window's content has no layer")?;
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

    pub fn finish(_window: &WebviewWindow, _radius: f64, _tint: f64) -> Result<Material, String> {
        Ok(Material::None)
    }

    pub fn redraw_shadow(_window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    pub fn set_alpha(_window: &WebviewWindow, _alpha: f64) -> Result<(), String> {
        Ok(())
    }

    pub fn prewarm(_window: &WebviewWindow, _on: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn debug(_window: &WebviewWindow) -> String {
        String::new()
    }
}

pub use imp::{debug, finish, prewarm, redraw_shadow, set_alpha};
