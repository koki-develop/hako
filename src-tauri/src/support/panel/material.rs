//! The material behind the page of a panel, which only macOS has: which one it
//! is, and finishing the panel to it.

/// The material behind the page, which `tauri.conf.json` asks for and Tauri
/// puts there as it makes the window. Linux has none.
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
    use objc2::runtime::{AnyClass, NSObjectProtocol};
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSAutoresizingMaskOptions,
        NSColor, NSGlassEffectView, NSView, NSWindowOrderingMode,
    };
    use objc2_foundation::NSArray;

    use super::Material;
    use crate::support::panel::Panel;

    /// Tells which material is behind the page, and puts it in a view of its own,
    /// the body of the panel, which clips it to rounded corners: the glass leaves
    /// them square for the shadow. The page is not in it, and can draw where the
    /// panel is taller than its body. With Liquid Glass, it tints the glass by
    /// `tint` toward black in dark mode and
    /// toward white in light mode: on its own the glass takes the brightness of
    /// what is behind it, and the text on it would not read over a page of the
    /// other brightness. macOS has the glass follow what is behind it only
    /// while the window is as tall as the input alone, and the glass keeps what
    /// it followed when the window grows: the launcher shows at its full
    /// height, so its glass follows the desktop only once text that an input
    /// method is composing finds nothing.
    pub fn finish(panel: Panel, radius: f64, tint: f64) -> Result<Material, String> {
        let content = panel.content()?;
        let subviews = content.subviews();
        // The class is looked up by its name first: where macOS does not have
        // it, naming it as a type would stop Hako.
        let glass = AnyClass::get(c"NSGlassEffectView").and_then(|_| {
            subviews
                .iter()
                .find_map(|view| view.downcast::<NSGlassEffectView>().ok())
        });
        if let Some(glass) = glass {
            glass.setTintColor(Some(&self::tint(tint)));
            panel.set_body(body(&content, &glass, radius)?)?;
            return Ok(Material::LiquidGlass);
        }
        let hud = AnyClass::get(c"NSVisualEffectView")
            .and_then(|class| subviews.iter().find(|view| view.isKindOfClass(class)));
        if let Some(hud) = hud {
            panel.set_body(body(&content, &hud, radius)?)?;
            return Ok(Material::Hud);
        }
        Ok(Material::None)
    }

    /// Moves the material into a view that clips it, as large as the panel is now
    /// and behind the page. The panel sizes the view from here on.
    fn body(content: &NSView, material: &NSView, radius: f64) -> Result<Retained<NSView>, String> {
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let body = NSView::initWithFrame(NSView::alloc(mtm), content.bounds());
        body.setWantsLayer(true);
        let layer = body.layer().ok_or("the body of the panel has no layer")?;
        layer.setCornerRadius(radius);
        layer.setMasksToBounds(true);
        body.setAutoresizingMask(NSAutoresizingMaskOptions::ViewNotSizable);
        content.addSubview_positioned_relativeTo(&body, NSWindowOrderingMode::Below, None);
        material.setFrame(body.bounds());
        material.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        body.addSubview(material);
        Ok(body)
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
    use super::Material;
    use crate::support::panel::Panel;

    pub fn finish(_panel: Panel, _radius: f64, _tint: f64) -> Result<Material, String> {
        Ok(Material::None)
    }
}

pub use imp::finish;
