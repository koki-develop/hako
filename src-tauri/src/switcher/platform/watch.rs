//! Which window has the keyboard, as it changes. macOS tells which app comes to the
//! front, and the app which of its windows. An app is only asked to tell once it has
//! come to the front, on a thread of its own, as each answers itself and can take
//! long.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidTerminateApplicationNotification,
};
use objc2_application_services::{AXError, AXObserver, AXUIElement};
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopRunResult, CFString, kCFRunLoopDefaultMode,
};
use objc2_foundation::{NSNotification, NSNotificationName, NSOperationQueue};

use super::ax::{self, Focused};
use super::private::{Functions, functions};
use super::thread::Waiting;
use crate::switcher::order::{App, Id, Known};

/// The first wait before an app that did not answer is asked again, as one does not
/// while it starts, and the longest. It is asked as long as it is in front.
const ASKS_AGAIN_AFTER: Duration = Duration::from_millis(100);
const ASKS_AGAIN_AT_MOST_AFTER: Duration = Duration::from_millis(1600);

/// How long after an app told of its window macOS can say that the app came to the front.
const COMES_WITHIN: Duration = Duration::from_millis(500);

/// What an app tells of. The second is for those that keep the keyboard in a window
/// while another becomes the main one.
const TOLD_OF: [&str; 2] = ["AXFocusedWindowChanged", "AXMainWindowChanged"];

/// What the thread hears, and when.
enum Heard {
    InFront(App, Instant),
    Gone(App),
    /// The app told so. It need not be in front: one can open a window behind the
    /// others.
    Window(App, Id, Instant),
    Over,
}

/// Follows the windows until it is dropped.
pub struct Watching {
    to: To,
    observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

// SAFETY: `To` can be sent, and the observers are only handed back.
unsafe impl Send for Watching {}

/// The thread that hears.
#[derive(Clone)]
struct To {
    heard: Sender<Heard>,
    thread: Arc<Waiting>,
}

impl To {
    fn tell(&self, heard: Heard) {
        if self.heard.send(heard).is_ok() {
            self.thread.look_up();
        }
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        for observer in &self.observers {
            // SAFETY: it is what adding the observer gave.
            unsafe { center.removeObserver((**observer).as_ref()) };
        }
        self.to.tell(Heard::Over);
    }
}

impl Watching {
    /// The app has come to the front.
    pub fn in_front(&self, app: App) {
        self.to.tell(Heard::InFront(app, Instant::now()));
    }
}

/// Calls `in_front` for each app that comes to the front, on the main thread, and `used` for
/// each window that gets the keyboard, with when macOS told so, on a thread of its own.
/// `None` without what the switcher needs of macOS. It needs the permission for
/// accessibility.
pub fn watch(
    came: impl Fn(App) + 'static,
    used: impl Fn(Id, App, Known, Instant) + Send + 'static,
) -> Option<Watching> {
    let mut watching = watch_told(used)?;
    if let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() {
        watching.in_front(app.processIdentifier());
    }
    // SAFETY: the names are constants of AppKit.
    let (in_front, gone) = unsafe {
        (
            NSWorkspaceDidActivateApplicationNotification,
            NSWorkspaceDidTerminateApplicationNotification,
        )
    };
    watching.observers = vec![
        watching.pass_on(in_front, move |app| {
            let at = Instant::now();
            came(app);
            Heard::InFront(app, at)
        }),
        watching.pass_on(gone, Heard::Gone),
    ];
    Some(watching)
}

/// As [`watch`], but told which app is in front by the caller alone.
pub(super) fn watch_told(
    used: impl Fn(Id, App, Known, Instant) + Send + 'static,
) -> Option<Watching> {
    let functions = functions()?;
    let (heard, hears) = channel();
    let (ready, started) = channel();
    let to_itself = heard.clone();
    let spawned = std::thread::Builder::new()
        .name("windows in use".into())
        .spawn(move || {
            let _ = ready.send(Waiting::this());
            TO_ITSELF.with(|to| to.set(to_itself)).ok();
            follow(functions, &hears, used);
        });
    if let Err(error) = spawned {
        log::error!("the windows in use are not followed: {error}");
        return None;
    }
    Some(Watching {
        to: To {
            heard,
            thread: Arc::new(started.recv().ok()??),
        },
        observers: Vec::new(),
    })
}

impl Watching {
    fn pass_on(
        &self,
        name: &NSNotificationName,
        heard: impl Fn(App) -> Heard + 'static,
    ) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
        let to = self.to.clone();
        let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
            // SAFETY: the notification lives until the block returns, and the key is
            // a constant of AppKit.
            let app = unsafe {
                notification
                    .as_ref()
                    .userInfo()
                    .and_then(|info| info.objectForKey(NSWorkspaceApplicationKey))
            };
            if let Some(app) = app.and_then(|app| app.downcast::<NSRunningApplication>().ok()) {
                to.tell(heard(app.processIdentifier()));
            }
        });
        // SAFETY: no object is given, so none has the wrong type, and the main queue
        // runs the block on the main thread alone. What it holds may be let go of on
        // any thread.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(name),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                )
        }
    }
}

thread_local! {
    /// For what apps tell, which comes on the thread that asked them to.
    static TO_ITSELF: OnceCell<Sender<Heard>> = const { OnceCell::new() };
}

/// The app that is in front.
struct InFront {
    app: App,
    /// When to ask it again, and how long to wait the time after.
    again: Option<(Instant, Duration)>,
}

fn follow(
    functions: &'static Functions,
    hears: &Receiver<Heard>,
    used: impl Fn(Id, App, Known, Instant),
) {
    let mut told_by: HashMap<App, CFRetained<AXObserver>> = HashMap::new();
    let mut in_front: Option<InFront> = None;
    let mut before: Option<(App, Id, Instant)> = None;
    let mut first = None;
    loop {
        for heard in first.take().into_iter().chain(hears.try_iter()) {
            match heard {
                Heard::InFront(app, at) => {
                    // It comes to the front with the window the user clicked.
                    if let Some((_, window, told)) = before.take().filter(|told| told.0 == app)
                        && at.saturating_duration_since(told) < COMES_WITHIN
                    {
                        used(window, app, Known::Told, at);
                    }
                    let mut now = InFront { app, again: None };
                    ask(
                        functions,
                        &mut told_by,
                        &mut now,
                        ASKS_AGAIN_AFTER,
                        at,
                        &used,
                    );
                    in_front = Some(now);
                }
                Heard::Window(app, window, at) => {
                    if in_front.as_ref().is_some_and(|front| front.app == app) {
                        used(window, app, Known::Told, at);
                    } else {
                        before = Some((app, window, at));
                    }
                }
                Heard::Gone(app) => {
                    if let Some(observer) = told_by.remove(&app) {
                        stop_hearing(&observer);
                    }
                    ax::forget(app);
                }
                Heard::Over => {
                    for observer in told_by.values() {
                        stop_hearing(observer);
                    }
                    return;
                }
            }
        }
        if let Some(front) = &mut in_front
            && let Some((at, wait)) = front.again
            && at <= Instant::now()
        {
            front.again = None;
            let next = (wait * 2).min(ASKS_AGAIN_AT_MOST_AFTER);
            ask(functions, &mut told_by, front, next, at, &used);
        }
        first = wait(hears, in_front.as_ref().and_then(|front| front.again));
    }
}

/// Has the app tell which of its windows gets the keyboard, and asks which has it.
fn ask(
    functions: &Functions,
    told_by: &mut HashMap<App, CFRetained<AXObserver>>,
    front: &mut InFront,
    next: Duration,
    at: Instant,
    used: impl Fn(Id, App, Known, Instant),
) {
    // Hako tells of its own windows itself (`switcher::on_window_event`): asking them from
    // here would not wait for the main thread.
    if std::process::id().cast_signed() == front.app {
        return;
    }
    let element = ax::app(front.app);
    let mut unanswered = false;
    if let Entry::Vacant(entry) = told_by.entry(front.app) {
        match hear(front.app, &element) {
            Ok(observer) => {
                entry.insert(observer);
            }
            Err(AXError::CannotComplete) => unanswered = true,
            // It has no accessibility, or is gone.
            Err(_) => return,
        }
    }
    if !unanswered {
        match ax::focused_window(functions, &element) {
            Focused::Window(window, element) => {
                ax::remember(window, front.app, &element);
                used(window, front.app, Known::Answered, at);
            }
            Focused::Nothing => {}
            Focused::NoAnswer => unanswered = true,
        }
    }
    if unanswered {
        front.again = Some((Instant::now() + next, next));
    }
}

/// Until something is heard, or the app in front is to be asked again.
fn wait(hears: &Receiver<Heard>, again: Option<(Instant, Duration)>) -> Option<Heard> {
    const LONG: Duration = Duration::from_secs(3600);
    let wait = again.map_or(LONG, |(at, _)| at.saturating_duration_since(Instant::now()));
    // SAFETY: the mode is a constant of Core Foundation.
    let mode = unsafe { kCFRunLoopDefaultMode };
    match CFRunLoop::run_in_mode(mode, wait.as_secs_f64(), false) {
        // It does not wait before there is an app to hear from.
        CFRunLoopRunResult::Finished => hears.recv_timeout(wait).ok(),
        _ => None,
    }
}

fn hear(app: App, element: &AXUIElement) -> Result<CFRetained<AXObserver>, AXError> {
    let mut made: *mut AXObserver = std::ptr::null_mut();
    // SAFETY: it writes to where the pointer says what is to be let go of, or nothing
    // when it fails.
    let status = unsafe { AXObserver::create(app, Some(told), NonNull::from(&mut made)) };
    let made = NonNull::new(made).filter(|_| status == AXError::Success);
    // SAFETY: as above.
    let observer = made
        .map(|made| unsafe { CFRetained::from_raw(made) })
        .ok_or(status)?;
    for what in TOLD_OF {
        // The number of the app takes the place of the pointer.
        let app = std::ptr::without_provenance_mut::<c_void>(app.cast_unsigned() as usize);
        // SAFETY: what is told of has the app's number with it, never read as a
        // pointer.
        let status =
            unsafe { observer.add_notification(element, &CFString::from_static_str(what), app) };
        if !matches!(
            status,
            AXError::Success | AXError::NotificationAlreadyRegistered
        ) {
            return Err(status);
        }
    }
    // SAFETY: the mode is a constant of Core Foundation.
    unsafe {
        if let Some(this) = CFRunLoop::current() {
            this.add_source(Some(&observer.run_loop_source()), kCFRunLoopDefaultMode);
        }
    }
    Ok(observer)
}

fn stop_hearing(observer: &AXObserver) {
    // SAFETY: the mode is a constant of Core Foundation.
    unsafe {
        if let Some(this) = CFRunLoop::current() {
            this.remove_source(Some(&observer.run_loop_source()), kCFRunLoopDefaultMode);
        }
    }
}

/// macOS calls this on the thread that waits, with the window.
unsafe extern "C-unwind" fn told(
    _: NonNull<AXObserver>,
    window: NonNull<AXUIElement>,
    _: NonNull<CFString>,
    app: *mut c_void,
) {
    let at = Instant::now();
    // SAFETY: the element is there until this returns.
    let element = unsafe { window.as_ref() };
    let window = functions().and_then(|functions| functions.window_of(element));
    let app = u32::try_from(app.addr()).map(u32::cast_signed);
    if let (Some(window), Ok(app)) = (window, app) {
        ax::remember(window, app, element);
        TO_ITSELF.with(|to| {
            if let Some(to) = to.get() {
                let _ = to.send(Heard::Window(app, window, at));
            }
        });
        if let Some(this) = CFRunLoop::current() {
            this.stop();
        }
    }
}
