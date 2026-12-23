//! What only macOS can do for the clipboard: the clipboard itself, looking at
//! it every now and then, telling which app is in front and what one is
//! called, and ending the process that reads.

use std::time::Duration;

#[cfg(target_os = "macos")]
mod imp {
    use std::path::PathBuf;
    use std::ptr::NonNull;
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::rc::autoreleasepool;
    use objc2::runtime::{NSObjectProtocol, ProtocolObject};
    use objc2::sel;
    use objc2_app_kit::{
        NSPasteboard, NSPasteboardAccessBehavior, NSPasteboardItem, NSPasteboardWriting,
        NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
        NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::{
        NSActivityOptions, NSArray, NSData, NSFileManager, NSNotification, NSOperationQueue,
        NSProcessInfo, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, NSURL,
    };
    use objc2_uniform_type_identifiers::{UTType, UTTypeData, UTTypeDirectory, UTTypeFolder};

    use crate::clipboard::pictures::Icon;
    use crate::clipboard::put::Put;
    use crate::clipboard::read::Board;
    use crate::clipboard::watch::Access;
    use crate::icon::png_of;

    /// The clipboard every app copies to. Reading what is in it belongs in the
    /// process that is there for it (`read.rs`); the count is no part of that,
    /// and is there at once.
    pub struct General;

    impl Board for General {
        fn count(&self) -> i64 {
            count()
        }

        fn forms(&self) -> Vec<Vec<String>> {
            autoreleasepool(|_| {
                NSPasteboard::generalPasteboard()
                    .pasteboardItems()
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| item.types().iter().map(|form| form.to_string()).collect())
                            .collect()
                    })
                    .unwrap_or_default()
            })
        }

        fn all_forms(&self) -> Vec<String> {
            autoreleasepool(|_| {
                NSPasteboard::generalPasteboard()
                    .types()
                    .map(|forms| forms.iter().map(|form| form.to_string()).collect())
                    .unwrap_or_default()
            })
        }

        fn path(&self, url: &str) -> Option<PathBuf> {
            autoreleasepool(|_| {
                NSURL::URLWithString(&NSString::from_str(url))?
                    .filePathURL()?
                    .path()
                    .map(|path| PathBuf::from(path.to_string()))
            })
        }

        fn data(&self, item: usize, form: &str) -> Option<Vec<u8>> {
            autoreleasepool(|_| {
                NSPasteboard::generalPasteboard()
                    .pasteboardItems()?
                    .iter()
                    .nth(item)?
                    .dataForType(&NSString::from_str(form))
                    .map(|data| data.to_vec())
            })
        }
    }

    /// The count of the clipboard. Called on the main thread, as nothing says
    /// that the clipboard may be used on another.
    pub fn count() -> i64 {
        NSPasteboard::generalPasteboard().changeCount() as i64
    }

    /// What macOS says of Hako reading the clipboard, which asks nobody. Called
    /// on the main thread.
    pub fn access() -> Access {
        let clipboard = NSPasteboard::generalPasteboard();
        // It came with macOS 15.4.
        if !clipboard.respondsToSelector(sel!(accessBehavior)) {
            return Access::NoSetting;
        }
        match clipboard.accessBehavior() {
            NSPasteboardAccessBehavior::AlwaysAllow => Access::AlwaysAllowed,
            NSPasteboardAccessBehavior::AlwaysDeny => Access::Denied,
            NSPasteboardAccessBehavior::Default => Access::NotAskedYet,
            _ => Access::Asks,
        }
    }

    /// Reads one form of what is on the clipboard, whatever it is, and lets it go.
    /// macOS asks for nothing when an app reads a form that is not there, such as
    /// the text of an image.
    pub fn read_any() {
        autoreleasepool(|_| {
            let clipboard = NSPasteboard::generalPasteboard();
            let form = clipboard.types().and_then(|forms| forms.firstObject());
            drop(form.and_then(|form| clipboard.dataForType(&form)));
        });
    }

    /// Puts something in the place of what is on the clipboard, and says whether it
    /// is all there. `cleared` gets the count the clipboard has from then on, also
    /// when it is not. Called on the main thread.
    pub fn put(what: &Put, cleared: impl FnOnce(i64)) -> bool {
        autoreleasepool(|_| put_on(&NSPasteboard::generalPasteboard(), what, cleared))
    }

    fn put_on(clipboard: &NSPasteboard, what: &Put, cleared: impl FnOnce(i64)) -> bool {
        let Some(objects) = objects_of(what) else {
            return false;
        };
        cleared(clipboard.clearContents() as i64);
        clipboard.writeObjects(&NSArray::from_retained_slice(&objects))
    }

    /// None when one of them cannot be made, so that nothing is left out silently.
    fn objects_of(what: &Put) -> Option<Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>>> {
        match what {
            Put::Contents(contents) => contents
                .chunk_by(|one, next| one.item == next.item)
                .map(|contents| {
                    let item = NSPasteboardItem::new();
                    contents
                        .iter()
                        .all(|content| {
                            item.setData_forType(
                                &NSData::with_bytes(&content.data),
                                &NSString::from_str(&content.form),
                            )
                        })
                        .then(|| ProtocolObject::from_retained(item))
                })
                .collect(),
            // As the Finder puts them there: macOS lets the app that gets one read
            // it, and adds the forms that older apps ask for.
            Put::Files(places) => places
                .iter()
                .map(|place| {
                    NSURL::URLWithString(&NSString::from_str(place))
                        .map(ProtocolObject::from_retained)
                })
                .collect(),
        }
    }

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
        let _drawing = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);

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
        let observer = observe(came_to_front);

        let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
            if look() {
                return;
            }
            // SAFETY: these are what began the observing and the activity, and
            // the timer lives until the block returns. All three end on the main
            // thread, where they began. The timer comes last, as it lets go of
            // this block, which has the other two.
            unsafe {
                NSWorkspace::sharedWorkspace()
                    .notificationCenter()
                    .removeObserver(observer.as_ref());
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

    /// Calls `came_to_front` as [`follow`] says, until what this gives is
    /// removed.
    fn observe(
        came_to_front: impl Fn(Option<String>) + Send + Sync + 'static,
    ) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
        let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
            // SAFETY: the notification lives until the block returns, and the
            // key is a constant of AppKit.
            let app = unsafe {
                notification
                    .as_ref()
                    .userInfo()
                    .and_then(|info| info.objectForKey(NSWorkspaceApplicationKey))
            };
            came_to_front(
                app.and_then(|app| app.downcast::<NSRunningApplication>().ok())
                    .and_then(|app| identifier(&app)),
            );
        });
        // SAFETY: no object is given, so none has the wrong type; the main
        // queue runs the block on the main thread; and the block is Send and
        // Sync, as it captures only `came_to_front`.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceDidActivateApplicationNotification),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                )
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::clipboard::files::BOOKMARK;
        use crate::clipboard::message::Content;
        use crate::icon::Appearance;
        use crate::icon::testing::png_size;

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

        fn content(item: usize, form: &str, data: &str) -> Content {
            Content {
                item,
                form: form.to_owned(),
                data: data.as_bytes().to_owned(),
            }
        }

        /// Puts it on a clipboard no other app has, and gives the forms and the data
        /// of each item there.
        fn read_back(what: &Put) -> Vec<Vec<(String, Vec<u8>)>> {
            let clipboard = NSPasteboard::pasteboardWithUniqueName();
            let mut count = None;
            assert!(put_on(&clipboard, what, |cleared| count = Some(cleared)));
            assert_eq!(count, Some(clipboard.changeCount() as i64));
            let items = clipboard.pasteboardItems().expect("items");
            items
                .iter()
                .map(|item| {
                    let data = |form: &NSString| item.dataForType(form).map(|data| data.to_vec());
                    item.types()
                        .iter()
                        .map(|form| (form.to_string(), data(&form).unwrap_or_default()))
                        .collect()
                })
                .collect()
        }

        #[test]
        fn puts_each_item_with_its_forms_in_their_order() {
            let contents = vec![
                content(0, "public.rtf", "{\\rtf1 one}"),
                content(0, "public.utf8-plain-text", "one"),
                content(1, "public.utf8-plain-text", "two"),
            ];
            let kept = |item: usize| {
                let of_item = contents.iter().filter(move |content| content.item == item);
                of_item
                    .map(|content| (content.form.clone(), content.data.clone()))
                    .collect::<Vec<_>>()
            };
            let expected = vec![kept(0), kept(1)];
            let mut read = read_back(&Put::Contents(contents));
            // macOS adds other forms of the text.
            for (forms, put) in read.iter_mut().zip(&expected) {
                forms.retain(|(form, _)| put.iter().any(|(name, _)| name == form));
            }
            assert_eq!(read, expected);
        }

        #[test]
        fn puts_each_file_as_an_item_of_its_own() {
            let files = ["file:///tmp/one.txt", "file:///tmp/%E8%A6%8B.txt"];
            let read = read_back(&Put::Files(files.map(str::to_owned).to_vec()));
            assert_eq!(read.len(), files.len());
            for (forms, file) in read.iter().zip(files) {
                let url = forms.iter().find(|(form, _)| form == "public.file-url");
                assert_eq!(url.map(|(_, data)| data.as_slice()), Some(file.as_bytes()));
                assert!(!forms.iter().any(|(form, _)| form == BOOKMARK));
            }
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
    use std::path::PathBuf;
    use std::time::Duration;

    use crate::clipboard::pictures::Icon;
    use crate::clipboard::put::Put;
    use crate::clipboard::read::Board;
    use crate::clipboard::watch::Access;

    pub struct General;

    impl Board for General {
        fn count(&self) -> i64 {
            0
        }

        fn forms(&self) -> Vec<Vec<String>> {
            Vec::new()
        }

        fn all_forms(&self) -> Vec<String> {
            Vec::new()
        }

        fn path(&self, _url: &str) -> Option<PathBuf> {
            None
        }

        fn data(&self, _item: usize, _form: &str) -> Option<Vec<u8>> {
            None
        }
    }

    pub fn count() -> i64 {
        0
    }

    pub fn access() -> Access {
        Access::NoSetting
    }

    pub fn read_any() {}

    pub fn put(_what: &Put, _cleared: impl FnOnce(i64)) -> bool {
        false
    }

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

/// Has the system end this process that long from now, whatever it waits for by
/// then: a thread of its own could not end one that hangs in macOS cleanly.
pub fn end_this_process_after(limit: Duration) {
    let seconds = libc::c_uint::try_from(limit.as_secs()).unwrap_or(libc::c_uint::MAX);
    // SAFETY: the set is emptied before it is used, and nothing here handles
    // the signal, which ends the process.
    unsafe {
        // The process has what the thread that started it blocks, and the ones
        // macOS runs queued work on block this too.
        let mut signal = std::mem::zeroed();
        libc::sigemptyset(&mut signal);
        libc::sigaddset(&mut signal, libc::SIGALRM);
        libc::pthread_sigmask(libc::SIG_UNBLOCK, &signal, std::ptr::null_mut());
        libc::alarm(seconds);
    }
}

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
