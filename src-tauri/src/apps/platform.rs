//! What only macOS can do for the apps: the name the Finder shows for one,
//! its icon in an appearance, hearing that the icon style changed, launching
//! one, telling which run, quitting one, and bringing one to the front.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::{Path, PathBuf};
    use std::ptr::NonNull;
    use std::sync::Mutex;

    use block2::RcBlock;
    use objc2_app_kit::{
        NSApplicationActivationOptions, NSRunningApplication, NSWorkspace,
        NSWorkspaceOpenConfiguration,
    };
    use objc2_foundation::{
        NSError, NSFileManager, NSNotification, NSOperationQueue, NSString, NSURL,
    };

    use super::super::running::Process;
    use crate::icon::{Appearance, IN_A_ROW, png_of};

    /// What AppKit posts on the notification centre of `NSWorkspace` when the
    /// icon style changes in System Settings. The SDK does not declare it, so
    /// it is named by its value, which is its name: a symbol that is gone
    /// would stop Hako from starting, while a name that is gone only goes
    /// unheard.
    const ICON_STYLE_CHANGED: &str = "NSWorkspaceIconAppearanceConfigurationDidChangeNotification";

    /// The name the Finder shows, in Hako's language.
    pub fn display_name(path: &Path) -> String {
        NSFileManager::defaultManager()
            .displayNameAtPath(&NSString::from_str(&path.to_string_lossy()))
            .to_string()
    }

    /// The icon the Finder shows, in the icon style set now and drawn in
    /// `appearance`, as a square PNG as large as
    /// [`IN_A_ROW`]. An app without an
    /// icon of its own gets the one macOS gives any such app.
    pub fn icon_png(path: &Path, appearance: Appearance) -> Option<Vec<u8>> {
        let icon = NSWorkspace::sharedWorkspace()
            .iconForFile(&NSString::from_str(&path.to_string_lossy()));
        png_of(&icon, appearance, IN_A_ROW)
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

    /// The apps that run. Called on the main thread, as AppKit brings what it
    /// says of them up to date between two turns of its loop. One without a
    /// process is not among them: macOS lists an app on after it stopped it by
    /// itself to save memory, and there is nothing left to quit.
    pub fn running() -> Vec<Process> {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| app.processIdentifier() > 0)
            .map(|app| Process {
                id: app.processIdentifier(),
                place: app.bundleURL().and_then(|url| path_of(&url)),
                identifier: app.bundleIdentifier().map(|text| text.to_string()),
            })
            .collect()
    }

    /// Where the apps with `identifier` are on this Mac, as far as macOS has seen
    /// them.
    pub fn places(identifier: &str) -> Vec<PathBuf> {
        NSWorkspace::sharedWorkspace()
            .URLsForApplicationsWithBundleIdentifier(&NSString::from_str(identifier))
            .iter()
            .filter_map(|url| path_of(&url))
            .collect()
    }

    fn path_of(url: &NSURL) -> Option<PathBuf> {
        url.path().map(|path| PathBuf::from(path.to_string()))
    }

    /// Asks the app that runs as `process` to quit, as Command+Q does, or has
    /// macOS stop it at once. Whether it was asked: one that is gone already
    /// needs no asking.
    pub fn quit(process: i32, by_force: bool) -> bool {
        let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(process)
        else {
            return true;
        };
        let asked = if by_force {
            app.forceTerminate()
        } else {
            app.terminate()
        };
        asked || app.isTerminated()
    }

    /// The process of the app in front. Called on the main thread, as `running` is.
    pub fn in_front() -> Option<i32> {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| app.processIdentifier())
    }

    /// Asks macOS to bring the app that runs as `process` to the front, if it still
    /// does. The app is not opened for this, as one that quits just now would start
    /// again.
    pub fn bring_forward(process: i32) {
        let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(process)
        else {
            return;
        };
        // Whether macOS took the request, not whether it brings the app there.
        let taken = app.activateWithOptions(NSApplicationActivationOptions::empty());
        log::info!("process {process} did not quit, asked to be in front: {taken}");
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
    use std::path::{Path, PathBuf};

    use super::super::running::Process;
    use crate::icon::Appearance;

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

    pub fn running() -> Vec<Process> {
        Vec::new()
    }

    pub fn places(_identifier: &str) -> Vec<PathBuf> {
        Vec::new()
    }

    pub fn quit(_process: i32, _by_force: bool) -> bool {
        false
    }

    pub fn in_front() -> Option<i32> {
        None
    }

    pub fn bring_forward(_process: i32) {}
}

pub use imp::{
    bring_forward, display_name, icon_png, in_front, on_icon_style_change, open, places, quit,
    running,
};

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::{Duration, Instant, SystemTime};

    use super::*;
    use crate::icon::testing::png_size;
    use crate::icon::{Appearance, with_pool};
    use crate::testing::Folder;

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

    #[test]
    fn opens_an_app() {
        let folder = Folder::new();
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
        let folder = Folder::new();
        let gone = folder.join("Gone.app");

        let error = opened(&gone).expect_err("no app to open");

        assert!(
            error.starts_with(&format!("macOS could not open {}", gone.display())),
            "{error}"
        );
        assert!(!error.contains('\n'), "{error}");
    }
}
