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
    {
        macos::a_panel_in_sight_gets_the_keyboard_as_another_hides();
        macos::a_panel_out_of_sight_gets_no_keyboard_as_another_hides();
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::{NSDate, NSRunLoop};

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

    /// Makes the two panels, once.
    fn made() {
        thread_local! {
            static MADE: () = {
                let mtm = MainThreadMarker::new().expect("the main thread");
                // As Hako is: an app without a Dock icon.
                NSApplication::sharedApplication(mtm)
                    .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
                for panel in [BEHIND, IN_FRONT] {
                    panel.make_empty(|_| {}).expect("a panel");
                    panel.set_size(300.0, 200.0).expect("a size");
                }
            };
        }
        MADE.with(|()| {});
    }

    /// Lets AppKit do what it does after the windows changed.
    fn settle() {
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.3));
    }

    /// What the other test stands on: AppKit hands the keyboard to the panel behind.
    pub fn a_panel_in_sight_gets_the_keyboard_as_another_hides() {
        made();
        BEHIND.show().expect("shown");
        IN_FRONT.show().expect("shown");
        settle();
        assert_eq!(IN_FRONT.has_keyboard(), Ok(true));
        assert_eq!(BEHIND.has_keyboard(), Ok(false));

        IN_FRONT.hide().expect("hidden");
        settle();
        assert_eq!(
            BEHIND.has_keyboard(),
            Ok(true),
            "the panel in sight got no keyboard"
        );
        BEHIND.hide().expect("hidden");
        settle();
    }

    /// As when the list of windows hides while the launcher is on the screen out of
    /// sight, for its page to draw for the first time.
    pub fn a_panel_out_of_sight_gets_no_keyboard_as_another_hides() {
        made();
        BEHIND.show_unseen().expect("out of sight");
        IN_FRONT.show().expect("shown");
        settle();
        assert_eq!(IN_FRONT.has_keyboard(), Ok(true));

        IN_FRONT.hide().expect("hidden");
        settle();
        assert_eq!(
            BEHIND.has_keyboard(),
            Ok(false),
            "the panel out of sight has the keyboard"
        );

        BEHIND.show().expect("shown");
        settle();
        assert_eq!(
            BEHIND.has_keyboard(),
            Ok(true),
            "the panel has no keyboard once it shows"
        );
        BEHIND.hide().expect("hidden");
    }
}
