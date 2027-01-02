//! Whether macOS runs a page nobody has seen yet as long as it is kept running, and when such
//! a page is let go. WebKit
//! asks for the main thread, and Rust gives each test a thread of its own, so this is a
//! program and no `#[test]`.

#[path = "../src/base/windows/platform.rs"]
#[expect(
    dead_code,
    unused_imports,
    reason = "Hako uses more of it than this does"
)]
mod platform;

#[path = "../src/testing.rs"]
#[expect(dead_code, reason = "The other tests use more of it than this does")]
mod testing;

fn main() {
    #[cfg(target_os = "macos")]
    macos::run();
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::process::Command;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSEventMask, NSWindow,
        NSWindowStyleMask,
    };
    use objc2_foundation::{
        NSDate, NSDefaultRunLoopMode, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
    };
    use objc2_web_kit::{WKWebView, WKWebViewConfiguration};

    use crate::platform::{imp::keep, let_go_once_seen_script, let_go_script};
    use crate::testing::PATIENCE;

    /// The least priority macOS gives what the user sees. A page in the background has 4,
    /// and 20 once macOS has stopped it.
    const IN_SIGHT: i32 = 31;

    /// Longer than any test waits for something.
    const NEVER: Duration = Duration::from_hours(1);

    type End = Rc<RefCell<Option<Result<(), String>>>>;

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("the main thread");
        let app = NSApplication::sharedApplication(mtm);
        // As Hako is: an app without a Dock icon.
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        app.finishLaunching();
        runs_a_page_nobody_has_seen_until_it_is_let_go(mtm);
        lets_a_page_go_once_its_window_is_seen(mtm);
        lets_a_page_go_that_nobody_sees_when_the_time_is_up(mtm);
    }

    fn runs_a_page_nobody_has_seen_until_it_is_let_go(mtm: MainThreadMarker) {
        let kept = Page::load(mtm);
        let end = kept.keep();
        // Loaded after it, so it comes to the background after it too.
        let other = Page::load(mtm);
        assert_ne!(kept.process, other.process);
        wait("a page is in the background", || {
            other.priority() < IN_SIGHT
        });
        kept.check_stays_kept(&end);

        kept.evaluate(&let_go_script());
        wait_let_go(&end);
        wait("a page let go is in the background", || {
            kept.priority() < IN_SIGHT
        });
    }

    fn lets_a_page_go_once_its_window_is_seen(mtm: MainThreadMarker) {
        let page = Page::load(mtm);
        let end = page.keep();
        page.evaluate(&let_go_once_seen_script(NEVER));
        let other = Page::load(mtm);
        wait("a page is in the background", || {
            other.priority() < IN_SIGHT
        });
        page.check_stays_kept(&end);

        let window = page.show();
        wait_let_go(&end);

        // In sight already, a page is let go at once.
        let end = page.keep();
        page.evaluate(&let_go_once_seen_script(NEVER));
        wait_let_go(&end);

        window.orderOut(None);
        wait("a page out of sight again is in the background", || {
            page.priority() < IN_SIGHT
        });
    }

    fn lets_a_page_go_that_nobody_sees_when_the_time_is_up(mtm: MainThreadMarker) {
        let page = Page::load(mtm);
        let end = page.keep();
        page.evaluate(&let_go_once_seen_script(Duration::from_secs(1)));
        wait_let_go(&end);
        wait("a page let go is in the background", || {
            page.priority() < IN_SIGHT
        });
    }

    fn wait_let_go(end: &End) {
        wait("a page is let go", || end.borrow().is_some());
        assert_eq!(*end.borrow(), Some(Ok(())));
    }

    struct Page {
        webview: Retained<WKWebView>,
        process: i32,
    }

    impl Page {
        /// A page that has loaded, in no window.
        fn load(mtm: MainThreadMarker) -> Page {
            let size = NSRect::new(NSPoint::ZERO, NSSize::new(300.0, 200.0));
            // SAFETY: the settings are those of WebKit, and the page asks for nothing.
            let webview = unsafe {
                let webview = WKWebView::initWithFrame_configuration(
                    WKWebView::alloc(mtm),
                    size,
                    &WKWebViewConfiguration::new(mtm),
                );
                webview.loadHTMLString_baseURL(&NSString::from_str("<p>a page</p>"), None);
                webview
            };
            // SAFETY: it only reads a flag.
            wait("a page has loaded", || unsafe { !webview.isLoading() });
            // Not public, and nothing public tells it.
            assert!(webview.respondsToSelector(sel!(_webProcessIdentifier)));
            // SAFETY: the method takes nothing and gives a pid_t.
            let process = unsafe { msg_send![&*webview, _webProcessIdentifier] };
            Page { webview, process }
        }

        /// Keeps it running, and gives how that ended once it has.
        fn keep(&self) -> End {
            let end = End::default();
            let ended = Rc::clone(&end);
            keep(&self.webview, move |how| {
                ended.replace(Some(how));
            });
            end
        }

        fn check_stays_kept(&self, end: &End) {
            let looked = Instant::now();
            while looked.elapsed() < Duration::from_secs(3) {
                let priority = self.priority();
                assert!(
                    priority >= IN_SIGHT,
                    "a page kept running has the priority {priority}"
                );
                assert_eq!(*end.borrow(), None);
                turn();
            }
        }

        fn evaluate(&self, script: &str) {
            // SAFETY: the scripts give nothing that anybody asks for.
            unsafe {
                self.webview
                    .evaluateJavaScript_completionHandler(&NSString::from_str(script), None);
            }
        }

        /// Shows it in a window of its own.
        fn show(&self) -> Retained<NSWindow> {
            let mtm = self.webview.mtm();
            // SAFETY: the window does not release itself when it closes.
            let window = unsafe {
                let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    NSRect::new(NSPoint::new(100.0, 100.0), self.webview.frame().size),
                    NSWindowStyleMask::Titled,
                    NSBackingStoreType::Buffered,
                    false,
                );
                window.setReleasedWhenClosed(false);
                window
            };
            window.setContentView(Some(&self.webview));
            window.orderFrontRegardless();
            window
        }

        fn priority(&self) -> i32 {
            let ps = Command::new("ps")
                .args(["-o", "pri=", "-p", &self.process.to_string()])
                .output()
                .expect("ps runs");
            let priority = String::from_utf8_lossy(&ps.stdout);
            priority.trim().parse().expect("the process runs")
        }
    }

    /// WebKit answers on the main thread, so that goes on meanwhile.
    fn wait(what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < PATIENCE, "{what}");
            turn();
        }
    }

    /// As an app that runs does: macOS says that a window is in sight with an event.
    fn turn() {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main thread"));
        let until = NSDate::dateWithTimeIntervalSinceNow(0.1);
        // SAFETY: the mode is a constant of Foundation.
        let mode = unsafe { NSDefaultRunLoopMode };
        if let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(&until),
            mode,
            true,
        ) {
            app.sendEvent(&event);
        }
    }
}
