//! What only macOS can do for the launcher window: tell which material the
//! window effect put behind the page, finish the window to it, put it on the
//! screen out of sight for its page to draw, and tell which version of macOS
//! it runs on.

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
    use objc2_foundation::{NSArray, NSObjectNSDelayedPerforming, NSProcessInfo};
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

    /// Puts the window in front of the others but out of sight: clear, letting
    /// clicks through, and without the keyboard or bringing Hako forward, so
    /// that its webview draws without anyone seeing it.
    pub fn show_unseen(window: &WebviewWindow) -> Result<(), String> {
        let ns_window = ns_window(window)?;
        ns_window.setAlphaValue(0.0);
        ns_window.setIgnoresMouseEvents(true);
        ns_window.orderFrontRegardless();
        Ok(())
    }

    /// Takes the window off the screen and gives it back what `show_unseen`
    /// took, so that it shows as any other time.
    pub fn hide_unseen(window: &WebviewWindow) -> Result<(), String> {
        let ns_window = ns_window(window)?;
        ns_window.orderOut(None);
        ns_window.setIgnoresMouseEvents(false);
        ns_window.setAlphaValue(1.0);
        Ok(())
    }

    objc2::define_class!(
        #[unsafe(super(objc2_app_kit::NSPanel, NSWindow, objc2_app_kit::NSResponder, NSObject))]
        #[thread_kind = objc2::MainThreadOnly]
        #[name = "HakoLauncherPanel"]
        struct LauncherPanel;

        impl LauncherPanel {
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key_window(&self) -> bool {
                true
            }
            #[unsafe(method(canBecomeMainWindow))]
            fn can_become_main_window(&self) -> bool {
                false
            }
        }
    );

    pub fn become_panel(window: &WebviewWindow, tag: bool) -> Result<String, String> {
        use objc2::ClassType;
        let ns_window = ns_window(window)?;
        let object: &objc2::runtime::AnyObject = &ns_window;
        let before = object.class();
        let ours = LauncherPanel::class();
        let said = format!(
            "class {:?} size {}, super {:?}, NSWindow {}, NSPanel {}, ours {}",
            before.name(),
            before.instance_size(),
            before.superclass().map(|class| class.name().to_owned()),
            NSWindow::class().instance_size(),
            objc2_app_kit::NSPanel::class().instance_size(),
            ours.instance_size()
        );
        // SAFETY: probe.
        unsafe { objc2::runtime::AnyObject::set_class(object, ours) };
        ns_window.setStyleMask(
            ns_window.styleMask() | objc2_app_kit::NSWindowStyleMask::NonactivatingPanel,
        );
        if tag {
            let _: () = unsafe { objc2::msg_send![&*ns_window, _setPreventsActivation: true] };
        }
        Ok(format!("{said}; mask {:?}", ns_window.styleMask()))
    }

    static FRONT: std::sync::Mutex<i32> = std::sync::Mutex::new(0);

    pub fn remember_front() {
        let front = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication();
        let pid = front.map_or(0, |app| app.processIdentifier());
        if pid != std::process::id() as i32 {
            *FRONT.lock().unwrap() = pid;
        } else {
            *FRONT.lock().unwrap() = 0;
        }
        log::info!("PROBE front was {pid}");
    }

    pub fn activate_remembered() {
        let mtm = MainThreadMarker::new().unwrap();
        let pid = *FRONT.lock().unwrap();
        let Some(app) =
            objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        else {
            log::info!("PROBE nothing to activate");
            return;
        };
        let ours = objc2_app_kit::NSApplication::sharedApplication(mtm);
        ours.yieldActivationToApplication(&app);
        let done = app.activateWithOptions(objc2_app_kit::NSApplicationActivationOptions(0));
        log::info!("PROBE activated {pid}: {done}");
    }

    /// The major version of macOS Hako runs on.
    pub fn macos_version() -> u64 {
        let major = NSProcessInfo::processInfo()
            .operatingSystemVersion()
            .majorVersion;
        u64::try_from(major).unwrap_or(0)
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

    pub fn become_panel(_window: &WebviewWindow, _tag: bool) -> Result<String, String> {
        Ok(String::new())
    }
    pub fn remember_front() {}
    pub fn activate_remembered() {}

    pub fn redraw_shadow(_window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    pub fn show_unseen(_window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    pub fn hide_unseen(_window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    /// Linux is no version of macOS.
    pub fn macos_version() -> u64 {
        0
    }
}

pub use imp::{
    activate_remembered, become_panel, finish, hide_unseen, macos_version, redraw_shadow,
    remember_front, show_unseen,
};
