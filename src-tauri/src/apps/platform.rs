//! What only macOS can do for the apps: the name the Finder shows for one,
//! its icon in an appearance, hearing that the icon style changed, and
//! launching one.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;
    use std::ptr::NonNull;
    use std::sync::Mutex;

    use block2::{RcBlock, StackBlock};
    use objc2::AllocAnyThread;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageFileType,
        NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace, NSGraphicsContext,
        NSImage, NSImageInterpolation, NSRunningApplication, NSWorkspace,
        NSWorkspaceOpenConfiguration,
    };
    use objc2_foundation::{
        NSDictionary, NSError, NSFileManager, NSInteger, NSNotification, NSOperationQueue, NSPoint,
        NSRect, NSSize, NSString, NSURL,
    };

    use crate::apps::icons::Appearance;

    /// What AppKit posts on the notification centre of `NSWorkspace` when the
    /// icon style changes in System Settings. The SDK does not declare it, so
    /// it is named by its value, which is its name: a symbol that is gone
    /// would stop Hako from starting, while a name that is gone only goes
    /// unheard.
    const ICON_STYLE_CHANGED: &str = "NSWorkspaceIconAppearanceConfigurationDidChangeNotification";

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

    /// The icon the Finder shows, in the icon style set now and drawn in
    /// `appearance`, as a square PNG of [`ICON_PIXELS`]. An app without an
    /// icon of its own gets the one macOS gives any such app.
    pub fn icon_png(path: &Path, appearance: Appearance) -> Option<Vec<u8>> {
        let icon = NSWorkspace::sharedWorkspace()
            .iconForFile(&NSString::from_str(&path.to_string_lossy()));
        png_of(&icon, appearance)
    }

    /// `image` drawn in `appearance`, as a square PNG of [`ICON_PIXELS`].
    pub(super) fn png_of(image: &NSImage, appearance: Appearance) -> Option<Vec<u8>> {
        // SAFETY: the names of the appearances are constants of AppKit, set
        // before any code of Hako runs and never changed.
        let name = unsafe {
            match appearance {
                Appearance::Light => NSAppearanceNameAqua,
                Appearance::Dark => NSAppearanceNameDarkAqua,
            }
        };
        let appearance = NSAppearance::appearanceNamed(name)?;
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
        // An image picks what to draw by the appearance it is drawn in, and
        // a thread of Hako's own has none unless one is set.
        let draw = StackBlock::new(|| {
            image.drawInRect_fromRect_operation_fraction(
                NSRect::new(NSPoint::ZERO, NSSize::new(side, side)),
                // The whole image.
                NSRect::ZERO,
                NSCompositingOperation::Copy,
                1.0,
            );
        });
        appearance.performAsCurrentDrawingAppearance(&draw);
        context.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        // SAFETY: no properties are given, so none has a value of the wrong
        // type.
        let png = unsafe {
            bitmap.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }?;
        Some(png.to_vec())
    }

    /// Calls `changed` on the main thread each time macOS says the icon
    /// style changed. Called on the main thread.
    pub fn on_icon_style_change(changed: impl Fn() + Send + Sync + 'static) {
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

    /// Launches the app at `path` as an app, and hands `done` what macOS
    /// says of it once the launch is over. An app is never opened as a
    /// location (`openURL`, which `clippy.toml` forbids): macOS takes that for
    /// Hako changing the app, which App Management stops and tells the user
    /// about.
    pub fn open(path: &Path, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let shown = path.display().to_string();
        // AppKit calls the handler once, on a queue of its own, which is why
        // `done` has to be Send. It is taken out on that call.
        let done = Mutex::new(Some(done));
        let handler = RcBlock::new(
            move |launched: *mut NSRunningApplication, error: *mut NSError| {
                // SAFETY: AppKit passes null or an error that lives through
                // the call.
                let result = match unsafe { error.as_ref() } {
                    Some(error) => Err(format!(
                        "macOS could not open {shown}: {} ({} {})",
                        one_line(&error.localizedDescription().to_string()),
                        error.domain(),
                        error.code()
                    )),
                    None if launched.is_null() => Err(format!("macOS could not open {shown}")),
                    None => Ok(()),
                };
                if let Some(done) = done.lock().ok().and_then(|mut done| done.take()) {
                    done(result);
                }
            },
        );
        NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
            &url,
            &NSWorkspaceOpenConfiguration::configuration(),
            Some(&handler),
        );
    }

    /// The words of `text` on one line, as a line of the record holds them.
    fn one_line(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// Linux builds are for checking and testing the code, so they name apps by
/// their file, have no icons and open nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    use crate::apps::icons::Appearance;

    pub fn with_pool<R>(f: impl FnOnce() -> R) -> R {
        f()
    }

    pub fn display_name(path: &Path) -> String {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn icon_png(_path: &Path, _appearance: Appearance) -> Option<Vec<u8>> {
        None
    }

    /// Linux has no icon style, so it never changes.
    pub fn on_icon_style_change(_changed: impl Fn() + Send + Sync + 'static) {}

    pub fn open(path: &Path, done: impl FnOnce(Result<(), String>) + Send + 'static) {
        done(Err(format!(
            "opening {} works on macOS only",
            path.display()
        )))
    }
}

pub use imp::{display_name, icon_png, on_icon_style_change, open, with_pool};

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::{Duration, Instant, SystemTime};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::Bool;
    use objc2_app_kit::{NSColor, NSImage, NSRectFill};
    use objc2_foundation::{NSRect, NSSize};

    use super::imp::png_of;
    use super::*;
    use crate::apps::icons::Appearance;
    use crate::apps::testing::TempFolder;

    /// The width and the height a PNG says it has.
    fn png_size(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (number(16), number(20))
    }

    /// How long a test waits for macOS.
    const WAIT: Duration = Duration::from_secs(30);

    /// An app macOS can run, which names no icon and runs `script`. Its
    /// identifier is its own, so that macOS does not take it for another
    /// test's app.
    fn make_app(app: &Path, script: &str) {
        let folder = app.parent().unwrap().file_name().unwrap().to_string_lossy();
        let name = app.file_stem().unwrap().to_string_lossy();
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>run</string>
<key>CFBundleIdentifier</key><string>com.example.{folder}.{name}</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>"#
            ),
        )
        .unwrap();
        let executable = app.join("Contents/MacOS/run");
        fs::write(&executable, script).unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn make_app_without_icon(app: &Path) {
        make_app(app, "#!/bin/sh\n");
    }

    /// What macOS says of opening `path`.
    fn opened(path: &Path) -> Result<(), String> {
        let (done, said) = mpsc::channel();
        with_pool(|| {
            open(path, move |result| {
                let _ = done.send(result);
            });
        });
        said.recv_timeout(WAIT)
            .expect("macOS says whether it opened")
    }

    fn icon(app: &Path) -> Vec<u8> {
        with_pool(|| icon_png(app, Appearance::Light)).expect("an icon")
    }

    /// An image painted in the colour of labels, which is dark in the light
    /// appearance and light in the dark one, made anew each time: an image
    /// keeps what it was drawn as.
    fn label_coloured() -> Retained<NSImage> {
        let paint = RcBlock::new(|rect: NSRect| {
            NSColor::labelColor().set();
            NSRectFill(rect);
            Bool::YES
        });
        NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(28.0, 28.0), false, &paint)
    }

    #[test]
    fn makes_a_png_of_the_icon_of_an_app_in_either_appearance() {
        let app = Path::new("/System/Applications/TextEdit.app");
        for appearance in [Appearance::Light, Appearance::Dark] {
            let png = with_pool(|| icon_png(app, appearance)).expect("an icon");

            // The 28 points a row shows an icon at, with two pixels to a
            // point.
            assert_eq!(png_size(&png), (56, 56), "{appearance:?}");
        }
    }

    #[test]
    fn draws_on_a_thread_of_its_own_in_the_appearance_it_is_given() {
        // As the icons are, on a thread of Hako's own.
        let (light, dark) = std::thread::spawn(|| {
            with_pool(|| {
                (
                    png_of(&label_coloured(), Appearance::Light).expect("a picture"),
                    png_of(&label_coloured(), Appearance::Dark).expect("a picture"),
                )
            })
        })
        .join()
        .unwrap();

        assert_ne!(light, dark);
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

    #[test]
    fn gives_the_new_icon_once_the_folder_of_the_app_changes() {
        let folder = TempFolder::new();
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

    #[test]
    fn opens_an_app() {
        let folder = TempFolder::new();
        let ran = folder.join("ran");
        let app = folder.join("Marks.app");
        make_app(&app, &format!("#!/bin/sh\ntouch '{}'\n", ran.display()));

        assert_eq!(opened(&app), Ok(()));
        let asked = Instant::now();
        while !ran.exists() {
            assert!(asked.elapsed() < WAIT, "the app did not run");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn says_why_an_app_that_is_gone_could_not_be_opened() {
        let folder = TempFolder::new();
        let gone = folder.join("Gone.app");

        let error = opened(&gone).expect_err("no app to open");

        assert!(
            error.starts_with(&format!("macOS could not open {}", gone.display())),
            "{error}"
        );
        assert!(!error.contains('\n'), "{error}");
    }
}
