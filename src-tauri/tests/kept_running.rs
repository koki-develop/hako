//! Whether macOS runs a page nobody has seen yet as long as it is kept running. WebKit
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
    macos::runs_a_page_nobody_has_seen_until_it_is_let_go();
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::process::Command;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::{
        NSDate, NSDefaultRunLoopMode, NSObjectProtocol, NSPoint, NSRect, NSRunLoop, NSSize,
        NSString,
    };
    use objc2_web_kit::{WKWebView, WKWebViewConfiguration};

    use crate::platform::{imp::keep, let_go_script};
    use crate::testing::PATIENCE;

    /// The least priority macOS gives what the user sees. A page in the background has 4,
    /// and 20 once macOS has stopped it.
    const IN_SIGHT: i32 = 31;

    pub fn runs_a_page_nobody_has_seen_until_it_is_let_go() {
        let mtm = MainThreadMarker::new().expect("the main thread");
        // As Hako is: an app without a Dock icon.
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let kept = Page::load(mtm);
        let end = Rc::new(RefCell::new(None));
        let ended = Rc::clone(&end);
        keep(&kept.webview, move |how| {
            ended.replace(Some(how));
        });
        // Loaded after it, so it comes to the background after it too.
        let other = Page::load(mtm);
        assert_ne!(kept.process, other.process);

        wait("a page is in the background", || {
            other.priority() < IN_SIGHT
        });
        let looked = Instant::now();
        while looked.elapsed() < Duration::from_secs(3) {
            let priority = kept.priority();
            assert!(
                priority >= IN_SIGHT,
                "a page kept running has the priority {priority}"
            );
            assert_eq!(*end.borrow(), None);
            turn();
        }

        // SAFETY: the script gives a truth value, which nobody asks for.
        unsafe {
            kept.webview
                .evaluateJavaScript_completionHandler(&NSString::from_str(&let_go_script()), None);
        }
        wait("a page is let go", || end.borrow().is_some());
        assert_eq!(*end.borrow(), Some(Ok(())));
        wait("a page let go is in the background", || {
            kept.priority() < IN_SIGHT
        });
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

    fn turn() {
        let until = NSDate::dateWithTimeIntervalSinceNow(0.1);
        // SAFETY: the mode is a constant of Foundation.
        let mode = unsafe { NSDefaultRunLoopMode };
        NSRunLoop::mainRunLoop().runMode_beforeDate(mode, &until);
    }
}
