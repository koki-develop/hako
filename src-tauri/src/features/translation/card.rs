//! The card beside the text that is selected in another app, with its translation. The app
//! stays in front with the keyboard, and the card goes with the text: what the app says of
//! it comes from a thread of its own (`reading.rs`), and what comes of that is done here, on
//! the main thread.

pub mod borrowed;
mod following;
mod hands;
mod place;
mod reading;
mod showing;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::desk::{self, Which};
use super::screen;
use crate::base::hotkey::{self, Extra, key::Hotkey};
use crate::base::permissions::{self, Permission};
use crate::base::{ai, launcher, windows};
use crate::support::beep::beep;
use crate::support::displays;
use crate::support::motion;
use crate::support::panel::Panel;
use crate::support::placement::{Frame, Point, Screen};
use hands::Hands;
use place::Place;
use reading::{Reader, Selected, Told};
use showing::{Do, KEPT_FOR, Showing};

/// The label `tauri.conf.json` gives its window. Each card has a window of its own, which
/// has a number after that: the one before can still be on its way out.
const LABEL: &str = "translationCard";

/// The name that what the user translates into there is kept under, apart from the window.
pub const TARGETS: &str = "translationCardTargets";

/// The name of its hotkey, and of the keys it has while it shows.
pub const HOTKEY: &str = "translateSelection";

/// What Hako needs for it: an app that says nothing of what is selected is asked to copy it.
pub const NEEDED: [Permission; 2] = [Permission::ControlApps, Permission::ReadClipboard];

/// Tells the page to close its menu.
const CLOSE_MENU: &str = "translation-card-close-menu";

/// How much of the page is left free above and below the card, for its menu
/// (`--menu-room` in `style.css`).
const MENU: f64 = 300.0;

/// Over the windows other apps keep in front of the rest, as the launcher is.
const PANEL: Panel = Panel {
    label: LABEL,
    above_floating: 2,
    takes_keyboard: false,
};

/// Counts the cards, and what is asked for one.
#[derive(Default)]
pub struct State(Mutex<Now>);

#[derive(Default)]
struct Now {
    last: u64,
    /// The app that is asked what is selected in it.
    finding: Option<Finding>,
    up: Option<Up>,
    /// The card that fades away, by its number.
    leaving: Option<u64>,
}

/// The user asked for a translation, and what of is on its way.
struct Finding {
    number: u64,
    by: By,
    /// The app, by the number of its process.
    process: i32,
    reader: Reader,
}

/// How the user asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// With the keys, which are for the app in front when nothing is selected there.
    Hotkey(Hotkey),
    Launcher,
}

/// The card that is there, in sight or not.
struct Up {
    number: u64,
    text: String,
    showing: Showing,
    /// Where the card was at first, and how far the text went since.
    place: Place,
    by: Point,
    size: Option<Size>,
    reader: Reader,
    /// A window of Hako has the keyboard: the launcher, or the card.
    is_in_hako: bool,
    /// Another app has it, without being in front.
    is_over_it: bool,
    _hands: Hands,
}

/// How large the card is, as its page drew it, in points.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Size {
    width: f64,
    height: f64,
    /// How far its menu goes past its top and its bottom.
    above: f64,
    below: f64,
    /// It can be open within the card.
    has_menu: bool,
}

/// Whether the window with the label is that of a card.
pub fn is_its(label: &str) -> bool {
    label.starts_with(LABEL)
}

/// Translates what is selected in the app in front. On the main thread.
pub fn translate_selection(app: &AppHandle, by: By) {
    if permissions::are_given(app, &NEEDED) {
        find(app, by);
        return;
    }
    permissions::once_read(app, NEEDED, move |app| {
        if permissions::are_given(app, &NEEDED) {
            find(app, by);
        } else {
            permissions::open(app, &NEEDED);
        }
    });
}

/// The same for the user of the launcher, once the app they came from has the keyboard. They
/// can have turned the AI features on in between.
pub fn translate_from_launcher(app: &AppHandle) {
    ai::once_closed(app, |app| {
        let handle = app.clone();
        launcher::leave(app, move || translate_selection(&handle, By::Launcher));
    });
}

fn find(app: &AppHandle, by: By) {
    // The card has the keyboard, and with it the keys that would have the app copy.
    if PANEL.has_keyboard().unwrap_or(false) {
        return;
    }
    // The keys are for the launcher while it has the keyboard, over the app in front.
    let front = reading::app_in_front().filter(|_| !launcher::has_keyboard());
    let Some(front) = front else {
        found_nothing(app, by);
        return;
    };
    let mut now = now(app);
    now.last += 1;
    let number = now.last;
    let handle = app.clone();
    let reader = reading::start(app, front, move |told| {
        on_main_thread(&handle, move |app| heard(app, number, told));
    });
    now.finding = Some(Finding {
        number,
        by,
        process: front,
        reader,
    });
}

/// What the app in front says, for the card with the number.
fn heard(app: &AppHandle, number: u64, told: Told) {
    match told {
        Told::Found(found) => {
            let finding = now(app).finding.take_if(|one| one.number == number);
            let Some(finding) = finding else {
                return;
            };
            match found {
                Some(selected) => begin(app, finding, selected),
                // The keys were not for the app that the user went to since.
                None if reading::app_in_front() == Some(finding.process) => {
                    found_nothing(app, finding.by);
                }
                None => {}
            }
        }
        Told::Text(text) => {
            change(app, number, |up| up.showing.text_is(text, Instant::now()));
        }
        Told::HasKeyboard(has) => {
            change(app, number, |up| {
                up.is_over_it = !has;
                None
            });
            lend_keys(app);
        }
        Told::Typed => {
            let waits = desk::waits_for_the_user(app, Which::Card);
            change(app, number, |up| up.showing.typed(waits, Instant::now()));
        }
        Told::Moved(by) => {
            change(app, number, |up| {
                up.by = by;
                let size = up.size?;
                if let Err(error) = PANEL.move_to(shown_at(&up.place.moved(by), size)) {
                    log::error!("failed to have the card go with its text: {error}");
                }
                None
            });
        }
        Told::Pressed => {
            let waits = desk::waits_for_the_user(app, Which::Card);
            change(app, number, |up| {
                up.showing.pressed_outside(waits, Instant::now())
            });
        }
    }
}

/// Nothing is selected that could be translated. The keys go on to the app they were pressed
/// in, which can have something of its own on them.
fn found_nothing(app: &AppHandle, by: By) {
    log::info!("nothing is selected to translate");
    match by {
        By::Hotkey(hotkey) => hotkey::pass_on(app, HOTKEY, hotkey),
        By::Launcher => beep(),
    }
}

/// Shows a card for the text. Asked for the same text again, the card that is there gets the
/// keyboard, for its buttons.
fn begin(app: &AppHandle, finding: Finding, selected: Selected) {
    let is_same = now(app)
        .up
        .as_ref()
        .is_some_and(|up| up.showing.is_seen() && up.text == selected.text);
    if is_same {
        take_keyboard();
        return;
    }
    close(app);
    let_leave(app);
    let Some(screen) = Screen::of(selected.at, &displays::screens()) else {
        log::error!("no display is connected to show a translation on");
        return;
    };
    let place = Place::new(selected.at, &selected.text, screen.usable);
    let Finding { number, reader, .. } = finding;
    if let Err(error) = make(app, number, &place) {
        log::error!("failed to make the card with a translation: {error}");
        return;
    }
    desk::translate_this(app, Which::Card, selected.text.clone());
    let handle = app.clone();
    let in_front = reading::app_in_front() == Some(selected.process);
    reader.rest(!in_front);
    now(app).up = Some(Up {
        number,
        text: selected.text,
        showing: Showing::new(in_front, Instant::now()),
        place,
        by: Point::default(),
        size: None,
        reader,
        is_in_hako: launcher::has_keyboard(),
        is_over_it: false,
        _hands: Hands::watch(selected.process, move |what| {
            heard_of_hands(&handle, number, what);
        }),
    });
    close_once_over(app, number);
}

/// Makes the window of the card and its panel, out of sight. The page is as large as the card
/// can get, and the panel shows the part with the card.
fn make(app: &AppHandle, number: u64, place: &Place) -> Result<(), String> {
    let mut config = windows::config(app, LABEL).clone();
    config.label = label(number);
    let side = if place.grows_up() { "up" } else { "down" };
    config.url = WebviewUrl::App(format!("translation-card.html?grows={side}").into());
    let most = place.frame(f64::INFINITY);
    config.width = most.width;
    config.height = most.height + 2.0 * MENU;
    let window = WebviewWindowBuilder::from_config(app, &config)
        .map(|window| window.on_page_load(keep_running))
        .and_then(WebviewWindowBuilder::build)
        .map_err(|error| error.to_string())?;
    // macOS would not tell a screen reader of it.
    launcher::unhide(app);
    PANEL
        .move_in_cropped(&window, |_| lost_keyboard())
        .and_then(|()| PANEL.crop(most, MENU))
        .and_then(|()| PANEL.show_unseen())
        .inspect_err(|_| let_go(&window))
}

/// The page draws before anyone sees it.
fn keep_running(window: WebviewWindow, load: PageLoadPayload) {
    if matches!(load.event(), PageLoadEvent::Started)
        && let Err(error) = windows::keep_running(window.as_ref())
    {
        log::error!("failed to keep the page of a card running: {error}");
    }
}

fn let_go(window: &WebviewWindow) {
    if let Err(error) = PANEL.move_out(window) {
        log::error!("failed to close the card with a translation: {error}");
    }
    if let Err(error) = window.destroy() {
        log::error!("failed to let go of the page of a card: {error}");
    }
}

fn label(number: u64) -> String {
    format!("{LABEL}{number}")
}

fn window(app: &AppHandle, number: u64) -> Option<WebviewWindow> {
    app.get_webview_window(&label(number))
}

/// The page drew the card that large. Answers with whether a menu has room below it.
#[tauri::command]
pub fn translation_card_sized(app: AppHandle, window: WebviewWindow, size: Size) -> bool {
    let mut now = now(&app);
    let Some(up) = now
        .up
        .as_mut()
        .filter(|up| label(up.number) == window.label())
    else {
        return true;
    };
    let is_first = up.size.replace(size).is_none();
    let (number, place) = (up.number, up.place.moved(up.by));
    drop(now);
    if let Err(error) = crop(&place, size) {
        log::error!("failed to fit the card with a translation: {error}");
    }
    let handle = app.clone();
    let drawn = move || {
        if is_first {
            change(&handle, number, |up| up.showing.page_drew(Instant::now()));
        } else if let Err(error) = PANEL.redraw_shadow() {
            // The menu has one too.
            log::error!("failed to draw the shadow of the card: {error}");
        }
    };
    if let Err(error) = windows::once_drawn(&window, drawn) {
        log::error!("failed to wait for the card to draw: {error}");
    }
    place.has_room_below(size.height, MENU)
}

/// Where the card is, with the menu that is open over it.
fn shown_at(place: &Place, size: Size) -> Frame {
    let card = place.frame(size.height);
    Frame {
        y: card.y - size.above,
        width: size.width,
        height: card.height + size.above + size.below,
        ..card
    }
}

/// Has the panel show that.
fn crop(place: &Place, size: Size) -> Result<(), String> {
    let frame = shown_at(place, size);
    let top = if place.grows_up() {
        place.frame(f64::INFINITY).height - place.frame(size.height).height
    } else {
        0.0
    };
    PANEL.crop(frame, MENU + top - size.above)?;
    PANEL.redraw_shadow()
}

/// Changes the card with the number as `change` says, and does what comes of it.
fn change(app: &AppHandle, number: u64, change: impl FnOnce(&mut Up) -> Option<Do>) {
    let mut now = now(app);
    let Some(up) = now.up.as_mut().filter(|up| up.number == number) else {
        return;
    };
    let what = change(up);
    drop(now);
    let done = match what {
        None => return,
        Some(Do::Close) => {
            close(app);
            return;
        }
        Some(Do::Show) => PANEL
            .redraw_shadow()
            .and_then(|()| PANEL.show_beside(motion::time(motion::COMES_IN))),
        Some(Do::Hide) => {
            fade_away(app, move |app| hide(app, number));
            Ok(())
        }
    };
    if let Err(error) = done {
        log::error!("failed to go on with the card of a translation: {error}");
    }
    lend_keys(app);
}

/// Has the card fade away, and calls `then` after that. One with the keyboard goes at once, as
/// what the user types next is for the app.
fn fade_away(app: &AppHandle, then: impl FnOnce(&AppHandle) + Send + 'static) {
    let takes = if PANEL.has_keyboard().unwrap_or(false) {
        Duration::ZERO
    } else {
        motion::time(motion::GOES_IN)
    };
    if let Err(error) = PANEL.fade_away(takes) {
        log::error!("failed to have the card of a translation fade away: {error}");
    }
    if takes.is_zero() {
        then(app);
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(takes);
        on_main_thread(&app, then);
    });
}

/// Hides the card with the number, unless it is back in sight.
fn hide(app: &AppHandle, number: u64) {
    let is_hidden = now(app)
        .up
        .as_ref()
        .is_some_and(|up| up.number == number && !up.showing.is_seen());
    if is_hidden && let Err(error) = PANEL.hide() {
        log::error!("failed to hide the card of a translation: {error}");
    }
}

/// Takes Escape from the app in front for as long as the card is in sight. A window of Hako
/// that has the keyboard, as the launcher over that app, has Escape for itself.
fn lend_keys(app: &AppHandle) {
    let is_wanted = (now(app).up.as_ref())
        .is_some_and(|up| up.showing.is_seen() && !up.is_in_hako && !up.is_over_it);
    let keys = is_wanted.then_some(Extra {
        hotkey: Hotkey::ESCAPE,
        pressed: pressed_escape,
    });
    hotkey::lend(app, HOTKEY, keys.into_iter().collect());
}

/// It closes the menu of the card, and the card when none is open.
fn pressed_escape(app: &AppHandle) {
    let now = now(app);
    let Some(up) = &now.up else {
        return;
    };
    let (number, has_menu) = (up.number, up.size.is_some_and(|size| size.has_menu));
    drop(now);
    if !has_menu {
        close(app);
    } else if let Err(error) = app.emit_to(label(number), CLOSE_MENU, ()) {
        log::error!("failed to close the menu of the card: {error}");
    }
}

/// The user pressed Escape in the card, which has the keyboard.
#[tauri::command]
pub fn close_translation_card(app: AppHandle) {
    close(&app);
}

/// The user selected some of the translation, which the keys are for from then on.
#[tauri::command]
pub fn translation_card_takes_keyboard() {
    take_keyboard();
}

fn take_keyboard() {
    let taken = PANEL
        .set_takes_keyboard(true)
        .and_then(|()| PANEL.take_keyboard());
    if let Err(error) = taken {
        log::error!("failed to give the keyboard to the card: {error}");
    }
}

fn lost_keyboard() {
    // It may be on its way out.
    let _ = PANEL.set_takes_keyboard(false);
}

/// Closes the card, which fades away when it is in sight. On the main thread.
pub fn close(app: &AppHandle) {
    let up = now(app).up.take();
    let Some(Up {
        number, showing, ..
    }) = up
    else {
        return;
    };
    hotkey::lend(app, HOTKEY, Vec::new());
    now(app).leaving = Some(number);
    if !showing.is_seen() {
        let_leave(app);
        return;
    }
    fade_away(app, move |app| {
        // Another can have taken its place.
        if now(app).leaving == Some(number) {
            let_leave(app);
        }
    });
}

/// Ends the card that fades away, and what was on its way for it. What it shows stays as it is
/// until then.
fn let_leave(app: &AppHandle) {
    let leaving = now(app).leaving.take();
    let Some(number) = leaving else {
        return;
    };
    Which::Card.desk(app).stop();
    Which::Card.desk(app).leave();
    if let Some(window) = window(app, number) {
        let_go(&window);
    }
}

/// The same, and nothing that was asked for shows any more.
pub fn turn_off(app: &AppHandle) {
    now(app).finding = None;
    close(app);
    let_leave(app);
}

/// What the card waited for is there: a download, or the user signed in.
pub fn waited(app: &AppHandle) {
    on_main_thread(app, |app| {
        let up = now(app).up.as_ref().map(|up| up.number);
        if let Some(number) = up {
            change(app, number, |up| up.showing.waited(Instant::now()));
        }
    });
}

/// Whether a card is there, in sight or not.
pub fn is_up(app: &AppHandle) -> bool {
    let now = now(app);
    now.up.is_some() || now.leaving.is_some()
}

/// Looks now and then whether the card was out of sight for so long that it closes.
fn close_once_over(app: &AppHandle, number: u64) {
    let app = app.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(KEPT_FOR / 4);
            let handle = app.clone();
            let is_there = crate::support::system::on_main_thread(&app, move || {
                change(&handle, number, |up| {
                    up.showing.is_over(Instant::now()).then_some(Do::Close)
                });
                now(&handle)
                    .up
                    .as_ref()
                    .is_some_and(|up| up.number == number)
            });
            if is_there != Some(true) {
                return;
            }
        }
    });
}

/// What the user does outside the card.
fn heard_of_hands(app: &AppHandle, number: u64, what: hands::What) {
    use hands::What;
    match what {
        What::AppCame(is_of_the_text) => {
            change(app, number, |up| {
                up.reader.rest(!is_of_the_text);
                up.showing.app_came(is_of_the_text, Instant::now())
            });
        }
        What::InHako(is_in_hako) => {
            if let Some(up) = now(app).up.as_mut().filter(|up| up.number == number) {
                up.is_in_hako = is_in_hako;
            }
            lend_keys(app);
        }
        What::Down(at) => change(app, number, |up| {
            up.showing.press_began();
            up.reader.pressed(at);
            None
        }),
        What::Up => change(app, number, |up| {
            up.reader.let_go();
            None
        }),
        What::AppGone => close(app),
        What::Typed => change(app, number, |up| {
            up.reader.typed();
            None
        }),
        What::Turned(at, by) => change(app, number, |up| {
            up.reader.turned(at, by);
            None
        }),
    }
}

fn on_main_thread(app: &AppHandle, work: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || work(&handle)) {
        log::error!("failed to go on with the card of a translation: {error}");
    }
}

fn now(app: &AppHandle) -> MutexGuard<'_, Now> {
    let state = &app.state::<screen::State>().inner().cards;
    state.0.lock().unwrap_or_else(PoisonError::into_inner)
}
