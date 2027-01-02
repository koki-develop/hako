//! What only macOS can do for the clipboard history: looking at the clipboard
//! every now and then, and telling which app is in front and what one is
//! called.

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::Cell;
    use std::ptr::NonNull;
    use std::sync::Mutex;
    use std::time::Duration;

    use block2::RcBlock;
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{
        NSRunningApplication, NSWorkspace, NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::{
        NSActivityOptions, NSFileManager, NSProcessInfo, NSRunLoop, NSRunLoopCommonModes, NSString,
        NSTimer,
    };
    use objc2_uniform_type_identifiers::{UTType, UTTypeData, UTTypeDirectory, UTTypeFolder};

    use crate::features::clipboard::lock;
    use crate::features::clipboard::pictures::Icon;
    use crate::support::icon::png_of;
    use crate::support::system::Hearing;

    /// The identifier of the app in front. Called on the main thread.
    pub fn in_front() -> Option<String> {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app| identifier(&app))
    }

    /// The icon macOS has for a kind of file, as a PNG.
    pub fn icon_png(icon: &Icon) -> Option<Vec<u8>> {
        // The page asks for several at once, and only one thread at a time may draw
        // an image, which can be the same for each.
        static DRAWING: Mutex<()> = Mutex::new(());
        let _drawing = lock(&DRAWING);

        // SAFETY: these are constants of the framework.
        let (any, conforms_to) = unsafe {
            if icon.is_folder {
                (UTTypeFolder, UTTypeDirectory)
            } else {
                (UTTypeData, UTTypeData)
            }
        };
        let kind = UTType::typeWithFilenameExtension_conformingToType(
            &NSString::from_str(&icon.extension),
            conforms_to,
        );
        // A kind that no app on this Mac knows is not declared, and has the icon of
        // a file that could be anything. A folder with such a name is one still.
        let kind = kind.filter(|kind| kind.isDeclared());
        let image =
            NSWorkspace::sharedWorkspace().iconForContentType(kind.as_deref().unwrap_or(any));
        png_of(&image, icon.appearance, icon.side)
    }

    /// The name the Finder shows for the app with a bundle identifier, or `None`
    /// when no such app is on this Mac.
    pub fn app_name(identifier: &str) -> Option<String> {
        autoreleasepool(|_| {
            let app = NSWorkspace::sharedWorkspace()
                .URLForApplicationWithBundleIdentifier(&NSString::from_str(identifier))?;
            let name = NSFileManager::defaultManager()
                .displayNameAtPath(&*app.path()?)
                .to_string();
            // The Finder can be set to show it.
            Some(name.strip_suffix(".app").unwrap_or(&name).to_owned())
        })
    }

    fn identifier(app: &NSRunningApplication) -> Option<String> {
        app.bundleIdentifier()
            .map(|identifier| identifier.to_string())
    }

    /// Calls `look` about every `interval`, and `came_to_front` with the
    /// identifier of each app that comes to the front, both on the main thread
    /// and until `look` says not to go on. Called on the main thread.
    pub fn follow(
        interval: Duration,
        look: impl Fn() -> bool + Send + Sync + 'static,
        came_to_front: impl Fn(Option<String>) + Send + Sync + 'static,
    ) {
        // Without it, macOS puts off the timer of an app that shows nothing for
        // long (App Nap). The Mac still sleeps when nobody uses it.
        let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
            &NSString::from_str("Following what is copied"),
        );
        // SAFETY: the name is a constant of AppKit.
        let in_front = unsafe { NSWorkspaceDidActivateApplicationNotification };
        let hearing = Hearing::of_apps(in_front, move |app| {
            came_to_front(app.and_then(|app| identifier(&app)));
        });
        let hearing = Cell::new(Some(hearing));

        let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
            if look() {
                return;
            }
            drop(hearing.take());
            // SAFETY: this is what began the activity, and the timer lives until the
            // block returns. Both end on the main thread, where they began. The timer
            // comes last, as it lets go of this block, which has the activity.
            unsafe {
                NSProcessInfo::processInfo().endActivity(&activity);
                timer.as_ref().invalidate();
            }
        });
        let interval = interval.as_secs_f64();
        // SAFETY: the block need not be Send, as it is made on the main thread,
        // and the run loop of that thread runs it and lets go of it. The mode
        // is a constant of Foundation; with it, the timer goes on while a menu
        // is open. The run loop keeps the timer.
        unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(interval, true, &block);
            // Lets macOS wake up for several timers at once.
            timer.setTolerance(interval / 10.0);
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::support::icon::Appearance;
        use crate::support::icon::testing::png_size;

        fn icon(place: &str) -> Vec<u8> {
            let name = place.trim_end_matches('/');
            let icon = Icon::of(place, name, Appearance::Light);
            icon_png(&icon).expect("an icon")
        }

        #[test]
        fn gives_the_icon_of_a_kind_of_file_by_its_name() {
            let (file, folder) = (icon("file"), icon("folder/"));
            assert_ne!(file, folder);
            assert_eq!(png_size(&file), (56, 56));
            // Nobody declares these.
            assert_eq!(icon("file.hako-nothing"), file);
            assert_eq!(icon("folder.hako-nothing/"), folder);
            for known in ["a.pdf", "a.png", "a.zip", "Hako.app/"] {
                assert_ne!(icon(known), file, "{known}");
                assert_ne!(icon(known), folder, "{known}");
            }
            // A folder can have the name of a file.
            assert_eq!(icon("a.pdf/"), folder);
        }

        #[test]
        fn names_an_app_by_its_identifier() {
            assert_eq!(
                app_name("com.apple.finder").as_deref(),
                Some("Finder"),
                "the runner of CI is in English"
            );
            assert_eq!(app_name("me.koki.hako.nothing"), None);
        }
    }
}

// Linux has no clipboard Hako could follow.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::time::Duration;

    use crate::features::clipboard::pictures::Icon;

    pub fn in_front() -> Option<String> {
        None
    }

    pub fn icon_png(_icon: &Icon) -> Option<Vec<u8>> {
        None
    }

    pub fn app_name(_identifier: &str) -> Option<String> {
        None
    }

    pub fn follow(
        _interval: Duration,
        _look: impl Fn() -> bool + Send + Sync + 'static,
        _came_to_front: impl Fn(Option<String>) + Send + Sync + 'static,
    ) {
    }
}

pub use imp::*;

/// Has the calling thread block signals as the ones macOS runs queued work on do.
#[cfg(test)]
pub fn block_every_signal() {
    // SAFETY: the set is filled before it is used, and only this thread blocks.
    unsafe {
        let mut all = std::mem::zeroed();
        libc::sigfillset(&mut all);
        libc::pthread_sigmask(libc::SIG_BLOCK, &all, std::ptr::null_mut());
    }
}
