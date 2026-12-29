#[cfg(target_os = "macos")]
mod imp {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSScreen;
    use objc2_core_foundation::CGRect;

    use crate::support::placement::{Frame, Screen};

    /// The displays and what is left of each, on the main thread. Asked each time, as the
    /// Dock comes and goes.
    pub fn screens() -> Vec<Screen> {
        let Some(mtm) = MainThreadMarker::new() else {
            return Vec::new();
        };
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
}

/// Linux builds are for checking and testing the code, and have no displays.
#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::support::placement::Screen;

    pub fn screens() -> Vec<Screen> {
        Vec::new()
    }
}

pub use imp::screens;
