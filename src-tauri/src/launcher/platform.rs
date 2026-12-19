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
    /// the shadow, and tints the glass toward black by `dark_tint` in dark
    /// mode, so that text on it stays readable over a white page.
    pub fn finish(window: &WebviewWindow, radius: f64, dark_tint: f64) -> Result<Material, String> {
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
            diagnose(&ns_window, &glass, "finish");
            clip(&content, radius)?;
            glass.setTintColor(Some(&tint(dark_tint)));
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
    #[allow(clippy::collapsible_if)]
    pub fn redraw_shadow(window: &WebviewWindow) -> Result<(), String> {
        let ns_window = ns_window(window)?;
        if let Some(content) = ns_window.contentView() {
            if AnyClass::get(c"NSGlassEffectView").is_some() {
                if let Some(glass) = content
                    .subviews()
                    .iter()
                    .find_map(|view| view.downcast::<NSGlassEffectView>().ok())
                {
                    diagnose(&ns_window, &glass, "shown or resized");
                }
            }
        }
        ns_window.invalidateShadow();
        let object: &NSObject = &ns_window;
        // SAFETY: `invalidateShadow` is a method of NSWindow that takes no
        // argument, and nothing is passed. The run loop keeps the window until
        // it calls it.
        unsafe { object.performSelector_withObject_afterDelay(sel!(invalidateShadow), None, 0.0) };
        Ok(())
    }

    // TEMPORARY: what the glass and its window are, to find why the glass lets
    // a black desktop through in light mode.
    fn diagnose(ns_window: &NSWindow, glass: &NSGlassEffectView, when: &str) {
        use objc2_app_kit::{NSAppearanceCustomization, NSApplication};
        let mtm = MainThreadMarker::new().expect("main thread");
        let app = NSApplication::sharedApplication(mtm);
        let names = |view: &NSView| {
            view.subviews()
                .iter()
                .map(|v| v.class().name().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(",")
        };
        log::info!(
            "diagnose {when}: level {} opaque {} alpha {} window appearance {:?} window effective {} glass effective {} glass appearance {:?} style {} glass alpha {} hidden {} glass frame {:?} app active {} app effective {} content {} glass content {:?}",
            ns_window.level(),
            ns_window.isOpaque(),
            ns_window.alphaValue(),
            ns_window.appearance().map(|a| a.name().to_string()),
            ns_window.effectiveAppearance().name(),
            glass.effectiveAppearance().name(),
            glass.appearance().map(|a| a.name().to_string()),
            glass.style().0,
            glass.alphaValue(),
            glass.isHidden(),
            glass.frame(),
            app.isActive(),
            app.effectiveAppearance().name(),
            ns_window
                .contentView()
                .map(|c| names(&c))
                .unwrap_or_default(),
            glass
                .contentView()
                .map(|c| c.class().name().to_string_lossy().into_owned()),
        );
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

    /// Black at `dark` in dark mode, and nothing in light mode. macOS asks
    /// again each time the appearance changes, and the dark appearance with
    /// more contrast counts as dark.
    fn tint(dark: f64) -> Retained<NSColor> {
        let dark = NSColor::colorWithWhite_alpha(0.0, dark);
        let light = NSColor::clearColor();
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

    pub fn finish(
        _window: &WebviewWindow,
        _radius: f64,
        _dark_tint: f64,
    ) -> Result<Material, String> {
        Ok(Material::None)
    }

    pub fn redraw_shadow(_window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }
}

pub use imp::{finish, redraw_shadow};
