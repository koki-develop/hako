//! What only the system can do for the end of Hako.

pub use imp::hold_up_the_dock;

/// Ends this process now, without what each library left to do at its end.
pub fn end_at_once(code: i32) -> ! {
    // SAFETY: it takes any code, and nothing of the process runs after it.
    unsafe { libc::_exit(code) }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_char;
    use std::mem;
    use std::sync::OnceLock;

    use objc2::ffi::class_addMethod;
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::{NSApplication, NSApplicationTerminateReply, NSRunningApplication};
    use objc2_core_services::{kAEQuitReason, keySenderPIDAttr};
    use objc2_foundation::{NSAppleEventManager, ns_string};

    static ASKS: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

    /// Has `asks` run in the place of the end of Hako when the user chooses to quit in the
    /// Dock, or with Q while they switch apps, which the Dock does too. Every other end goes
    /// ahead: one that is refused stops the user from logging out. Tauri has no way to do
    /// this. On the main thread, once.
    pub fn hold_up_the_dock(asks: impl Fn() + Send + Sync + 'static) -> Result<(), &'static str> {
        let main = MainThreadMarker::new().ok_or("not on the main thread")?;
        let delegate = NSApplication::sharedApplication(main).delegate();
        let delegate = delegate.ok_or("the app has no delegate")?;
        if ASKS.set(Box::new(asks)).is_err() {
            return Err("it is held up already");
        }
        let object: &AnyObject = (*delegate).as_ref();
        let class: *const AnyClass = object.class();
        type ShouldTerminate =
            extern "C-unwind" fn(&AnyObject, Sel, *const AnyObject) -> NSApplicationTerminateReply;
        const TYPES: *const c_char = c"Q@:@".as_ptr();
        // SAFETY: the function is what macOS calls it as, and has the types of that. The class
        // is there as long as Hako is, and the method is new to it, or this adds nothing.
        let added = unsafe {
            let imp = mem::transmute::<ShouldTerminate, Imp>(should_terminate);
            let name = sel!(applicationShouldTerminate:);
            class_addMethod(class.cast_mut(), name, imp, TYPES)
        };
        if !added.as_bool() {
            return Err("the delegate has a say of its own");
        }
        // macOS looks up what a delegate can do only as it gets it.
        let app = NSApplication::sharedApplication(main);
        app.setDelegate(None);
        app.setDelegate(Some(&delegate));
        Ok(())
    }

    extern "C-unwind" fn should_terminate(
        _: &AnyObject,
        _: Sel,
        _: *const AnyObject,
    ) -> NSApplicationTerminateReply {
        match ASKS.get().filter(|_| is_from_the_dock()) {
            Some(asks) => {
                asks();
                NSApplicationTerminateReply::TerminateCancel
            }
            None => NSApplicationTerminateReply::TerminateNow,
        }
    }

    /// Whether the user chose it there, going by the event that is at hand. One with a reason
    /// is of the end of the session, whoever sends it.
    fn is_from_the_dock() -> bool {
        let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
            return false;
        };
        if event.attributeDescriptorForKeyword(kAEQuitReason).is_some() {
            return false;
        }
        event
            .attributeDescriptorForKeyword(keySenderPIDAttr)
            .and_then(|sender| {
                NSRunningApplication::runningApplicationWithProcessIdentifier(sender.int32Value())
            })
            .and_then(|sender| sender.bundleIdentifier())
            .is_some_and(|sender| *sender == *ns_string!("com.apple.dock"))
    }
}

/// Linux builds are for checking and testing the code, and have no Dock.
#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn hold_up_the_dock(_: impl Fn() + Send + Sync + 'static) -> Result<(), &'static str> {
        Ok(())
    }
}
