//! What macOS does with the windows of two apps made for it (`tests/target.swift`).
//! It is one test, as there is one screen, and it needs both permissions of the
//! switcher, which what a shell runs has on the Macs of CI.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use objc2::AllocAnyThread;
use objc2_app_kit::{NSBitmapImageRep, NSColorSpace};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGPreflightScreenCaptureAccess,
};
use objc2_foundation::NSData;

use super::seen::active_desktop;
use super::take::Takeable;
use super::watch::{Watching, watch_told};
use super::{Tap, bring, front_to_back, is_down, is_there, seen, takeable};
use crate::base::hotkey::key::{self, Hotkey};
use crate::features::switcher::keys::{Heard, Key};
use crate::features::switcher::order::{App, Id};
use crate::features::switcher::windows::{Window, windows};
use crate::testing::Folder;

const LONG: Duration = Duration::from_secs(20);

/// An app of the test, with what it wrote since it was last asked.
struct TestApp {
    child: Child,
    wrote: Receiver<String>,
}

impl TestApp {
    fn start(folder: &Folder, built: &Path, name: &str) -> TestApp {
        let app = folder.join(format!("{name}.app/Contents"));
        std::fs::create_dir_all(app.join("MacOS")).unwrap();
        std::fs::copy(built, app.join("MacOS").join(name)).unwrap();
        std::fs::write(
            app.join("Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>{name}</string>
<key>CFBundleIdentifier</key><string>com.example.switcher.{name}</string>
<key>CFBundleName</key><string>{name}</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>"#
            ),
        )
        .unwrap();
        let mut child = Command::new(app.join("MacOS").join(name))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (write, wrote) = channel();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        std::thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                let _ = write.send(line);
            }
        });
        TestApp { child, wrote }
    }

    fn app(&self) -> App {
        self.child.id().cast_signed()
    }

    fn tell(&mut self, deed: &str, window: &str) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{deed} {window}").unwrap();
    }

    /// Waits until the app wrote this of the window, and gives its number.
    fn heard(&self, what: &str, window: &str) -> Id {
        let start = format!("{what} {window} ");
        let until = Instant::now() + LONG;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let line = self
                .wrote
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("{start}never came"));
            if let Some(id) = line.strip_prefix(&start) {
                return id.parse().unwrap();
            }
        }
    }

    fn open(&mut self, window: &str) -> Id {
        self.tell("open", window);
        self.heard("open", window)
    }

    /// Forgets what the app wrote so far.
    fn forget(&self) {
        while self.wrote.try_recv().is_ok() {}
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Waits until it is so.
fn once(what: &str, so: impl Fn() -> bool) {
    let until = Instant::now() + LONG;
    while !so() {
        assert!(Instant::now() < until, "it is never so that {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn listed(id: Id) -> Option<Window> {
    windows(seen()).into_iter().find(|window| window.id == id)
}

/// macOS has more over a window in full screen, none of which are windows to the user.
fn in_front(id: Id) -> bool {
    let listed: Vec<Id> = windows(seen()).iter().map(|window| window.id).collect();
    front_to_back()
        .into_iter()
        .find(|(first, _)| listed.contains(first))
        .is_some_and(|(first, _)| first == id)
}

/// Goes to the window as the switcher does, and waits until the user can type in it.
#[track_caller]
fn go(target: &TestApp, title: &str, id: Id, from: App) {
    let window = listed(id).unwrap_or_else(|| panic!("{title} is not listed"));
    target.forget();
    bring(&window, Some(from), || true).unwrap_or_else(|why| panic!("{title}: {why}"));
    target.heard("in", title);
    once(&format!("{title} is in front"), || in_front(id));
}

fn may_take() -> Takeable {
    let (send, takeable_now) = channel();
    takeable(move |found| {
        let _ = send.send(found);
    });
    takeable_now.recv_timeout(LONG).unwrap().unwrap()
}

/// The picture of the window is of the window: red, clear at its corner, and as large
/// as asked.
fn takes_a_picture_of(what: &str, id: Id) {
    const PIXELS: (usize, usize) = (420, 288);
    let (send, taken) = channel();
    may_take().take(id, PIXELS, move |picture| {
        let _ = send.send(picture);
    });
    let png = taken
        .recv_timeout(LONG)
        .unwrap()
        .unwrap_or_else(|why| panic!("no picture of the one {what}: {why:?}"));
    let picture =
        NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &NSData::with_bytes(&png))
            .expect("a picture");
    assert_eq!((picture.pixelsWide(), picture.pixelsHigh()), (420, 288));
    let colour = |x, y| {
        let colour = picture
            .colorAtX_y(x, y)
            .and_then(|colour| colour.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
            .expect("a colour");
        (
            colour.redComponent(),
            colour.greenComponent().max(colour.blueComponent()),
            colour.alphaComponent(),
        )
    };
    // The colour space of the display lies between, so it is not quite the same red.
    let (red, others, opaque) = colour(210, 200);
    assert!(
        red > 0.9 && others < 0.2 && opaque == 1.0,
        "the one {what} is not red but {red} and {others}, {opaque} opaque"
    );
    if what != "in full screen" {
        assert_eq!(colour(0, 0).2, 0.0, "the corner of the one {what}");
    }
}

fn press(key: u16, down: bool, held: CGEventFlags) {
    let press = CGEvent::new_keyboard_event(None, key, down).unwrap();
    CGEvent::set_flags(Some(&press), held);
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&press));
}

/// To the desktop on the left, as the user goes.
fn press_control_left() {
    let held = CGEventFlags::MaskControl | CGEventFlags::MaskSecondaryFn;
    press(key::LEFT, true, held);
    press(key::LEFT, false, held);
}

fn hears_the_keys_of_the_switcher_and_no_others() {
    const OPTION: u16 = 58;
    const TAB: u16 = 48;
    const A: u16 = 0;
    const OPTION_TAB: Hotkey = Hotkey {
        key: TAB,
        ..Hotkey::OPTION_SPACE
    };
    const HELD: CGEventFlags = CGEventFlags::MaskAlternate;
    let hear = || {
        let (send, heard) = channel();
        let tap = Tap::open(OPTION_TAB, move |heard| {
            let _ = send.send(heard);
        });
        (tap.expect("it may listen"), heard)
    };

    press(OPTION, true, HELD);
    once("Option is held", || is_down(OPTION));
    let (tap, heard) = hear();
    let back = HELD | CGEventFlags::MaskShift;
    for (key, held) in [(TAB, HELD), (A, HELD), (TAB, back), (key::ESCAPE, HELD)] {
        press(key, true, held);
        press(key, false, held);
    }
    press(OPTION, false, CGEventFlags::empty());
    let let_go = Heard::LetGo {
        keys_unheard: false,
    };
    for expected in [
        Heard::Opened,
        Heard::Tapped(Key::Tab { back: false }),
        Heard::Tapped(Key::Tab { back: true }),
        Heard::Tapped(Key::Escape),
        let_go,
    ] {
        assert_eq!(heard.recv_timeout(LONG), Ok(expected));
    }
    drop(tap);
    assert!(heard.recv_timeout(LONG).is_err(), "it is over");

    // Let go before it opened.
    let (_tap, heard) = hear();
    assert_eq!(heard.recv_timeout(LONG), Ok(Heard::Opened));
    assert_eq!(heard.recv_timeout(LONG), Ok(let_go));
}

/// Which windows the switcher was told of.
struct Uses {
    watching: Watching,
    told: Receiver<(Id, App)>,
}

impl Uses {
    fn follow() -> Uses {
        let (send, told) = channel();
        let watching = watch_told(move |window, app, _, _| {
            let _ = send.send((window, app));
        })
        .unwrap();
        Uses { watching, told }
    }

    fn told_of(&self, id: Id, app: App) {
        let until = Instant::now() + LONG;
        while self
            .told
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .unwrap_or_else(|_| panic!("the use of {id} is never told"))
            != (id, app)
        {}
    }
}

#[test]
fn goes_to_any_window_of_other_apps_and_has_their_pictures() {
    assert!(is_there(), "macOS has all the switcher needs");
    assert!(CGPreflightScreenCaptureAccess(), "it may see the screen");

    let folder = Folder::new();
    let source = folder.join("target.swift");
    std::fs::write(&source, include_str!("tests/target.swift")).unwrap();
    let built = folder.join("target");
    let done = Command::new("swiftc")
        .args(["-swift-version", "5", "-o"])
        .args([&built, &source])
        .status()
        .unwrap();
    assert!(done.success());

    let mut one = TestApp::start(&folder, &built, "One");
    let mut two = TestApp::start(&folder, &built, "Two");
    let (first, second) = (one.open("first"), one.open("second"));
    let other = two.open("other");
    once("all are listed", || {
        [first, second, other]
            .iter()
            .all(|id| listed(*id).is_some())
    });
    let window = listed(first).unwrap();
    assert_eq!((window.app, &*window.title), (one.app(), "first"));
    assert!(!window.in_the_dock);

    // Between apps, and between the windows of one.
    let uses = Uses::follow();
    go(&two, "other", other, one.app());
    uses.watching.in_front(two.app());
    uses.told_of(other, two.app());
    go(&one, "first", first, two.app());
    uses.watching.in_front(one.app());
    uses.told_of(first, one.app());
    go(&one, "second", second, one.app());
    uses.told_of(second, one.app());
    takes_a_picture_of("behind", first);

    one.tell("dock", "first");
    one.heard("docked", "first");
    once("the one in the Dock is known to be", || {
        listed(first).is_some_and(|window| window.in_the_dock)
    });
    takes_a_picture_of("in the Dock", first);
    go(&one, "first", first, one.app());
    assert!(!listed(first).unwrap().in_the_dock);

    two.tell("hide", "-");
    two.heard("hidden", "-");
    assert!(listed(other).is_some());
    takes_a_picture_of("of a hidden app", other);
    go(&two, "other", other, one.app());

    one.tell("put-away", "second");
    one.heard("put-away", "second");
    once("one put away is not listed", || listed(second).is_none());
    // Nor when its app is hidden.
    one.tell("hide", "-");
    one.heard("hidden", "-");
    once("one put away is not listed", || listed(second).is_none());
    go(&one, "first", first, two.app());

    // To another desktop, and back.
    let home = active_desktop();
    let third = one.open("third");
    once("the new one is listed", || listed(third).is_some());
    go(&one, "third", third, one.app());
    go(&one, "first", first, one.app());
    one.tell("fill", "first");
    one.heard("filled", "first");
    once("it has a desktop of its own", || active_desktop() != home);
    let full = active_desktop();
    once("it is there alone", || {
        listed(first).is_some_and(|window| window.desktops == [full.unwrap()])
    });
    go(&two, "other", other, one.app());
    once("the first desktop shows", || active_desktop() == home);
    takes_a_picture_of("in full screen", first);
    go(&one, "first", first, two.app());
    once("the other desktop shows", || active_desktop() == full);

    // To a window of the same app on the other desktop, and back.
    go(&one, "third", third, one.app());
    once("the first desktop shows", || active_desktop() == home);
    go(&one, "first", first, one.app());
    once("the other desktop shows", || active_desktop() == full);
    go(&two, "other", other, one.app());
    once("the first desktop shows", || active_desktop() == home);
    go(&one, "first", first, two.app());
    once("the other desktop shows", || active_desktop() == full);

    // The desktop left behind is as it was: no other window of that app came before
    // the one that was in front.
    press_control_left();
    once("the first desktop shows", || active_desktop() == home);
    once("the other app is in front there", || in_front(other));
    assert!(listed(third).is_some());

    hears_the_keys_of_the_switcher_and_no_others();
}
