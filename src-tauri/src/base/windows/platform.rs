//! What only macOS can do for the windows: tell when a page has drawn, keep a page running
//! before anyone has seen it, and hide the buttons it draws.

use tauri::WebviewWindow;

pub use imp::{hide_buttons, keep_running, once_drawn};

/// The event that a page kept running is let go with.
const LET_GO: &str = "hako-let-go";

/// Has macOS treat the page as any other again. Nothing happens to one that is not kept
/// running.
pub fn let_go(window: &WebviewWindow) -> tauri::Result<()> {
    window.eval(let_go_script())
}

/// What lets the page go when it runs there.
pub fn let_go_script() -> String {
    format!("dispatchEvent(new Event({LET_GO:?}))")
}

// `tests/kept_running.rs` keeps pages of its own running.
#[cfg(target_os = "macos")]
pub mod imp {
    use std::cell::Cell;

    use block2::RcBlock;
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{MainThreadOnly, msg_send, sel};
    use objc2_app_kit::{NSWindow, NSWindowButton};
    use objc2_foundation::{NSError, NSString};
    use objc2_web_kit::{WKContentWorld, WKWebView};
    use tauri::{Manager, Webview, WebviewWindow};

    use super::LET_GO;

    /// Calls `then` on the main thread once the page has drawn what it holds
    /// now, also while its window is hidden. What the page itself hears of its
    /// frames stops while nobody sees it, and the API of WebKit has nothing for
    /// this, so it asks with a method that is not part of it. That is looked up
    /// first, as calling it where macOS does not have it would stop Hako: `then`
    /// is called at once there, and the window can show a frame too early.
    pub fn once_drawn(
        window: &WebviewWindow,
        then: impl FnOnce() + Send + 'static,
    ) -> tauri::Result<()> {
        window.with_webview(move |webview| {
            // SAFETY: Tauri hands out its WKWebView, on the main thread.
            let webview: &NSObject = unsafe { &*webview.inner().cast() };
            if !webview.respondsToSelector(sel!(_doAfterNextPresentationUpdate:)) {
                log::error!("WebKit cannot tell when the page has drawn");
                then();
                return;
            }
            // WebKit calls the block once.
            let then = Cell::new(Some(then));
            let block = RcBlock::new(move || {
                if let Some(then) = then.take() {
                    then();
                }
            });
            // SAFETY: the method takes a block without arguments, which it keeps,
            // and returns nothing.
            let () = unsafe { msg_send![webview, _doAfterNextPresentationUpdate: &*block] };
        })
    }

    /// On the main thread.
    pub fn hide_buttons(window: &WebviewWindow) -> tauri::Result<()> {
        // SAFETY: Tauri hands out its NSWindow, which is there as long as the window.
        let window: &NSWindow = unsafe { &*window.ns_window()?.cast() };
        for button in [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ] {
            if let Some(button) = window.standardWindowButton(button) {
                button.setHidden(true);
            }
        }
        Ok(())
    }

    /// Keeps the page that has just begun to load running until `let_go`, or until it
    /// is gone.
    ///
    /// WebKit takes a page that nobody has seen yet for one in the background: within
    /// seconds its process comes after every other one, so that on a busy Mac it does
    /// not run at all, and then macOS stops it. A page that shows once it is ready would
    /// never show. While WebKit waits for the answer of a script, the process of the page
    /// has the priority of one in sight and is not stopped, and the script here answers
    /// when it is let go. WebKit does so from macOS 13.3 on.
    ///
    /// It has to be let go: until then macOS never stops the page, also when nobody
    /// sees it.
    pub fn keep_running(webview: &Webview) -> tauri::Result<()> {
        let app = webview.app_handle().clone();
        let label = webview.label().to_owned();
        webview.with_webview(move |webview| {
            // SAFETY: Tauri hands out its WKWebView, on the main thread.
            let webview = unsafe { &*webview.inner().cast() };
            keep(webview, move |end| match end {
                Ok(()) => log::info!("the page of {label} is no longer kept running"),
                // It went with its window.
                Err(_) if app.get_webview_window(&label).is_none() => {}
                Err(error) => {
                    log::error!("WebKit stopped keeping the page of {label} running: {error}");
                }
            });
        })
    }

    /// Calls `ended` once the page is let go, or cannot be kept running any longer.
    pub fn keep(webview: &WKWebView, ended: impl Fn(Result<(), String>) + 'static) {
        // What waits for the event keeps the promise: WebKit fails a script whose
        // promise nothing on the page holds.
        let script = NSString::from_str(&format!(
            "await new Promise((letGo) => addEventListener({LET_GO:?}, letGo, {{ once: true }}))"
        ));
        let answered = RcBlock::new(move |_: *mut AnyObject, error: *mut NSError| {
            // SAFETY: WebKit gives the error of a script that failed, or null.
            let error = unsafe { error.as_ref() };
            ended(error.map_or(Ok(()), |error| {
                Err(error.localizedDescription().to_string())
            }));
        });
        // SAFETY: the script takes no arguments, and WebKit keeps the block, and calls
        // it on the main thread.
        unsafe {
            webview.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
                &script,
                None,
                None,
                &WKContentWorld::pageWorld(webview.mtm()),
                Some(&answered),
            );
        }
    }
}

/// Linux builds are for checking and testing the code, and do not wait.
#[cfg(not(target_os = "macos"))]
mod imp {
    use tauri::{Webview, WebviewWindow};

    pub fn keep_running(_webview: &Webview) -> tauri::Result<()> {
        Ok(())
    }

    pub fn once_drawn(
        _window: &WebviewWindow,
        then: impl FnOnce() + Send + 'static,
    ) -> tauri::Result<()> {
        then();
        Ok(())
    }

    pub fn hide_buttons(_window: &WebviewWindow) -> tauri::Result<()> {
        Ok(())
    }
}

/// PROBE, not for merge: what the window of a page goes through as it shows.
#[cfg(target_os = "macos")]
#[allow(clippy::all, clippy::pedantic, clippy::disallowed_methods)]
pub mod probe {
    use std::ffi::c_void;
    use std::fmt::Write;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{MainThreadOnly, class, msg_send};
    use objc2_foundation::{NSError, NSString};
    use objc2_web_kit::{WKContentWorld, WKWebView};
    use tauri::{AppHandle, Manager, WebviewWindow};

    pub fn now() -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64()
    }

    /// Which way of showing the window is tried: `-HakoProbe N`.
    pub fn way() -> i64 {
        let key = NSString::from_str("HakoProbe");
        unsafe {
            let defaults: Retained<NSObject> =
                msg_send![class!(NSUserDefaults), standardUserDefaults];
            let way: isize = msg_send![&*defaults, integerForKey: &*key];
            way as i64
        }
    }

    #[link(name = "IOSurface", kind = "framework")]
    unsafe extern "C" {
        fn IOSurfaceGetTypeID() -> usize;
        fn IOSurfaceSetPurgeable(surface: *const c_void, new: u32, old: *mut u32) -> i32;
        fn IOSurfaceLookupFromMachPort(port: u32) -> *const c_void;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFGetTypeID(what: *const c_void) -> usize;
        fn CFCopyTypeIDDescription(id: usize) -> *const NSString;
        fn CFRelease(what: *const c_void);
    }

    /// What a layer shows, and whether macOS may throw it away: 0 it may not, 1 it may,
    /// 2 it has.
    unsafe fn surface(contents: *const c_void) -> (String, u32) {
        let mut old = 9_u32;
        unsafe {
            let id = CFGetTypeID(contents);
            let name = (*CFCopyTypeIDDescription(id)).to_string();
            if id == IOSurfaceGetTypeID() {
                IOSurfaceSetPurgeable(contents, 3, &raw mut old);
            } else if name.contains("MachPort") {
                let found = libc::dlsym(libc::RTLD_DEFAULT, c"CAMachPortGetPort".as_ptr());
                if !found.is_null() {
                    let port: unsafe extern "C" fn(*const c_void) -> u32 =
                        std::mem::transmute(found);
                    let surface = IOSurfaceLookupFromMachPort(port(contents));
                    if !surface.is_null() {
                        IOSurfaceSetPurgeable(surface, 3, &raw mut old);
                        CFRelease(surface);
                    }
                }
            }
            (name, old)
        }
    }

    unsafe fn walk(
        layer: *mut AnyObject,
        depth: usize,
        out: &mut String,
        seen: &mut (usize, usize),
    ) {
        if layer.is_null() || depth > 12 {
            return;
        }
        let layer: &AnyObject = unsafe { &*layer };
        let name = layer.class().name().to_string_lossy().into_owned();
        let hidden: bool = unsafe { msg_send![layer, isHidden] };
        let contents: *mut AnyObject = unsafe { msg_send![layer, contents] };
        seen.0 += 1;
        if !contents.is_null() {
            seen.1 += 1;
            let (class, old) = unsafe { surface(contents.cast()) };
            let _ = write!(out, " [{class} purgeable {old}]");
        }
        if name.contains("Host") {
            let _ = write!(
                out,
                " {name}{}{}",
                if hidden { "-hidden" } else { "" },
                if contents.is_null() { "" } else { "+" }
            );
            if name.contains("Host") {
                let id: u32 = unsafe { msg_send![layer, contextId] };
                let _ = write!(out, "={id}");
            }
        }
        let subs: *mut AnyObject = unsafe { msg_send![layer, sublayers] };
        if subs.is_null() {
            return;
        }
        let count: usize = unsafe { msg_send![subs, count] };
        for at in 0..count {
            let sub: *mut AnyObject = unsafe { msg_send![subs, objectAtIndex: at] };
            unsafe { walk(sub, depth + 1, out, seen) };
        }
    }

    fn look(webview: *mut std::ffi::c_void) -> String {
        let webview: &AnyObject = unsafe { &*webview.cast() };
        let mut out = String::new();
        let mut seen = (0, 0);
        unsafe {
            let layer: *mut AnyObject = msg_send![webview, layer];
            walk(layer, 0, &mut out, &mut seen);
            let window: *mut AnyObject = msg_send![webview, window];
            let mut state = (false, 0_usize, 0.0_f64, false);
            if !window.is_null() {
                let window: &AnyObject = &*window;
                state.0 = msg_send![window, isVisible];
                state.1 = msg_send![window, occlusionState];
                state.2 = msg_send![window, alphaValue];
                state.3 = msg_send![window, isKeyWindow];
            }
            format!(
                "visible {} seen {} alpha {} key {} layers {} full {}{}",
                state.0,
                state.1 & 2 != 0,
                state.2,
                state.3,
                seen.0,
                seen.1,
                out.chars().take(300).collect::<String>()
            )
        }
    }

    const INSTALL: &str = r#"(() => {
      const out = []; window.__probe = out;
      const at = () => ((performance.timeOrigin + performance.now()) / 1000).toFixed(3);
      out.push(at() + " " + document.visibilityState);
      document.addEventListener("visibilitychange", () => out.push(at() + " " + document.visibilityState));
    })()"#;

    pub fn install(window: &WebviewWindow) {
        if way() < 2 {
            return;
        }
        let _ = window.eval(INSTALL);
    }

    /// Looks every 15 ms for 4 s, then tells what changed, and what the page heard.
    pub fn watch(app: &AppHandle, label: &str) {
        let (app, label) = (app.clone(), label.to_owned());
        let told = Arc::new(Mutex::new(Vec::<String>::new()));
        log::info!("PROBE way {} show {:.3}", way(), now());
        if way() < 2 {
            return;
        }
        std::thread::spawn(move || {
            let last = Arc::new(Mutex::new((String::new(), 0.0_f64)));
            for _ in 0..80 {
                let (told, last, app2, label) =
                    (told.clone(), last.clone(), app.clone(), label.clone());
                let asked = now();
                let _ = app.run_on_main_thread(move || {
                    let Some(window) = app2.get_webview_window(&label) else {
                        return;
                    };
                    let lag = now() - asked;
                    if lag > 0.05 && asked > last.lock().unwrap().1 {
                        last.lock().unwrap().1 = now();
                        told.lock().unwrap().push(format!(
                            "{:.3} the main thread came after {:.0} ms",
                            now(),
                            lag * 1000.0
                        ));
                    }
                    let _ = window.with_webview(move |webview| {
                        let look = look(webview.inner());
                        let mut last = last.lock().unwrap();
                        if last.0 != look {
                            told.lock().unwrap().push(format!("{:.3} {look}", now()));
                            last.0 = look;
                        }
                    });
                });
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = app.clone().run_on_main_thread(move || {
                for line in told.lock().unwrap().iter() {
                    log::info!("PROBE {line}");
                }
                let Some(window) = app.get_webview_window(&label) else {
                    return;
                };
                let _ = window.with_webview(|webview| {
                    let webview: &WKWebView = unsafe { &*webview.inner().cast() };
                    let block = RcBlock::new(|answer: *mut AnyObject, _: *mut NSError| {
                        if let Some(answer) = unsafe { answer.cast::<NSString>().as_ref() } {
                            log::info!("PROBE page {answer}");
                        }
                    });
                    unsafe {
                        webview
                            .callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
                                &NSString::from_str(
                                    "return window.__probe.slice(0, 60).join(' | ')",
                                ),
                                None,
                                None,
                                &WKContentWorld::pageWorld(webview.mtm()),
                                Some(&block),
                            );
                    }
                });
            });
        });
    }
}
