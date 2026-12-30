//! Keeps macOS from putting off the clock of the schedules while Hako shows nothing (App Nap).

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::Retained;
    use objc2::runtime::{NSObjectProtocol, ProtocolObject};
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    /// It lasts until this is dropped. The Mac still sleeps when nobody uses it.
    pub struct Awake(Retained<ProtocolObject<dyn NSObjectProtocol>>);

    impl Awake {
        pub fn new() -> Awake {
            Awake(
                NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                    NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
                    &NSString::from_str("Looking for what a Bot is to do now"),
                ),
            )
        }
    }

    impl Drop for Awake {
        fn drop(&mut self) {
            // SAFETY: this began the activity, and ends it once.
            unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    pub struct Awake;

    impl Awake {
        pub fn new() -> Awake {
            Awake
        }
    }
}

pub use imp::Awake;
