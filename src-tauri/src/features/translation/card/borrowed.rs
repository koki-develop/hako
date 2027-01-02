//! Reads the text that is selected in an app which says nothing of it, by having the app copy
//! it, and puts another in its place, by having the app paste that. What was on the clipboard
//! before is read first and put back after, so that the user finds it as it was.
//!
//! The clipboard is read in a process of its own, the executable of Hako started with
//! [`ARGUMENT`], as the clipboard history does and for the same reason: an app can promise
//! what it copied, and hang once it is asked for it.

use std::io::{self, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use super::reading::app_in_front;
use crate::base::copying::{self, ForHako};
use crate::support::clipboard::image;
use crate::support::clipboard::message::{self, Content, End, Received, Sender};
use crate::support::clipboard::{
    self, Board, CONCEALED, FILE, General, OF_THE_FINDER, OF_WEB_APPS, Put, TEXT,
};
use crate::support::keyboard::{self, Letter};
use crate::support::system::{end_this_process_after, on_main_thread};

/// What Hako is started with to read the clipboard, followed by what of it and by the count
/// it has.
const ARGUMENT: &str = "--borrow-clipboard";
/// All of it, to be put back.
const ALL: &str = "all";
/// The text that is copied next.
const NEXT: &str = "next";

/// The process ends by itself this long after it started, with what it has by then.
const LIMIT: Duration = Duration::from_secs(1);

/// How long an app has to copy. The slowest of Safari, Chrome, Firefox and Electron took
/// 149 ms.
const COPIES_WITHIN: Duration = Duration::from_millis(300);
/// How long what is copied after that is still put away.
const COPIES_LATE_WITHIN: Duration = Duration::from_secs(1);
/// How long the text has to come once something is copied: on a busy Mac, it can be later
/// than its style.
const TEXT_COMES_WITHIN: Duration = Duration::from_millis(500);

/// How long an app has to paste. The slowest of Safari, Chrome, Electron and TextEdit took
/// 85 ms.
const PASTES_WITHIN: Duration = Duration::from_secs(5);

/// How often the clipboard is looked at.
const LOOKS_EVERY: Duration = Duration::from_millis(5);
/// The same from Hako itself, on the main thread.
const LOOKS_LATE_EVERY: Duration = Duration::from_millis(50);

/// What VS Code, and what is made from it, copies with a text, among the data of web apps.
const OF_VS_CODE: &str = "vscode-editor-data";
/// What VS Code copies with the line the caret is in, when nothing is selected, among the
/// data of web apps. That is in UTF-16.
const LINE_OF_THE_CARET: &str = "\"isFromEmptySelection\":true";

/// Who has the clipboard: one at a time, as what one puts back would be what another reads.
static TAKEN: Mutex<bool> = Mutex::new(false);
static GIVEN: Condvar = Condvar::new();
/// Counts those who asked for it.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The clipboard is for one alone, until this is dropped.
struct Turn;

impl Turn {
    /// Waits for it. Gives nothing when someone else asked since, who is told instead.
    fn take() -> Option<Turn> {
        let number = ASKED.fetch_add(1, Ordering::Relaxed) + 1;
        let waited = GIVEN.wait_while(taken(), |taken| *taken);
        *waited.unwrap_or_else(PoisonError::into_inner) = true;
        let turn = Turn;
        (ASKED.load(Ordering::Relaxed) == number).then_some(turn)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *taken() = false;
        GIVEN.notify_all();
    }
}

fn taken() -> MutexGuard<'static, bool> {
    TAKEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What an app copied.
pub struct Copied {
    pub text: String,
    /// Its editor says of what is selected in it that there is nothing, once it was asked to say more
    /// than what it copies.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub is_of_vs_code: bool,
}

/// The text that is selected in the app with the process, which has the keyboard. Not on the
/// main thread.
pub fn selected(app: &AppHandle, process: i32) -> Option<Copied> {
    let turn = Turn::take()?;
    // The last thing the user copied is to be in the history before it goes.
    copying::wait_for_copies(app)?;
    let for_hako = ForHako::begin(app)?;
    let count = on_main_thread(app, clipboard::count)?;
    let before = read_before(count)?;
    // It waits for the copy from before the keys are pressed.
    let mut next = start(NEXT, count)?;
    if press(app, process, keyboard::C).is_none() {
        // Nothing is going to come.
        let _ = next.kill();
        let _ = next.wait();
        return None;
    }
    let started = Instant::now();
    let copied = copied(received(next).contents);
    let handle = app.clone();
    if on_main_thread(app, clipboard::count)? == count {
        // The user does not wait for it.
        thread::spawn(move || {
            while started.elapsed() < COPIES_LATE_WITHIN {
                thread::sleep(LOOKS_LATE_EVERY);
                // What is copied from then on can be by the user.
                if keyboard::since_a_press() < started.elapsed() {
                    break;
                }
                if on_main_thread(&handle, clipboard::count) != Some(count) {
                    // What comes with it.
                    thread::sleep(LOOKS_LATE_EVERY);
                    give_back(&handle, before);
                    break;
                }
            }
            drop(for_hako);
            drop(turn);
        });
    } else {
        give_back(&handle, before);
    }
    copied
}

fn copied(contents: Vec<Content>) -> Option<Copied> {
    let is_of_vs_code = contents.iter().any(|content| content.form == OF_VS_CODE);
    let text = contents.into_iter().find(|content| content.form == TEXT)?;
    let text = String::from_utf8(text.data).ok()?;
    Some(Copied {
        text,
        is_of_vs_code,
    })
}

/// Presses the letter with ⌘ in the app. Gives nothing when the user went to another one.
fn press(app: &AppHandle, process: i32, letter: Letter) -> Option<()> {
    let pressed = on_main_thread(app, move || {
        (app_in_front() == Some(process)).then(|| keyboard::press_with_command(letter))
    })??;
    pressed
        .map_err(|error| log::error!("failed to press a key in an app: {error}"))
        .ok()
}

/// Pastes the text in the app with the process, unless it is not to get it any more right
/// before, by then `before` says what the field has. Then it waits until `is_there` says that
/// this changed: put back sooner, what the user copied before would be pasted. When it does
/// not get there, the text stays on the clipboard. Not on the main thread.
pub fn paste<T, E>(
    app: &AppHandle,
    process: i32,
    text: &str,
    before: impl FnOnce() -> Result<T, E>,
    is_there: impl Fn(&T) -> bool,
) -> Option<Result<bool, E>> {
    let _turn = Turn::take()?;
    copying::wait_for_copies(app)?;
    let _for_hako = ForHako::begin(app)?;
    let count = on_main_thread(app, clipboard::count)?;
    let copied_before = read_before(count)?;
    let (handle, text) = (app.clone(), Put::Passing(text.to_owned()));
    let count = on_main_thread(app, move || {
        copying::put(&handle, &text, None).then(clipboard::count)
    })?;
    let Some(count) = count else {
        log::error!("macOS did not take a translation to be pasted");
        return Some(Ok(false));
    };
    // All of this took a while, in which the user can have gone elsewhere.
    let before = match before() {
        Ok(before) => before,
        Err(why) => {
            give_back(app, copied_before);
            return Some(Err(why));
        }
    };
    if press(app, process, keyboard::V).is_none() {
        give_back(app, copied_before);
        return Some(Ok(false));
    }
    let started = Instant::now();
    while !is_there(&before) {
        if started.elapsed() > PASTES_WITHIN {
            return Some(Ok(false));
        }
        thread::sleep(LOOKS_EVERY);
    }
    // The user can have copied something meanwhile.
    if on_main_thread(app, clipboard::count)? == count {
        give_back(app, copied_before);
    }
    Some(Ok(true))
}

/// Has the app undo that. Says whether it was asked. Not on the main thread.
pub fn take_back(app: &AppHandle, process: i32) -> bool {
    press(app, process, keyboard::Z).is_some()
}

/// Puts back what was there. What the app copied goes also when that is nothing.
fn give_back(app: &AppHandle, before: Vec<Content>) {
    let handle = app.clone();
    let is_back = on_main_thread(app, move || {
        copying::put(&handle, &to_put_back(before), None)
    });
    if is_back == Some(false) {
        log::error!("failed to put back what was on the clipboard");
    }
}

/// The files as the Finder copies them, and of all else the text last: an app that takes the
/// first form it knows would leave the styles out.
fn to_put_back(mut contents: Vec<Content>) -> Put {
    let files: Vec<_> = contents
        .iter()
        .filter(|content| content.form == FILE)
        .filter_map(|content| String::from_utf8(content.data.clone()).ok())
        .collect();
    if files.len() == contents.len() && !files.is_empty() {
        return Put::Files(files);
    }
    contents.sort_by_key(|content| (content.item, content.form == TEXT));
    Put::Contents(contents)
}

/// What is there, as much of it as an app gives in time. Nothing when it gave way to what the
/// user just copied, which is not to be lost.
fn read_before(count: i64) -> Option<Vec<Content>> {
    let received = received(start(ALL, count)?);
    (received.end != Some(End::Replaced)).then_some(received.contents)
}

fn start(what: &str, count: i64) -> Option<std::process::Child> {
    let started = std::env::current_exe().and_then(|path| {
        Command::new(path)
            .args([ARGUMENT, what, &count.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    });
    started
        .map_err(|error| log::error!("could not start reading the clipboard: {error}"))
        .ok()
}

/// What the process read until it ended.
fn received(mut process: std::process::Child) -> Received {
    let output = process.stdout.take();
    let received = output.map(message::receive);
    // It is done, or has its limit.
    let _ = process.wait();
    received.unwrap_or_default()
}

/// What of the clipboard Hako was started to read, and the count it had, when it was.
fn asked(mut arguments: impl Iterator<Item = String>) -> Option<(String, i64)> {
    arguments.find(|argument| argument == ARGUMENT)?;
    Some((arguments.next()?, arguments.next()?.parse().ok()?))
}

/// Reads the clipboard to standard output, if this process was started for that, and says
/// whether it was.
pub fn read_if_asked(arguments: impl Iterator<Item = String>) -> bool {
    let Some((what, count)) = asked(arguments) else {
        return false;
    };
    end_this_process_after(LIMIT);
    let sender = Sender::new(io::stdout().lock());
    // It fails when Hako is gone, and then nobody waits for it.
    let _ = if what == NEXT {
        read_next(&General, count, thread::sleep, sender)
    } else {
        read_all(&General, count, sender)
    };
    true
}

/// Reads each form of what is there, the text first, as the rest can take too long. Of files,
/// only where they are, but of an image that came from one, all of it. Nothing of a
/// password: the app it was copied in clears it after a while, and not once Hako put it back.
fn read_all(board: &impl Board, count: i64, mut to: Sender<impl Write>) -> io::Result<()> {
    let items = board.forms();
    if has(&items, CONCEALED) {
        return to.ended(End::NotKept);
    }
    let is_of_the_finder = board.all_forms().iter().any(|form| form == OF_THE_FINDER);
    let has_image = items.iter().flatten().any(|form| image::is_one(form));
    let is_files = has(&items, FILE) && (is_of_the_finder || !has_image);
    for texts in [true, false] {
        for (item, forms) in items.iter().enumerate() {
            for form in forms.iter().filter(|form| (*form == TEXT) == texts) {
                if is_files && form != FILE {
                    continue;
                }
                let data = board.data(item, form);
                if board.count() != count {
                    return to.ended(End::Replaced);
                }
                if let Some(data) = data {
                    to.content(item, form, &data)?;
                }
            }
        }
    }
    to.ended(End::Whole)
}

/// Reads the text that is copied after the count, when it is one to translate.
fn read_next(
    board: &impl Board,
    count: i64,
    pause: impl Fn(Duration),
    mut to: Sender<impl Write>,
) -> io::Result<()> {
    let wait = |limit: Duration, is_there: &mut dyn FnMut() -> bool| {
        let mut waited = Duration::ZERO;
        while !is_there() {
            if waited >= limit {
                return false;
            }
            pause(LOOKS_EVERY);
            waited += LOOKS_EVERY;
        }
        true
    };
    let mut text = None;
    let came = wait(COPIES_WITHIN, &mut || board.count() != count)
        && wait(TEXT_COMES_WITHIN, &mut || {
            text = text_of(board);
            text.is_some()
        });
    // What it is marked with can come after it.
    let items = board.forms();
    if !came || has(&items, CONCEALED) || has(&items, FILE) || says(board, LINE_OF_THE_CARET) {
        return to.ended(End::NotKept);
    }
    if says(board, OF_VS_CODE) {
        to.content(0, OF_VS_CODE, b"")?;
    }
    to.content(0, TEXT, text.unwrap_or_default().as_bytes())?;
    to.ended(End::Whole)
}

/// The text of every item, when one says something.
fn text_of(board: &impl Board) -> Option<String> {
    let texts: Vec<_> = board
        .forms()
        .iter()
        .enumerate()
        .filter(|(_, forms)| forms.iter().any(|form| form == TEXT))
        .filter_map(|(item, _)| String::from_utf8(board.data(item, TEXT)?).ok())
        .collect();
    let text = texts.join("\n");
    (!text.trim().is_empty()).then_some(text)
}

/// Whether it is in what web apps copied beside the text.
fn says(board: &impl Board, mark: &str) -> bool {
    let mark: Vec<u8> = mark.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let of_chromium = OF_WEB_APPS[0];
    has(&board.forms(), of_chromium)
        && board
            .data(0, of_chromium)
            .is_some_and(|data| data.windows(mark.len()).any(|part| part == mark))
}

fn has(items: &[Vec<String>], form: &str) -> bool {
    items.iter().flatten().any(|name| name == form)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::path::PathBuf;

    use super::*;
    use crate::support::clipboard::message::testing::content;

    const HTML: &str = "public.html";
    const PNG: &str = image::PNG;
    const COUNT: i64 = 7;

    type Form = (&'static str, &'static str);

    /// A clipboard where something is copied after so long, which is later than anyone waits
    /// when it is not. Time goes by only while the reader waits.
    struct Fake {
        now: Cell<Duration>,
        after: Cell<Duration>,
        before: Vec<Vec<Form>>,
        next: RefCell<Vec<Vec<Form>>>,
    }

    impl Fake {
        fn is_copied(&self) -> bool {
            self.now.get() >= self.after.get()
        }

        fn items(&self) -> Vec<Vec<Form>> {
            if self.is_copied() {
                self.next.borrow().clone()
            } else {
                self.before.clone()
            }
        }
    }

    impl Board for Fake {
        fn count(&self) -> i64 {
            COUNT + i64::from(self.is_copied())
        }

        fn forms(&self) -> Vec<Vec<String>> {
            let names = |forms: &Vec<Form>| forms.iter().map(|(name, _)| (*name).into()).collect();
            self.items().iter().map(names).collect()
        }

        fn all_forms(&self) -> Vec<String> {
            self.forms().concat()
        }

        fn data(&self, item: usize, form: &str) -> Option<Vec<u8>> {
            let items = self.items();
            let (_, data) = items.get(item)?.iter().find(|(name, _)| *name == form)?;
            if form == OF_WEB_APPS[0] {
                return Some(data.encode_utf16().flat_map(u16::to_le_bytes).collect());
            }
            Some(data.as_bytes().to_owned())
        }

        fn path(&self, _url: &str) -> Option<PathBuf> {
            None
        }
    }

    fn all_of(items: &[&[Form]]) -> Vec<Content> {
        let board = Fake {
            now: Cell::default(),
            after: Cell::new(Duration::MAX),
            before: items.iter().map(|forms| forms.to_vec()).collect(),
            next: RefCell::default(),
        };
        let mut sent = Vec::new();
        read_all(&board, COUNT, Sender::new(&mut sent)).unwrap();
        message::receive(sent.as_slice()).contents
    }

    fn next_after(millis: u64, forms: &[Form]) -> Option<String> {
        copied_after(millis, forms).map(|copied| copied.text)
    }

    fn copied_after(millis: u64, forms: &[Form]) -> Option<Copied> {
        let board = Fake {
            now: Cell::default(),
            after: Cell::new(Duration::from_millis(millis)),
            before: vec![vec![(TEXT, "before")]],
            next: RefCell::new(vec![forms.to_vec()]),
        };
        let pause = |time| board.now.set(board.now.get() + time);
        let mut sent = Vec::new();
        read_next(&board, COUNT, pause, Sender::new(&mut sent)).unwrap();
        copied(message::receive(sent.as_slice()).contents)
    }

    #[test]
    fn one_at_a_time_has_the_clipboard_and_of_those_who_wait_the_last() {
        let first = Turn::take().unwrap();
        let waits = || thread::spawn(|| Turn::take().is_some());
        let asked = |number| {
            while ASKED.load(Ordering::Relaxed) < number {
                thread::yield_now();
            }
        };
        let second = waits();
        asked(2);
        let third = waits();
        asked(3);
        assert!(!second.is_finished() && !third.is_finished());
        drop(first);
        assert_eq!(
            (second.join().unwrap(), third.join().unwrap()),
            (false, true)
        );
    }

    #[test]
    fn what_was_there_goes_back_with_each_form_and_its_text_last() {
        let read = all_of(&[
            &[(HTML, "<b>one</b>"), (TEXT, "one")],
            &[(TEXT, "two"), ("of.an.app", "2")],
        ]);
        assert_eq!(read[0], content(0, TEXT, "one"));
        assert_eq!(
            to_put_back(read),
            Put::Contents(vec![
                content(0, HTML, "<b>one</b>"),
                content(0, TEXT, "one"),
                content(1, "of.an.app", "2"),
                content(1, TEXT, "two"),
            ])
        );
    }

    #[test]
    fn files_go_back_as_files_and_a_password_does_not() {
        let file = "file:///a.txt";
        let read = all_of(&[&[(FILE, file), (TEXT, "a.txt")]]);
        assert_eq!(to_put_back(read), Put::Files(vec![file.to_owned()]));
        assert_eq!(all_of(&[&[(TEXT, "secret"), (CONCEALED, "")]]), []);
        assert_eq!(to_put_back(Vec::new()), Put::Contents(Vec::new()));
    }

    #[test]
    fn an_image_goes_back_with_the_place_it_came_from() {
        let read = all_of(&[&[(FILE, "file:///a.png"), (PNG, "a")]]);
        assert_eq!(
            to_put_back(read),
            Put::Contents(vec![
                content(0, FILE, "file:///a.png"),
                content(0, PNG, "a")
            ])
        );
    }

    #[test]
    fn the_icon_of_a_file_does_not_make_it_an_image() {
        let read = all_of(&[&[(FILE, "file:///a.png"), (PNG, "a"), (OF_THE_FINDER, "")]]);
        assert_eq!(to_put_back(read), Put::Files(vec!["file:///a.png".into()]));
    }

    #[test]
    fn reads_the_text_that_is_copied_and_waits_no_longer_than_a_moment() {
        let forms = [(HTML, "<b>See</b> you."), (TEXT, "See you.")];
        assert_eq!(next_after(115, &forms).as_deref(), Some("See you."));
        assert_eq!(next_after(400, &forms), None);
    }

    #[test]
    fn what_is_no_text_to_translate_is_nothing() {
        let line = r#"{"version":1,"isFromEmptySelection":true,"mode":"rust"}"#;
        let refused: [&[Form]; 5] = [
            &[(TEXT, " \n")],
            &[("public.tiff", "II*")],
            &[(FILE, "file:///a.txt"), (TEXT, "a.txt")],
            &[(TEXT, "secret"), (CONCEALED, "")],
            &[(TEXT, "let a = 1;\n"), (OF_WEB_APPS[0], line)],
        ];
        for forms in refused {
            assert_eq!(next_after(10, forms), None, "{forms:?}");
        }
        let selected = line.replace("true", "false");
        let selected: &'static str = selected.leak();
        let forms = [(TEXT, "let a"), (OF_WEB_APPS[0], selected)];
        assert_eq!(next_after(10, &forms).as_deref(), Some("let a"));
    }

    #[test]
    fn tells_what_the_editor_of_vs_code_copied() {
        let data = r#"vscode-editor-data{"version":1,"isFromEmptySelection":false}"#;
        let is_of_vs_code = |forms: &[Form]| copied_after(10, forms).unwrap().is_of_vs_code;
        assert!(is_of_vs_code(&[(TEXT, "let a"), (OF_WEB_APPS[0], data)]));
        assert!(!is_of_vs_code(&[
            (TEXT, "let a"),
            (OF_WEB_APPS[0], "text/x-slate")
        ]));
    }

    #[test]
    fn is_started_to_read_only_with_the_argument() {
        let arguments = |all: &[&str]| asked(all.iter().map(|one| (*one).to_owned()));
        assert_eq!(arguments(&["hako"]), None);
        assert_eq!(
            arguments(&["hako", ARGUMENT, NEXT, "12"]),
            Some((NEXT.to_owned(), 12))
        );
    }
}
