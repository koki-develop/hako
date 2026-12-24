//! Which panel of Hako has the keyboard once another one hides. AppKit asks for
//! the main thread, and Rust gives each test a thread of its own, so this is a
//! program and no `#[test]`.

#[path = "../src"]
#[expect(
    dead_code,
    unused_imports,
    reason = "Hako uses more of it than this does"
)]
mod hako {
    pub mod panel;
    pub mod placement;
    pub mod probe;
    pub mod system;
}

// Where the modules look for each other.
#[cfg(target_os = "macos")]
use hako::probe;
use hako::{panel, placement, system};

fn main() {
    #[cfg(target_os = "macos")]
    macos::run();
}

#[cfg(target_os = "macos")]
mod macos {
    use std::panic::catch_unwind;
    use std::process::exit;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::{NSDate, NSRunLoop, NSRunLoopCommonModes, NSTimer};

    use crate::panel::Panel;

    const BEHIND: Panel = Panel {
        label: "behind",
        above_floating: 2,
        takes_keyboard: true,
    };
    const IN_FRONT: Panel = Panel {
        label: "in front",
        above_floating: 3,
        takes_keyboard: true,
    };

    /// Runs the tests in an app that runs, as Hako does: AppKit hands no keyboard
    /// over in one that does not.
    pub fn run() {
        let mtm = MainThreadMarker::new().expect("the main thread");
        let app = NSApplication::sharedApplication(mtm);
        // As Hako is: an app without a Dock icon.
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let block = RcBlock::new(|_: std::ptr::NonNull<NSTimer>| {
            let passed = catch_unwind(|| {
                for panel in [BEHIND, IN_FRONT] {
                    panel.make_empty(|_| {}).expect("a panel");
                    panel.set_size(300.0, 200.0).expect("a size");
                }
                a_panel_in_sight_gets_the_keyboard_as_another_hides();
                a_panel_out_of_sight_gets_no_keyboard_as_another_hides();
            });
            exit(i32::from(passed.is_err()));
        });
        // SAFETY: the block need not be Send, as it is made on the main thread, and
        // the run loop of that thread runs it. The mode is a constant of Foundation.
        unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(0.0, false, &block);
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }
        app.run();
    }

    /// Lets AppKit do what it does after the windows changed.
    fn settle() {
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.3));
    }

    /// What the other test stands on: AppKit hands the keyboard to the panel behind.
    fn a_panel_in_sight_gets_the_keyboard_as_another_hides() {
        BEHIND.show().expect("shown");
        IN_FRONT.show().expect("shown");
        assert_eq!(IN_FRONT.has_keyboard(), Ok(true));
        assert_eq!(BEHIND.has_keyboard(), Ok(false));

        IN_FRONT.hide().expect("hidden");
        let at_once = BEHIND.has_keyboard();
        settle();
        assert_eq!(
            (at_once, BEHIND.has_keyboard()),
            (Ok(true), Ok(true)),
            "the panel in sight got no keyboard, at once and later"
        );
        BEHIND.hide().expect("hidden");
    }

    /// As when the list of windows hides while the launcher is on the screen out of
    /// sight, for its page to draw for the first time.
    fn a_panel_out_of_sight_gets_no_keyboard_as_another_hides() {
        BEHIND.show_unseen().expect("out of sight");
        IN_FRONT.show().expect("shown");
        assert_eq!(IN_FRONT.has_keyboard(), Ok(true));

        IN_FRONT.hide().expect("hidden");
        let at_once = BEHIND.has_keyboard();
        settle();
        assert_eq!(
            (at_once, BEHIND.has_keyboard()),
            (Ok(false), Ok(false)),
            "the panel out of sight has the keyboard, at once and later"
        );

        BEHIND.show().expect("shown");
        assert_eq!(
            BEHIND.has_keyboard(),
            Ok(true),
            "the panel has no keyboard once it shows"
        );
        BEHIND.hide().expect("hidden");
    }
}
