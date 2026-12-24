//! Going from window to window with a hotkey, by the pictures of what is in them. The
//! list is in a panel as the launcher is, and the user holds the modifiers of the hotkey
//! while they choose.
//!
//! What macOS, the page and the user do comes in on the main thread, is told the [`Flow`],
//! and what comes of it is done there, once the lock is let go: showing the panel can have
//! macOS tell of something at once.

mod clock;
mod flow;
mod keys;
mod layout;
mod order;
mod page;
mod pictures;
mod platform;
mod question;
mod session;
mod windows;
mod worker;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, UriSchemeResponder, Window, WindowEvent};

use crate::hotkey::{self, key::Hotkey};
use crate::icons::{self, Changed, Icons, Numbers, Subject, Wanted};
use crate::panel::{Left, Panel};
use crate::permissions::{self, Permission};
use crate::placement::{self, Display, Frame};
use crate::{displays, launcher, preferences};
use clock::Clock;
use flow::{Begin, Flow, Pressed, Switch};
use keys::{Heard, Key};
use layout::Size;
use order::{App, Id, Known};
use page::{Page, Told};
use pictures::Pictures;
use platform::{Failed, Takeable, Tap, Watching};
use question::Question;
use session::Do;
use worker::Worker;

/// The label `tauri.conf.json` gives the window.
pub const WINDOW_LABEL: &str = "switcher";

/// What the switcher cannot do without: bringing a window of another app to the front, and
/// what is in it.
pub const NEEDED: [Permission; 2] = [Permission::ControlApps, Permission::SeeScreen];

/// The scheme of the addresses the page asks for the pictures at.
pub const PICTURE_SCHEME: &str = "window";

/// The name under which it is kept that macOS asked the user about taking pictures
/// (`question.rs`).
const ASKED_TO_TAKE_PICTURES: &str = "askedToTakePictures";

/// Tells the page what to draw.
const EVENT: &str = "switcher";

/// Over the launcher, which hides once the list has the keyboard.
const PANEL: Panel = Panel {
    label: WINDOW_LABEL,
    above_floating: 3,
    takes_keyboard: true,
};

/// How often Hako looks which windows are still open while the list shows.
const LOOKS_EVERY: Duration = Duration::from_millis(500);

/// How long the list waits for the page to draw out of sight before it shows as it comes,
/// as the launcher does.
const DRAW_WAIT: Duration = Duration::from_secs(2);

/// How long Hako waits as it quits for the pictures macOS is taking.
const QUITS_AFTER: Duration = Duration::from_secs(5);

/// The list opened by the launcher has the keys of the hotkey it comes with, and nothing to
/// let go of.
const FROM_THE_LAUNCHER: Hotkey = Hotkey {
    option: false,
    ..Hotkey::OPTION_TAB
};

pub struct State {
    icons: Arc<Icons>,
    now: Mutex<Now>,
}

#[derive(Default)]
struct Now {
    flow: Flow,
    page: Page,
    pictures: Pictures,
    /// What the list was opened with.
    hotkey: Hotkey,
    /// The display it is on.
    display: Option<Display>,
    keys: Option<Tapped>,
    /// What macOS can take pictures of, for the list that shows.
    takeable: Option<Arc<Takeable>>,
    /// When the page is to have drawn, while it has not.
    draws_by: Option<Instant>,
    /// When to look which windows are still open.
    looks_at: Option<Instant>,
    numbers: Numbers,
    /// The icons of the apps in the list.
    icons: HashMap<App, Wanted>,
    look: u64,
    /// What macOS asks the user before the first picture.
    question: Question,
    /// What there is only once the user gave the permissions.
    works: Option<Works>,
}

/// The tap of a list, and what it told that Hako has not looked at.
struct Tapped {
    _tap: Tap,
    heard: Receiver<Heard>,
}

struct Works {
    _watching: Watching,
    worker: Worker,
    clock: Clock,
}

/// What Hako does on the main thread without the lock.
enum Act {
    Tell(Told),
    /// Has the other hotkeys of Hako rest while the list is there.
    TakeKeys(Hotkey),
    /// Puts the panel where it shows, out of sight.
    Place(Size, Display),
    PutOutOfSight,
    Show(Hotkey),
    Hide,
    /// The user goes to no window, and Hako is not to stay in front with none.
    LeaveTheFront,
    Bring(Switch),
    /// Asks macOS what it can take pictures of, for the list with that number.
    AskWhatToTake(u64),
    Take(Arc<Takeable>, Vec<(Id, (usize, usize))>),
    /// macOS says that Hako may not see the screen.
    LookAtPermissions,
}

impl State {
    pub fn new(icons: Arc<Icons>) -> State {
        State {
            icons,
            now: Mutex::default(),
        }
    }
}

/// Whether this macOS has what the switcher needs.
pub fn is_there() -> bool {
    platform::is_there()
}

/// Moves the list into its panel, and follows the windows once the user lets Hako. Once, as
/// Hako starts.
pub fn start(app: &AppHandle) {
    if !is_there() {
        log::info!("this macOS has no way to switch between windows");
        return;
    }
    let handle = app.clone();
    PANEL.make(app, move |left| on_left(&handle, left));
    permissions_read(app);
}

/// The permissions were read. On the main thread.
pub fn permissions_read(app: &AppHandle) {
    if !is_there() {
        return;
    }
    ask_before_pictures(app);
    let given = permissions::are_given(app, &NEEDED);
    let works = now(app).works.is_some();
    if given && !works {
        let works = work(app);
        let mut now = now(app);
        // How the windows lie tells which were used last, until the user goes to one.
        let lying = platform::front_to_back().into_iter().map(|(id, _)| id);
        now.flow.order.began(lying.collect());
        now.works = works;
    } else if !given && works {
        go_on(app, |now, at| {
            now.pictures.drop_all();
            now.flow.left(at)
        });
        now(app).works = None;
    }
}

/// Has macOS ask the user about taking pictures as soon as Hako may see the screen, and not
/// over the first list.
fn ask_before_pictures(app: &AppHandle) {
    let given = permissions::are_given(app, &[Permission::SeeScreen]);
    let asked = preferences::read(ASKED_TO_TAKE_PICTURES).unwrap_or(false);
    let what = now(app).question.read(given, asked);
    match what {
        question::Do::Nothing => {}
        question::Do::Forget => keep_asked(false),
        question::Do::Ask => {
            let app = app.clone();
            platform::try_taking(move |tried| {
                on_main_thread(&app, move |app| {
                    now(app).question.came();
                    match tried {
                        Ok(()) => keep_asked(true),
                        // It is tried again when Hako next starts.
                        Err(failed) => {
                            log::error!("macOS took no first picture of the screen: {failed:?}");
                        }
                    }
                });
            });
        }
    }
}

fn keep_asked(asked: bool) {
    if let Err(error) = preferences::write(ASKED_TO_TAKE_PICTURES, &asked) {
        log::error!("failed to keep that macOS asked about taking pictures: {error}");
    }
}

fn work(app: &AppHandle) -> Option<Works> {
    let (came, used) = (app.clone(), app.clone());
    let watching = platform::watch(
        move |of| {
            if of == hako() {
                use_own(&came);
            }
            go_on(&came, |now, at| now.flow.in_front(of, at));
        },
        move |window, of, known: Known, at| now(&used).flow.order.used(window, of, known, at),
    );
    let Some(watching) = watching else {
        log::error!("macOS does not tell which windows are used");
        return None;
    };
    let (done, time) = (app.clone(), app.clone());
    Some(Works {
        _watching: watching,
        worker: Worker::start(move |window, came| {
            on_main_thread(&done, move |app| {
                go_on(app, |now, at| {
                    now.flow.order.done(window, came, at);
                    Vec::new()
                });
            });
        }),
        clock: Clock::start(move || on_main_thread(&time, on_time)),
    })
}

/// A window of Hako that gets the keyboard is used, as those of the others are.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Focused(true)) {
        use_own(window.app_handle());
    }
}

/// The window of Hako with the keyboard is used, once Hako is in front: as a panel hides,
/// macOS gives the keyboard to one that stays behind the app the user is in. macOS tells of
/// the window and of Hako in either order, and each comes here.
fn use_own(app: &AppHandle) {
    if platform::in_front() != Some(hako()) {
        return;
    }
    let used = app
        .webview_windows()
        .into_values()
        .find(|window| window.is_focused().unwrap_or(false));
    if let Some(id) = used.as_ref().and_then(platform::number_of) {
        now(app)
            .flow
            .order
            .used(id, hako(), Known::Told, Instant::now());
    }
}

/// The process of Hako.
fn hako() -> App {
    std::process::id().cast_signed()
}

/// The hotkey was pressed.
pub fn press(app: &AppHandle, hotkey: Hotkey) {
    if now(app).works.is_some() {
        press_key(app, hotkey, Key::Tab { back: false });
        return;
    }
    // The user may have given the permissions since Hako last looked.
    once_allowed(app, move |app| {
        press_key(app, hotkey, Key::Tab { back: false });
    });
}

/// Reads the permissions anew, and does `then` with them. Without, their window opens.
fn once_allowed(app: &AppHandle, then: impl FnOnce(&AppHandle) + Send + 'static) {
    permissions::once_read(app, NEEDED, move |app| {
        if permissions::are_given(app, &NEEDED) {
            then(app);
        } else {
            permissions::open(app, &NEEDED);
        }
    });
}

/// The hotkey was pressed with Shift, while the list is there.
pub fn press_back(app: &AppHandle) {
    let back = Heard::Given(Key::Tab { back: true });
    go_on(app, |now, at| now.flow.heard(back, at));
}

/// The user chose the switcher in the launcher, with the permissions given: opens the list
/// in its place. Chosen twice at once, it stays, and nothing shows when the user has left
/// the launcher since.
pub fn open_from_launcher(app: &AppHandle) {
    if !launcher::shows(app, launcher::Screen::Items) || now(app).flow.list().is_some() {
        return;
    }
    // They can be given since Hako last looked for itself.
    permissions_read(app);
    press_key(app, FROM_THE_LAUNCHER, Key::Tab { back: false });
}

fn press_key(app: &AppHandle, hotkey: Hotkey, key: Key) {
    if now(app).works.is_none() {
        // What macOS did not give for it is in the record.
        return;
    }
    if now(app).question.holds_back() {
        log::info!("macOS asks about pictures of the screen, and no list opens under it");
        return;
    }
    let display = displays::place(app, placement::under);
    let Some(display) = display.ok().flatten() else {
        log::error!("no display to show the windows on");
        return;
    };
    let mut begun = false;
    act_on(app, |now, at| {
        let pressed = now.flow.press(key, || begin(display, hotkey), at);
        match pressed {
            Pressed::Came(what) => now.follow(what),
            Pressed::Begins => {
                begun = true;
                now.begins(app, hotkey, display, at)
            }
        }
    });
    if begun {
        listen(app, hotkey);
    }
}

fn begin(display: Display, hotkey: Hotkey) -> Begin {
    let in_front = platform::in_front();
    let on_top = platform::front_to_back()
        .into_iter()
        .find(|(_, app)| Some(*app) == in_front);
    let screen = Frame::of(display);
    Begin {
        windows: windows::windows(platform::seen()),
        in_front,
        on_top: on_top.map(|(id, _)| id),
        display: Size {
            width: screen.width,
            height: screen.height,
        },
        held: hotkey.has_modifiers(),
        repeat: platform::repeat(),
    }
}

/// Hears the keys from now on, in the place of those of the list before.
fn listen(app: &AppHandle, hotkey: Hotkey) {
    let (tell, heard) = channel();
    let handle = app.clone();
    let tap = Tap::open(hotkey, move |what| {
        // Nobody listens once the list is over.
        if tell.send(what).is_ok() {
            on_main_thread(&handle, |app| go_on(app, |_, _| Vec::new()));
        }
    });
    match tap {
        Some(tap) => now(app).keys = Some(Tapped { _tap: tap, heard }),
        None => {
            log::error!("macOS does not let Hako hear the keys of the switcher");
            go_on(app, |now, at| now.flow.left(at));
            // The user took the permission away.
            once_allowed(app, |_| {});
        }
    }
}

/// The user left the panel, or something took its keyboard.
fn on_left(app: &AppHandle, left: Left) {
    let by_hako = {
        let now = now(app);
        let is_ours = |app| now.flow.order.is_ours(app, Instant::now());
        now.flow.list().is_some()
            && left == Left::ForAnApp
            && platform::in_front().is_some_and(is_ours)
    };
    if !by_hako {
        end(app, left);
        return;
    }
    // An app came late of the switch before, or the user asked for the launcher right after
    // it. Off the main thread and back, as macOS is still giving it the keyboard.
    let app = app.clone();
    std::thread::spawn(move || {
        on_main_thread(&app, move |app| {
            if launcher::is_seen(app) {
                end(app, left);
                return;
            }
            let shows = now(app).flow.is_shown();
            if shows && let Err(error) = PANEL.show() {
                log::error!("failed to give the switcher the keyboard again: {error}");
            }
        });
    });
}

/// The list is over without a switch. An app the user went to has the keyboard already, or
/// is about to.
fn end(app: &AppHandle, left: Left) {
    act_on(app, |now, at| {
        let what = now.flow.left(at);
        let mut acts = now.follow(what);
        if left == Left::ForAnApp {
            acts.retain(|act| !matches!(act, Act::LeaveTheFront));
        }
        acts
    });
}

fn on_time(app: &AppHandle) {
    act_on(app, |now, at| {
        let hotkey = now.hotkey;
        let is_down = |key: Key| platform::is_down(key.code(hotkey));
        let mut what = now.flow.time(at, is_down);
        if now.looks_at.is_some_and(|looks| looks <= at) {
            now.looks_at = Some(at + LOOKS_EVERY);
            let open: Vec<Id> = windows::windows(platform::seen())
                .iter()
                .map(|window| window.id)
                .collect();
            now.pictures.keep_only(&open);
            what.extend(now.flow.open(&open, at));
        }
        if now.draws_by.is_some_and(|by| by <= at) {
            log::error!(
                "the page of the switcher did not draw within {} ms, so it is shown as it comes",
                DRAW_WAIT.as_millis()
            );
            what.extend(now.drawn(at));
        }
        let mut acts = now.follow(what);
        let next = now.pictures.next(at);
        acts.extend(now.take(&next));
        acts
    });
}

/// The page listens.
#[tauri::command]
pub fn switcher_ready(app: AppHandle) {
    act_on(&app, |now, _| now.draw().into_iter().collect());
}

/// The page has drawn the list with that number, out of sight.
#[tauri::command]
pub fn switcher_drawn(app: AppHandle, round: u64) {
    go_on(&app, |now, at| {
        if now.page.is_of(round) {
            now.drawn(at)
        } else {
            Vec::new()
        }
    });
}

/// The user clicked on the window in the list.
#[tauri::command]
pub fn switch_to(app: AppHandle, id: Id) {
    go_on(&app, |now, at| now.flow.clicked(id, at));
}

/// What the tap told until now comes first and is done, then `came`: hiding a list has
/// macOS tell that the panel lost the keyboard, which is not to end the next one.
fn go_on(app: &AppHandle, came: impl FnOnce(&mut Now, Instant) -> Vec<Do>) {
    act_on(app, |now, at| {
        let what = came(now, at);
        now.follow(what)
    });
}

fn act_on(app: &AppHandle, came: impl FnOnce(&mut Now, Instant) -> Vec<Act>) {
    act(app, Now::hear);
    act(app, came);
}

fn act(app: &AppHandle, came: impl FnOnce(&mut Now, Instant) -> Vec<Act>) {
    let acts = {
        let mut now = now(app);
        let at = Instant::now();
        let acts = came(&mut now, at);
        now.set_clock(at);
        acts
    };
    for act in acts {
        act.run(app);
    }
}

impl Now {
    fn hear(&mut self, at: Instant) -> Vec<Act> {
        let Some(keys) = &self.keys else {
            return Vec::new();
        };
        let heard: Vec<Heard> = keys.heard.try_iter().collect();
        let mut what = Vec::new();
        for heard in heard {
            what.extend(self.flow.heard(heard, at));
        }
        self.follow(what)
    }

    /// The page has drawn the list, or the wait for it is over.
    fn drawn(&mut self, at: Instant) -> Vec<Do> {
        self.draws_by = None;
        self.flow.drawn(at)
    }

    fn begins(
        &mut self,
        app: &AppHandle,
        hotkey: Hotkey,
        display: Display,
        at: Instant,
    ) -> Vec<Act> {
        self.hotkey = hotkey;
        self.display = Some(display);
        self.looks_at = Some(at + LOOKS_EVERY);
        self.draws_by = Some(at + DRAW_WAIT);
        self.page.begin();
        // Those of the list before count no more, as its keys do.
        self.keys = None;
        self.find_icons(app);
        if let Some(list) = self.flow.list() {
            let open: Vec<Id> = list.windows.iter().map(|window| window.id).collect();
            self.pictures.keep_only(&open);
        }
        let mut acts = vec![Act::TakeKeys(hotkey), Act::PutOutOfSight];
        acts.extend(self.draw());
        acts
    }

    fn find_icons(&mut self, app: &AppHandle) {
        let look = app.state::<State>().icons.look(app);
        self.look = self.numbers.number(look);
        self.icons.clear();
        let Some(list) = self.flow.list() else { return };
        for window in list.windows {
            if self.icons.contains_key(&window.app) {
                continue;
            }
            if let Some(path) = platform::path_of(window.app) {
                let wanted = Wanted {
                    changed: Changed::of(&path),
                    subject: Subject::File(path),
                    look,
                };
                self.icons.insert(window.app, wanted);
            }
        }
    }

    /// What Hako is to do for what the flow came to.
    fn follow(&mut self, what: Vec<Do>) -> Vec<Act> {
        let mut acts = Vec::new();
        for what in what {
            match what {
                Do::Nothing => {}
                Do::Choose(_) => {
                    let told = self.flow.list().map(|list| self.page.choose(&list));
                    acts.extend(told.map(Act::Tell));
                }
                Do::Draw(_) => acts.extend(self.draw()),
                Do::Show => {
                    acts.push(Act::Show(self.hotkey));
                    acts.push(Act::AskWhatToTake(self.page.round()));
                }
                Do::SwitchTo(_) => {
                    acts.extend(self.over());
                    acts.extend(self.flow.switch().map(Act::Bring));
                }
                Do::Stop => {
                    acts.extend(self.over());
                    acts.push(Act::LeaveTheFront);
                }
            }
        }
        acts
    }

    /// The list as it is now, in a panel of its size.
    fn draw(&mut self) -> Vec<Act> {
        let (Some(list), Some(display)) = (self.flow.list(), self.display) else {
            return Vec::new();
        };
        let icon = |window: &windows::Window| {
            self.icons.get(&window.app).map_or_else(String::new, |of| {
                icons::address(&of.subject, of.changed, self.look)
            })
        };
        let picture = |id| self.pictures.of(id).map(|of| address(id, of.number));
        let told = self.page.draw(&list, icon, picture);
        vec![Act::Place(list.layout.panel, display), Act::Tell(told)]
    }

    fn over(&mut self) -> [Act; 2] {
        self.keys = None;
        self.takeable = None;
        self.looks_at = None;
        self.draws_by = None;
        self.pictures.want_no_more();
        [Act::Hide, Act::Tell(Told::Over)]
    }

    /// Takes the pictures as large as the page draws them.
    fn take(&self, next: &[Id]) -> Option<Act> {
        let (takeable, list) = (self.takeable.as_ref()?, self.flow.list()?);
        let scale = self.display?.scale_factor;
        let pixels = |points: f64| (points * scale).round() as usize;
        let next: Vec<_> = list
            .windows
            .iter()
            .zip(&list.layout.tiles)
            .filter(|(window, _)| next.contains(&window.id))
            .map(|(window, tile)| {
                let Size { width, height } = tile.picture;
                (window.id, (pixels(width), pixels(height)))
            })
            .collect();
        (!next.is_empty()).then(|| Act::Take(Arc::clone(takeable), next))
    }

    fn set_clock(&self, at: Instant) {
        if let Some(works) = &self.works {
            let times = [
                self.flow.wakes_at(),
                self.pictures.goes_on_at(at),
                self.looks_at,
                self.draws_by,
            ];
            works.clock.set(times.into_iter().flatten().min());
        }
    }
}

impl Act {
    fn run(self, app: &AppHandle) {
        let done = match self {
            Act::Tell(told) => app
                .emit_to(WINDOW_LABEL, EVENT, told)
                .map_err(|error| error.to_string()),
            Act::TakeKeys(hotkey) => {
                // With Shift held it goes back, also before the list has the keyboard.
                let back = Hotkey {
                    shift: true,
                    ..hotkey
                };
                let extra = (hotkey.has_modifiers() && !hotkey.shift).then_some(back);
                hotkey::give_to_switcher(app, extra);
                Ok(())
            }
            Act::Place(size, display) => place(size, display),
            Act::PutOutOfSight => {
                launcher::unhide(app);
                PANEL.show_unseen()
            }
            Act::Show(hotkey) => show(app, hotkey),
            Act::Hide => {
                platform::stop_hearing();
                hotkey::give_back(app);
                PANEL.hide()
            }
            Act::LeaveTheFront => {
                launcher::return_keyboard(app);
                Ok(())
            }
            Act::Bring(switch) => {
                bring(app, switch);
                Ok(())
            }
            Act::AskWhatToTake(round) => {
                let app = app.clone();
                platform::takeable(move |takeable| {
                    on_main_thread(&app, move |app| can_take(app, round, takeable));
                });
                Ok(())
            }
            Act::Take(takeable, next) => {
                for (id, pixels) in next {
                    let app = app.clone();
                    takeable.take(id, pixels, move |png| {
                        on_main_thread(&app, move |app| taken(app, id, png));
                    });
                }
                Ok(())
            }
            Act::LookAtPermissions => {
                // Not once the user has gone on, whatever they did with the permission.
                if now(app).flow.list().is_some() {
                    once_allowed(app, |_| {});
                }
                Ok(())
            }
        };
        if let Err(error) = done {
            log::error!("failed to go on with the switcher: {error}");
        }
    }
}

fn place(size: Size, display: Display) -> Result<(), String> {
    let at = Frame::of(display).centre(size.width, size.height);
    PANEL.set_size(size.width, size.height)?;
    PANEL.place(at.x, at.y)?;
    PANEL.redraw_shadow()
}

fn show(app: &AppHandle, hotkey: Hotkey) -> Result<(), String> {
    let given = app.clone();
    platform::hear(hotkey, move |key| {
        go_on(&given, |now, at| now.flow.heard(Heard::Given(key), at));
    });
    PANEL.show()?;
    PANEL.redraw_shadow()
}

/// A window of Hako comes forward as it always does: Hako cannot ask itself from another
/// thread while the main one is busy.
fn bring(app: &AppHandle, switch: Switch) {
    let id = switch.window.id;
    // A quick press over the launcher, or as it is about to show, shows no list that would
    // take its keyboard.
    launcher::give_way(app);
    let own = app
        .webview_windows()
        .into_iter()
        .find(|(_, window)| platform::number_of(window) == Some(id));
    if let Some((label, _)) = own {
        if let Some(works) = &now(app).works {
            works.worker.go_on();
        }
        crate::windows::bring_forward(app, &label);
        now(app).flow.order.done(id, true, Instant::now());
    } else if let Some(works) = &now(app).works {
        works.worker.bring(switch);
    }
}

/// macOS told what it can take pictures of.
fn can_take(app: &AppHandle, round: u64, takeable: Result<Takeable, Failed>) {
    act_on(app, |now, at| {
        if !now.page.is_of(round) {
            return Vec::new();
        }
        let Some(list) = now.flow.list() else {
            return Vec::new();
        };
        let ids: Vec<Id> = list.windows.iter().map(|window| window.id).collect();
        match takeable {
            Ok(takeable) => {
                now.takeable = Some(Arc::new(takeable));
                let next = now.pictures.want(&ids, at);
                now.take(&next).into_iter().collect()
            }
            Err(failed) => refused(failed).into_iter().collect(),
        }
    });
}

fn taken(app: &AppHandle, id: Id, png: Result<Vec<u8>, Failed>) {
    act_on(app, |now, at| {
        let (png, refused) = match png {
            Ok(png) => (Some(png), None),
            Err(failed) => (None, refused(failed)),
        };
        let is_new = png.is_some();
        let next = now.pictures.came(id, png, at);
        let mut acts: Vec<Act> = refused.into_iter().collect();
        if is_new && let Some(picture) = now.pictures.of(id) {
            let picture = address(id, picture.number);
            acts.push(Act::Tell(Told::Picture { id, picture }));
        }
        acts.extend(now.take(&next));
        acts
    });
}

fn refused(failed: Failed) -> Option<Act> {
    match failed {
        Failed::NotAllowed => {
            log::error!("macOS does not let Hako see the screen");
            Some(Act::LookAtPermissions)
        }
        // Mostly of a window that closed meanwhile.
        Failed::Other(code) => {
            log::info!("macOS took no picture of a window: {code}");
            None
        }
    }
}

/// Where the page gets the picture. Each has another address, or the page would go on with
/// the one before.
fn address(window: Id, number: u64) -> String {
    format!("{PICTURE_SCHEME}://localhost/{window}?v={number}")
}

/// Answers the page asking for the picture of a window. It stays out of every cache on the
/// disk.
pub fn serve_picture(app: &AppHandle, request: &Request<Vec<u8>>, responder: UriSchemeResponder) {
    let window = request.uri().path().trim_start_matches('/').parse().ok();
    let png = window.and_then(|window: Id| {
        let now = now(app);
        now.pictures.of(window).map(|of| Arc::clone(&of.png))
    });
    let response = match png {
        Some(png) => Response::builder()
            .header(CONTENT_TYPE, "image/png")
            .header(CACHE_CONTROL, "no-store")
            .body(png.to_vec()),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new()),
    };
    responder.respond(response.expect("a status and headers that are constants make a response"));
}

/// The icon the page asks for, of an app in the list.
pub fn icon(app: &AppHandle, subject: &Subject) -> Option<Wanted> {
    let now = now(app);
    let mut icons = now.icons.values();
    icons.find(|wanted| wanted.subject == *subject).cloned()
}

/// Whether the list is open, or macOS is taking a picture for it.
pub fn is_in_use(app: &AppHandle) -> bool {
    now(app).flow.list().is_some() || platform::are_being_taken()
}

/// To be called as Hako ends. When an app ends while macOS takes a picture for it, macOS can
/// ask the user for the permission again.
pub fn finish_pictures() {
    let start = Instant::now();
    while platform::are_being_taken() && start.elapsed() < QUITS_AFTER {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn on_main_thread(app: &AppHandle, then: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || then(&handle)) {
        log::error!("failed to go on with the switcher on the main thread: {error}");
    }
}

fn now(app: &AppHandle) -> MutexGuard<'_, Now> {
    app.state::<State>()
        .inner()
        .now
        .lock()
        .expect("the state of the switcher is never poisoned")
}
