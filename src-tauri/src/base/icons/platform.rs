//! What only macOS can do for the icons of the launcher: the icon the Finder shows
//! in an appearance, and hearing that the icon style changed.

#[cfg(target_os = "macos")]
mod imp {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSNotification, NSOperationQueue, NSString};
    use objc2_uniform_type_identifiers::UTType;

    use crate::base::icons::Subject;
    use crate::support::icon::{Appearance, IN_A_ROW, png_of};

    /// What AppKit posts on the notification centre of `NSWorkspace` when the
    /// icon style changes in System Settings. The SDK does not declare it, so
    /// it is named by its value, which is its name: a symbol that is gone
    /// would stop Hako from starting, while a name that is gone only goes
    /// unheard.
    const ICON_STYLE_CHANGED: &str = "NSWorkspaceIconAppearanceConfigurationDidChangeNotification";

    /// The icon the Finder shows, in the icon style set now and drawn in
    /// `appearance`, as a square PNG as large as [`IN_A_ROW`]. An app without an
    /// icon of its own gets the one macOS gives any such app.
    pub fn icon_png(subject: &Subject, appearance: Appearance) -> Option<Vec<u8>> {
        let workspace = NSWorkspace::sharedWorkspace();
        let icon = match subject {
            Subject::File(path) => {
                workspace.iconForFile(&NSString::from_str(&path.to_string_lossy()))
            }
            Subject::Type(identifier) => workspace.iconForContentType(
                &*UTType::typeWithIdentifier(&NSString::from_str(identifier))?,
            ),
        };
        png_of(&icon, appearance, IN_A_ROW)
    }

    /// Calls `changed` on the main thread each time macOS says the icon
    /// style changed. Called on the main thread.
    pub fn on_style_change(changed: impl Fn() + Send + Sync + 'static) {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| changed());
        // SAFETY: no object is given, so none has the wrong type; the main
        // queue runs the block on the main thread, which `changed` may run
        // on as it may on any; and the block is Send and Sync, as it captures
        // only `changed`.
        unsafe {
            // The centre keeps the block for as long as Hako runs, which is
            // as long as it has to be heard, so the token that would stop it
            // is not kept.
            let _ = NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(&NSString::from_str(ICON_STYLE_CHANGED)),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                );
        }
    }
}

/// Linux has no icons, and no icon style that could change.
#[cfg(not(target_os = "macos"))]
mod imp {
    use crate::base::icons::Subject;
    use crate::support::icon::Appearance;

    pub fn icon_png(_subject: &Subject, _appearance: Appearance) -> Option<Vec<u8>> {
        None
    }

    pub fn on_style_change(_changed: impl Fn() + Send + Sync + 'static) {}
}

pub use imp::{icon_png, on_style_change};

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::base::icons::Subject;
    use crate::support::icon::testing::png_size;
    use crate::support::icon::{Appearance, with_pool};
    use crate::testing::{Folder, make_app};

    fn make_app_without_icon(app: &Path) {
        make_app(app, "#!/bin/sh\n");
    }

    fn icon(app: &Path) -> Vec<u8> {
        with_pool(|| icon_png(&Subject::File(app.to_owned()), Appearance::Light)).expect("an icon")
    }

    #[test]
    fn makes_a_png_of_the_icon_of_an_app_in_either_appearance() {
        let app = Path::new("/System/Applications/TextEdit.app");
        for appearance in [Appearance::Light, Appearance::Dark] {
            let png = with_pool(|| icon_png(&Subject::File(app.to_owned()), appearance))
                .expect("an icon");

            // The 28 points a row shows an icon at, with two pixels to a
            // point.
            assert_eq!(png_size(&png), (56, 56), "{appearance:?}");
        }
    }

    #[test]
    fn gives_apps_without_an_icon_the_same_picture_which_no_other_app_has() {
        let folder = Folder::new();
        make_app_without_icon(&folder.join("One.app"));
        make_app_without_icon(&folder.join("Two.app"));

        let one = icon(&folder.join("One.app"));
        let two = icon(&folder.join("Two.app"));

        assert_eq!(one, two);
        assert_ne!(one, icon(Path::new("/System/Applications/TextEdit.app")));
    }

    #[test]
    fn gives_the_new_icon_once_the_folder_of_the_app_changes() {
        let folder = Folder::new();
        let app = folder.join("Copied.app");
        // An app being copied: its Info.plist names an icon that is not
        // there yet.
        make_app_without_icon(&app);
        let info = app.join("Contents/Info.plist");
        let named = fs::read_to_string(&info).unwrap().replace(
            "</dict>",
            "<key>CFBundleIconFile</key><string>icon</string></dict>",
        );
        fs::write(&info, named).unwrap();
        let before = icon(&app);

        // The rest arrives, and the folder gets the time of the original.
        fs::create_dir_all(app.join("Contents/Resources")).unwrap();
        fs::copy(
            "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/AlertStopIcon.icns",
            app.join("Contents/Resources/icon.icns"),
        )
        .unwrap();
        fs::File::open(&app)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000))
            .unwrap();

        assert_ne!(icon(&app), before);
    }
}
