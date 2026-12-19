//! What only macOS can do for the apps: the name the Finder shows for one,
//! its icon, and opening one.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;

    use objc2::AllocAnyThread;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace,
        NSGraphicsContext, NSImageInterpolation, NSWorkspace,
    };
    use objc2_foundation::{
        NSDictionary, NSFileManager, NSInteger, NSPoint, NSRect, NSSize, NSString, NSURL,
    };

    /// The side of the icons made, in pixels: the 28 points a row shows one
    /// at, on a display with two pixels to a point.
    const ICON_PIXELS: NSInteger = 56;

    /// Runs `f` with an autorelease pool, which a thread of Hako's own has
    /// to provide for the objects macOS hands back.
    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        objc2::rc::autoreleasepool(|_| f())
    }

    /// The name the Finder shows, in Hako's language.
    pub fn display_name(path: &Path) -> String {
        NSFileManager::defaultManager()
            .displayNameAtPath(&NSString::from_str(&path.to_string_lossy()))
            .to_string()
    }

    /// The icon the Finder shows, as a square PNG of [`ICON_PIXELS`]. An app
    /// without an icon of its own gets the one macOS gives any such app.
    pub fn icon_png(path: &Path) -> Option<Vec<u8>> {
        let probe_start = std::time::Instant::now();
        let icon = NSWorkspace::sharedWorkspace()
            .iconForFile(&NSString::from_str(&path.to_string_lossy()));
        let probe_icon = probe_start.elapsed();
        // SAFETY: with no planes given, the bitmap allocates its own pixels,
        // and the other arguments describe pixels AppKit can draw into: red,
        // green, blue and alpha, 8 bits each. The name of the colour space is
        // a constant of AppKit.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                ICON_PIXELS,
                ICON_PIXELS,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                0,
                0,
            )
        }?;
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
        // Drawing goes to the context that is current on this thread.
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        context.setImageInterpolation(NSImageInterpolation::High);
        let side = ICON_PIXELS as f64;
        icon.drawInRect_fromRect_operation_fraction(
            NSRect::new(NSPoint::ZERO, NSSize::new(side, side)),
            // The whole icon.
            NSRect::ZERO,
            NSCompositingOperation::Copy,
            1.0,
        );
        context.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        let probe_draw = probe_start.elapsed();
        // SAFETY: no properties are given, so none has a value of the wrong
        // type.
        let png = unsafe {
            bitmap.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }?;
        eprintln!(
            "[probe] icon {:.1} ms, draw {:.1} ms, png {:.1} ms: {}",
            probe_icon.as_secs_f64() * 1000.0,
            (probe_draw - probe_icon).as_secs_f64() * 1000.0,
            (probe_start.elapsed() - probe_draw).as_secs_f64() * 1000.0,
            path.display()
        );
        Some(png.to_vec())
    }

    pub fn open(path: &Path) -> Result<(), String> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(format!("macOS could not open {}", path.display()))
        }
    }
}

/// Linux builds are for checking and testing the code, so they name apps by
/// their file, have no icons and open nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        f()
    }

    pub fn display_name(path: &Path) -> String {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn icon_png(_path: &Path) -> Option<Vec<u8>> {
        None
    }

    pub fn open(path: &Path) -> Result<(), String> {
        Err(format!("opening {} works on macOS only", path.display()))
    }
}

pub use imp::{display_name, icon_png, open, with_pool};

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use super::*;
    use crate::apps::testing::TempFolder;

    /// The width and the height a PNG says it has.
    fn png_size(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (number(16), number(20))
    }

    /// An app macOS can run, which names no icon.
    fn make_app_without_icon(app: &Path) {
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(
            app.join("Contents/Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>run</string>
<key>CFBundleIdentifier</key><string>com.example.hako-test</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>"#,
        )
        .unwrap();
        let executable = app.join("Contents/MacOS/run");
        fs::write(&executable, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn icon(app: &Path) -> Vec<u8> {
        with_pool(|| icon_png(app)).expect("an icon")
    }

    #[test]
    fn makes_a_png_of_the_icon_of_an_app() {
        let png = icon(Path::new("/System/Applications/TextEdit.app"));

        // The 28 points a row shows an icon at, with two pixels to a point.
        assert_eq!(png_size(&png), (56, 56));
    }

    #[test]
    fn gives_apps_without_an_icon_the_same_picture_which_no_other_app_has() {
        let folder = TempFolder::new();
        make_app_without_icon(&folder.join("One.app"));
        make_app_without_icon(&folder.join("Two.app"));

        let one = icon(&folder.join("One.app"));
        let two = icon(&folder.join("Two.app"));

        assert_eq!(one, two);
        assert_ne!(one, icon(Path::new("/System/Applications/TextEdit.app")));
    }
}
