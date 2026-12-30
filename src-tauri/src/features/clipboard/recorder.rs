//! Has each copy read by a process of its own (`read.rs`) and hands on what it
//! read. One is read at a time: the next copy ends the reading of the one
//! before, as an app that hangs would hold it up. No Tauri types.

use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use log::Level;

use super::lock;
use super::on_the_way::{Counted, OnTheWay};
use super::read;
use super::watch::Found;
use crate::support::clipboard::TEXT;
use crate::support::clipboard::image::Image;
use crate::support::clipboard::message::{self, Content, End, Received};
use crate::support::usage;

/// Something the user copied.
#[derive(Debug, PartialEq)]
pub struct Copied {
    /// The count the clipboard had, which the record names it by.
    pub count: i64,
    pub what: What,
    /// The identifier of the app it was copied in, unless it is not known, as
    /// when it was copied on another device.
    pub source: Option<String>,
    /// In milliseconds since 1970.
    pub at: i64,
}

#[derive(Debug, PartialEq)]
pub enum What {
    Text {
        contents: Vec<Content>,
        /// Whether every form there was is in `contents`.
        whole: bool,
    },
    Images(Vec<Image>),
    /// The place and the bookmark of each file.
    Files(Vec<Content>),
}

impl What {
    /// For the record.
    pub fn name(&self) -> &'static str {
        match self {
            What::Text { .. } => "text",
            What::Images(_) => "images",
            What::Files(_) => "files",
        }
    }
}

pub struct Recorder {
    reading: Arc<Mutex<Reading>>,
    on_the_way: OnTheWay,
    unread: Arc<Unread>,
    next: Sender<Next>,
}

/// What gets into the history next, in the order it came.
enum Next {
    /// A copy to read, found at that time.
    Read(Found, i64, Counted),
    /// What is known already.
    Keep(Copied, Counted),
}

#[derive(Default)]
struct Reading {
    /// The count of the newest copy: an older one is not worth reading.
    newest: Option<i64>,
    process: Option<Child>,
}

/// How many copies were found and are not read yet. Each is gone from the
/// clipboard once something else is put there.
#[derive(Default)]
pub struct Unread {
    count: Mutex<usize>,
    changed: Condvar,
}

impl Unread {
    /// Waits until every copy is read, or not worth reading any more, but not
    /// longer than `limit`.
    pub fn wait(&self, limit: Duration) {
        let count = lock(&self.count);
        let _ = self
            .changed
            .wait_timeout_while(count, limit, |count| *count > 0);
    }

    fn change(&self, change: impl FnOnce(&mut usize)) {
        change(&mut lock(&self.count));
        self.changed.notify_all();
    }
}

impl Recorder {
    /// `command` starts the process that reads the copy with a count, and
    /// `keep` gets what was read. It holds up the copies after it, so it is to
    /// hand on what takes long. A copy is counted in `on_the_way` until then.
    pub fn new(
        command: impl Fn(i64) -> Command + Send + 'static,
        on_the_way: OnTheWay,
        mut keep: impl FnMut(Copied) + Send + 'static,
    ) -> Recorder {
        let reading = Arc::new(Mutex::new(Reading::default()));
        let (sender, copies) = mpsc::channel();
        let shared = Arc::clone(&reading);
        let unread = Arc::<Unread>::default();
        let left = Arc::clone(&unread);
        thread::spawn(move || {
            for next in copies {
                let (found, at, _counted) = match next {
                    Next::Read(found, at, counted) => (found, at, counted),
                    Next::Keep(copied, _counted) => {
                        keep(copied);
                        continue;
                    }
                };
                let count = found.count;
                match read_one(&shared, command(count), found, at) {
                    Ok(copied) => {
                        log::info!("read copy {count}");
                        keep(copied);
                    }
                    Err(why) => record_not_kept(count, why),
                }
                left.change(|count| *count -= 1);
            }
        });
        Recorder {
            reading,
            on_the_way,
            unread,
            next: sender,
        }
    }

    /// Reads the copy, and does not wait for it.
    pub fn read(&self, found: Found) {
        {
            let mut reading = lock(&self.reading);
            reading.newest = Some(found.count);
            if let Some(process) = &mut reading.process
                && let Err(error) = process.kill()
            {
                log::error!("could not stop reading the copy before: {error}");
            }
        }
        self.unread.change(|count| *count += 1);
        // It fails only once the thread panicked, which is in the record.
        let counted = self.on_the_way.count();
        let _ = self.next.send(Next::Read(found, usage::now(), counted));
    }

    /// Keeps text that needs no reading, which left the clipboard at `count`, after
    /// every copy made before it.
    pub fn keep(&self, count: i64, text: &str, source: &str) {
        let copied = Copied {
            count,
            what: What::Text {
                contents: vec![Content::text(text)],
                whole: true,
            },
            source: Some(source.to_owned()),
            at: usage::now(),
        };
        let counted = self.on_the_way.count();
        // As above.
        let _ = self.next.send(Next::Keep(copied, counted));
    }

    pub fn unread(&self) -> Arc<Unread> {
        Arc::clone(&self.unread)
    }
}

/// The command that starts this executable to read the copy with the count.
pub fn this_executable(path: &std::path::Path, count: i64) -> Command {
    let mut command = Command::new(path);
    command.arg(read::ARGUMENT).arg(count.to_string());
    command
}

/// Records why the copy with the count does not get into the history. `why` is
/// written in the code, so nothing of what was copied can be in it.
pub fn record_not_kept(count: i64, why: &'static str) {
    log::info!("did not keep copy {count}: {why}");
}

const A_NEWER_CAME: &str = "a newer copy came";

/// Reads one copy, and waits until the process that reads it is gone. Gives why it
/// is not kept when it is not.
fn read_one(
    reading: &Mutex<Reading>,
    mut command: Command,
    found: Found,
    at: i64,
) -> Result<Copied, &'static str> {
    let started = Instant::now();
    let output = {
        let mut reading = lock(reading);
        if reading.newest != Some(found.count) {
            return Err(A_NEWER_CAME);
        }
        let spawned = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut process = match spawned {
            Ok(process) => process,
            Err(error) => {
                log::error!("could not start reading what was copied: {error}");
                return Err("the process that reads it did not start");
            }
        };
        let output = process.stdout.take().expect("its output is piped");
        reading.process = Some(process);
        output
    };
    let received = message::receive(output);
    let (process, stopped) = {
        let mut reading = lock(reading);
        (reading.process.take(), reading.newest != Some(found.count))
    };
    let status = process.and_then(|mut process| process.wait().ok());
    if let Some((level, trouble)) = trouble(&received, status, stopped, started.elapsed()) {
        log::log!(level, "{trouble}");
    }
    let why_not = why_not_kept(received.end, stopped);
    copied(received, found, at).ok_or(why_not)
}

/// Why nothing is kept of a copy whose reading ended so. `stopped` says that Hako
/// stopped it, for the next copy.
fn why_not_kept(end: Option<End>, stopped: bool) -> &'static str {
    match end {
        // Empty text can be all there was.
        Some(End::Whole | End::NotKept) => "it is nothing Hako keeps",
        Some(End::ForAMoment) => "an app put it there for a moment",
        Some(End::NotAllowed) => "Hako may not control the apps",
        Some(End::Replaced) => A_NEWER_CAME,
        None if stopped => A_NEWER_CAME,
        Some(End::Partial | End::NoImage | End::NoFile) | None => "it was not read whole",
    }
}

/// What was read, if it is worth keeping: any text, even when the rest of it
/// did not come, but only all of the images or files that were copied together.
fn copied(received: Received, found: Found, at: i64) -> Option<Copied> {
    if matches!(
        received.end,
        Some(End::ForAMoment | End::NotKept | End::NotAllowed)
    ) {
        return None;
    }
    let whole = received.end == Some(End::Whole);
    let says_something = |content: &Content| content.form == TEXT && !content.data.is_empty();
    let what = if !received.images.is_empty() {
        whole.then_some(What::Images(received.images))?
    } else if received
        .contents
        .iter()
        .any(|content| content.form == read::FILE)
    {
        whole.then_some(What::Files(received.contents))?
    } else if received.contents.iter().any(says_something) {
        What::Text {
            contents: received.contents,
            whole,
        }
    } else {
        return None;
    };
    Some(Copied {
        count: found.count,
        what,
        source: found.source.filter(|_| !received.from_another_device),
        at,
    })
}

/// What went wrong while a copy was read, for the record: why and after how
/// long, and nothing of what was copied. `stopped` says that Hako stopped it,
/// for the next copy.
fn trouble(
    received: &Received,
    status: Option<ExitStatus>,
    stopped: bool,
    after: Duration,
) -> Option<(Level, String)> {
    let mut level = Level::Error;
    let why = match received.end {
        Some(End::Partial) => "the app it was copied in did not give all of it".to_owned(),
        Some(End::NoImage) => "an image is none that macOS can read".to_owned(),
        Some(End::NoFile) => "macOS cannot tell where a file is".to_owned(),
        Some(_) => return None,
        None if stopped => return None,
        None => match status {
            Some(status) if status.signal() == Some(libc::SIGALRM) => {
                if received.began {
                    "it took too long".to_owned()
                } else {
                    // Most likely, an app only cleared the clipboard.
                    level = Level::Info;
                    "nothing came".to_owned()
                }
            }
            Some(status) => format!("the process that reads it ended with {status}"),
            None => "the process that reads it was lost".to_owned(),
        },
    };
    let trouble = format!(
        "did not read all that was copied: {why} (after {:.1} s, with {} forms read)",
        after.as_secs_f64(),
        received.contents.len() + received.images.len()
    );
    Some((level, trouble))
}

/// A process that plays the one that reads, for the tests of what follows it.
#[cfg(test)]
pub mod testing {
    use std::process::Command;

    use crate::testing::another_process;

    /// What a process plays in the place of the one that reads, by the count of
    /// the copy.
    pub const PLAYS: &str = "HAKO_TEST_PLAYS_READING";
    /// Reads a text.
    pub const READS: i64 = 1;

    pub fn plays(count: i64) -> Command {
        let mut command =
            another_process("features::clipboard::recorder::tests::plays_the_process_that_reads");
        command.env(PLAYS, count.to_string());
        command
    }
}

#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};

    use super::testing::{PLAYS, READS, plays};
    use super::*;
    use crate::features::clipboard::files::BOOKMARK;
    use crate::features::clipboard::files::testing::{PHOTO, REPORT};
    use crate::features::clipboard::platform::block_every_signal;
    use crate::support::clipboard::image::testing::image;
    use crate::support::clipboard::message::Sender as Messages;
    use crate::support::clipboard::message::testing::content;
    use crate::support::system::end_this_process_after;
    use crate::testing::{Folder, PATIENCE, keep_the_record, recorded_with, wait};

    /// Where a process that hangs leaves a file once it has sent its text.
    const SENT: &str = "HAKO_TEST_SENT";
    const SENDS_TEXT_AND_HANGS: i64 = 2;
    const HANGS: i64 = 3;
    const FINDS_NOTHING_IN_TIME: i64 = 4;
    const IS_CUT_OFF: i64 = 5;
    const FAILS: i64 = 6;
    const FINDS_WHAT_IS_NOT_KEPT: i64 = 7;
    const FINDS_WHAT_IS_FOR_A_MOMENT: i64 = 8;
    const IS_FROM_ANOTHER_DEVICE: i64 = 9;
    const FINDS_EMPTY_TEXT: i64 = 10;
    const READS_IMAGES: i64 = 11;
    const READS_AN_IMAGE_AND_HANGS: i64 = 12;
    const READS_FILES: i64 = 13;
    const READS_A_FILE_AND_HANGS: i64 = 14;
    const MAY_NOT_READ: i64 = 15;

    #[test]
    fn plays_the_process_that_reads() {
        let Ok(plays) = std::env::var(PLAYS) else {
            return;
        };
        let pipe = OpenOptions::new().write(true).open("/dev/fd/3").unwrap();
        let mut messages = Messages::new(&pipe);
        let hang = || thread::sleep(PATIENCE * 2);
        match plays.parse().unwrap() {
            READS => {
                messages.began(false).unwrap();
                messages.content(0, TEXT, b"text").unwrap();
                messages.ended(End::Whole).unwrap();
            }
            SENDS_TEXT_AND_HANGS => {
                end_this_process_after(Duration::from_secs(1));
                messages.began(false).unwrap();
                messages.content(0, TEXT, b"text").unwrap();
                hang();
            }
            HANGS => {
                messages.began(false).unwrap();
                messages.content(0, TEXT, b"hangs").unwrap();
                if let Some(sent) = std::env::var_os(SENT) {
                    std::fs::write(sent, "").unwrap();
                }
                hang();
            }
            FINDS_NOTHING_IN_TIME => {
                end_this_process_after(Duration::from_secs(1));
                hang();
            }
            IS_CUT_OFF => {
                use std::io::Write;
                messages.began(false).unwrap();
                messages.content(0, TEXT, b"text").unwrap();
                (&pipe)
                    .write_all(
                        b"{\"content\":{\"item\":0,\"form\":\"public.rtf\",\"length\":9}}\n{",
                    )
                    .unwrap();
                std::process::exit(3);
            }
            FAILS => std::process::exit(3),
            FINDS_WHAT_IS_NOT_KEPT => messages.ended(End::NotKept).unwrap(),
            MAY_NOT_READ => messages.ended(End::NotAllowed).unwrap(),
            FINDS_WHAT_IS_FOR_A_MOMENT => {
                messages.began(false).unwrap();
                messages.content(0, TEXT, b"text").unwrap();
                messages.ended(End::ForAMoment).unwrap();
            }
            IS_FROM_ANOTHER_DEVICE => {
                messages.began(true).unwrap();
                messages.content(0, TEXT, b"text").unwrap();
                messages.ended(End::Whole).unwrap();
            }
            FINDS_EMPTY_TEXT => {
                messages.began(false).unwrap();
                messages.content(0, TEXT, b"").unwrap();
                messages.content(0, "public.html", b"<b>").unwrap();
                messages.ended(End::Whole).unwrap();
            }
            READS_IMAGES => {
                messages.began(false).unwrap();
                for image in images() {
                    messages.image(&image).unwrap();
                }
                messages.ended(End::Whole).unwrap();
            }
            READS_AN_IMAGE_AND_HANGS => {
                end_this_process_after(Duration::from_secs(1));
                messages.began(false).unwrap();
                messages.image(&images()[0]).unwrap();
                hang();
            }
            READS_FILES => {
                messages.began(false).unwrap();
                for file in files() {
                    messages.content(file.item, &file.form, &file.data).unwrap();
                }
                messages.ended(End::Whole).unwrap();
            }
            READS_A_FILE_AND_HANGS => {
                end_this_process_after(Duration::from_secs(1));
                messages.began(false).unwrap();
                for file in &files()[..2] {
                    messages.content(file.item, &file.form, &file.data).unwrap();
                }
                hang();
            }
            _ => unreachable!(),
        }
    }

    fn images() -> Vec<Image> {
        ["a cat", "a dog"]
            .map(|shows| image("public.png", 3, 2, shows))
            .to_vec()
    }

    /// The place and the bookmark of two files.
    fn files() -> Vec<Content> {
        [REPORT, PHOTO]
            .iter()
            .enumerate()
            .flat_map(|(item, place)| [read::FILE, BOOKMARK].map(|form| content(item, form, place)))
            .collect()
    }

    fn recorder() -> (Recorder, Receiver<Copied>) {
        recorder_that_starts(plays)
    }

    fn recorder_that_starts(
        command: impl Fn(i64) -> Command + Send + 'static,
    ) -> (Recorder, Receiver<Copied>) {
        let (keep, kept) = channel();
        let recorder = Recorder::new(command, OnTheWay::default(), move |copied| {
            let _ = keep.send(copied);
        });
        (recorder, kept)
    }

    fn found(count: i64) -> Found {
        Found {
            count,
            source: Some("com.apple.Safari".to_owned()),
        }
    }

    /// The text, whether it is whole, and the app it is from.
    fn next(kept: &Receiver<Copied>) -> (Vec<u8>, bool, Option<String>) {
        let copied = kept.recv_timeout(PATIENCE).expect("a copy is kept");
        let What::Text { contents, whole } = copied.what else {
            panic!("it is text: {copied:?}");
        };
        assert_eq!(contents.len(), 1, "{contents:?}");
        (contents[0].data.clone(), whole, copied.source)
    }

    fn safari() -> Option<String> {
        found(0).source
    }

    #[test]
    fn keeps_what_a_process_read() {
        let (recorder, kept) = recorder();
        let before = usage::now();
        recorder.read(found(READS));
        let copied = kept.recv_timeout(PATIENCE).unwrap();
        assert!(copied.at >= before && copied.at <= usage::now());
        assert_eq!(copied.source, safari());
        assert_eq!(
            copied.what,
            What::Text {
                contents: vec![Content::text("text")],
                whole: true
            }
        );
    }

    #[test]
    fn keeps_text_of_hako_without_reading_after_the_copies_before_it() {
        let (recorder, kept) = recorder();
        recorder.read(found(READS));
        recorder.keep(0, "25.4 cm", "me.koki.hako");
        assert_eq!(next(&kept), (b"text".to_vec(), true, safari()));
        let hako = Some("me.koki.hako".to_owned());
        assert_eq!(next(&kept), (b"25.4 cm".to_vec(), true, hako));
    }

    #[test]
    fn a_copy_is_waited_for_until_it_is_read_but_not_longer() {
        let (recorder, kept) = recorder();
        let unread = recorder.unread();
        // There is nothing to wait for.
        unread.wait(PATIENCE);

        recorder.read(found(READS));
        unread.wait(PATIENCE);
        assert!(kept.try_recv().is_ok());

        recorder.read(found(HANGS));
        let started = Instant::now();
        unread.wait(Duration::from_millis(50));
        assert!(started.elapsed() < PATIENCE);
        // The next copy ends the one that hangs, and is read then.
        recorder.read(found(READS));
        unread.wait(PATIENCE);
        assert_eq!(
            kept.try_iter().last().map(|copied| copied.source),
            Some(safari())
        );
    }

    #[test]
    fn keeps_the_text_of_an_app_that_hangs_once_the_process_ends_itself() {
        let (recorder, kept) = recorder();
        recorder.read(found(SENDS_TEXT_AND_HANGS));
        assert_eq!(next(&kept), (b"text".to_vec(), false, safari()));
    }

    #[test]
    fn keeps_images_only_once_all_of_them_came() {
        let (recorder, kept) = recorder();
        recorder.read(found(READS_AN_IMAGE_AND_HANGS));
        // It ends by itself: the next copy would end it.
        assert_eq!(
            kept.recv_timeout(Duration::from_secs(2)),
            Err(RecvTimeoutError::Timeout)
        );
        recorder.read(found(READS_IMAGES));
        let copied = kept.recv_timeout(PATIENCE).unwrap();
        assert_eq!(
            (copied.what, copied.source),
            (What::Images(images()), safari())
        );
    }

    #[test]
    fn keeps_files_only_once_all_of_them_came() {
        let (recorder, kept) = recorder();
        recorder.read(found(READS_A_FILE_AND_HANGS));
        // It ends by itself: the next copy would end it.
        assert_eq!(
            kept.recv_timeout(Duration::from_secs(2)),
            Err(RecvTimeoutError::Timeout)
        );
        recorder.read(found(READS_FILES));
        let copied = kept.recv_timeout(PATIENCE).unwrap();
        assert_eq!(
            (copied.what, copied.source),
            (What::Files(files()), safari())
        );
    }

    #[test]
    fn keeps_no_files_when_not_all_came() {
        for end in [None, Some(End::Replaced), Some(End::NoFile)] {
            let received = Received {
                began: true,
                contents: files()[..2].to_vec(),
                end,
                ..Received::default()
            };
            assert_eq!(super::copied(received, found(0), 0), None, "{end:?}");
        }
    }

    #[test]
    fn the_next_copy_ends_the_reading_of_the_one_before() {
        let folder = Folder::new();
        let sent = folder.join("sent");
        let (recorder, kept) = recorder_that_starts({
            let sent = sent.clone();
            move |count| {
                let mut command = plays(count);
                command.env(SENT, &sent);
                command
            }
        });
        recorder.read(found(HANGS));
        wait("it sent its text", || sent.exists());
        recorder.read(found(READS));
        assert_eq!(next(&kept), (b"hangs".to_vec(), false, safari()));
        assert_eq!(next(&kept), (b"text".to_vec(), true, safari()));
    }

    #[test]
    fn copies_right_after_each_other_do_not_hold_up_the_last() {
        let (recorder, kept) = recorder();
        for _ in 0..20 {
            recorder.read(found(HANGS));
        }
        recorder.read(found(READS));
        while next(&kept).0 != b"text" {}
    }

    #[test]
    fn keeps_nothing_where_there_is_no_text_to_keep() {
        for nothing in [
            FINDS_NOTHING_IN_TIME,
            FAILS,
            FINDS_WHAT_IS_NOT_KEPT,
            MAY_NOT_READ,
            FINDS_WHAT_IS_FOR_A_MOMENT,
            FINDS_EMPTY_TEXT,
        ] {
            let (recorder, kept) = recorder();
            recorder.read(found(nothing));
            // The thread that reads ends once it is done and nothing more can
            // come.
            drop(recorder);
            assert_eq!(
                kept.recv_timeout(PATIENCE),
                Err(RecvTimeoutError::Disconnected),
                "{nothing}"
            );
        }
    }

    #[test]
    fn leaves_out_a_form_that_did_not_come_whole() {
        let (recorder, kept) = recorder();
        recorder.read(found(IS_CUT_OFF));
        assert_eq!(next(&kept), (b"text".to_vec(), false, safari()));
    }

    #[test]
    fn does_not_say_which_app_is_in_front_of_what_another_device_copied() {
        let (recorder, kept) = recorder();
        recorder.read(found(IS_FROM_ANOTHER_DEVICE));
        assert_eq!(next(&kept), (b"text".to_vec(), true, None));
    }

    #[test]
    fn goes_on_when_a_process_cannot_be_started() {
        let (recorder, kept) = recorder_that_starts(|count| match count {
            READS => plays(READS),
            _ => Command::new("/there/is/no/such/file"),
        });
        recorder.read(found(0));
        thread::sleep(Duration::from_millis(100));
        recorder.read(found(READS));
        assert_eq!(next(&kept).0, b"text");
    }

    /// The whole line each time, as nothing of what was copied is to be in it.
    #[test]
    fn records_why_a_copy_is_not_kept() {
        keep_the_record();
        // Counts that no other test has.
        for (count, plays_what, why) in [
            (9001, FINDS_WHAT_IS_NOT_KEPT, "it is nothing Hako keeps"),
            (9002, FINDS_EMPTY_TEXT, "it is nothing Hako keeps"),
            (
                9003,
                FINDS_WHAT_IS_FOR_A_MOMENT,
                "an app put it there for a moment",
            ),
            (9004, MAY_NOT_READ, "Hako may not control the apps"),
            (9005, FAILS, "it was not read whole"),
            (9006, READS_A_FILE_AND_HANGS, "it was not read whole"),
        ] {
            let (recorder, kept) = recorder_that_starts(move |_| plays(plays_what));
            recorder.read(found(count));
            drop(recorder);
            assert_eq!(
                kept.recv_timeout(PATIENCE),
                Err(RecvTimeoutError::Disconnected)
            );
            assert_eq!(
                recorded_with(&format!("copy {count}")),
                [(Level::Info, format!("did not keep copy {count}: {why}"))]
            );
        }
    }

    #[test]
    fn a_copy_is_not_kept_for_a_newer_one_or_when_no_process_starts() {
        let reading = |newest| {
            Mutex::new(Reading {
                newest: Some(newest),
                process: None,
            })
        };
        let read = |newest, command| super::read_one(&reading(newest), command, found(READS), 0);
        assert_eq!(read(READS + 1, plays(READS)), Err(A_NEWER_CAME));
        assert_eq!(
            read(READS, Command::new("/there/is/no/such/file")),
            Err("the process that reads it did not start")
        );
        // Hako stopped it, or it saw the next copy itself.
        assert_eq!(super::why_not_kept(None, true), A_NEWER_CAME);
        assert_eq!(
            super::why_not_kept(Some(End::Replaced), false),
            A_NEWER_CAME
        );
    }

    #[test]
    fn records_why_and_when_a_copy_was_not_read_whole_and_nothing_of_it() {
        let status = |raw| Some(ExitStatus::from_raw(raw));
        let (timed_out, exited) = (status(libc::SIGALRM), status(3 << 8));
        let received = |end| Received {
            began: true,
            contents: vec![Content::text("secret")],
            end,
            ..Received::default()
        };
        let nothing = Received::default();
        let after = Duration::from_millis(5020);
        let trouble =
            |received: &Received, status, stopped| super::trouble(received, status, stopped, after);

        assert_eq!(
            trouble(&received(None), timed_out, false).unwrap(),
            (
                Level::Error,
                "did not read all that was copied: it took too long (after 5.0 s, with 1 forms read)"
                    .to_owned()
            )
        );
        assert_eq!(
            trouble(&Received::default(), timed_out, false).unwrap(),
            (
                Level::Info,
                "did not read all that was copied: nothing came (after 5.0 s, with 0 forms read)"
                    .to_owned()
            )
        );
        for (received, status) in [
            (received(Some(End::Partial)), status(0)),
            (
                Received {
                    contents: files(),
                    ..received(Some(End::NoFile))
                },
                status(0),
            ),
            (received(None), exited),
            (nothing, exited),
            (Received::default(), None),
        ] {
            let (level, trouble) = trouble(&received, status, false).expect("it is recorded");
            assert_eq!(level, Level::Error, "{trouble}");
            assert!(!trouble.contains("secret"), "{trouble}");
            assert!(!trouble.contains("report"), "{trouble}");
        }
        // Nothing went wrong: it was read, or Hako stopped it.
        assert_eq!(trouble(&received(Some(End::Whole)), status(0), false), None);
        assert_eq!(
            trouble(&received(Some(End::Replaced)), status(0), false),
            None
        );
        assert_eq!(trouble(&received(None), status(libc::SIGKILL), true), None);
    }

    #[test]
    fn a_process_that_hangs_ends_itself_when_hako_is_gone() {
        let mut process = plays(FINDS_NOTHING_IN_TIME)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        drop(process.stdout.take());
        assert_eq!(process.wait().unwrap().signal(), Some(libc::SIGALRM));
    }

    /// The threads macOS runs queued work on block signals, and a process
    /// inherits what the thread that starts it blocks.
    #[test]
    fn a_process_that_hangs_ends_itself_whichever_thread_starts_it() {
        let starts = thread::spawn(|| {
            block_every_signal();
            plays(FINDS_NOTHING_IN_TIME).spawn().unwrap()
        });
        let mut process = starts.join().unwrap();
        let started = Instant::now();
        let ended = loop {
            if let Some(status) = process.try_wait().unwrap() {
                break status.signal();
            }
            if started.elapsed() > PATIENCE {
                process.kill().unwrap();
                process.wait().unwrap();
                break None;
            }
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(ended, Some(libc::SIGALRM));
    }

    #[test]
    fn starts_hako_itself_to_read() {
        let command = this_executable("/Applications/Hako.app/Contents/MacOS/hako".as_ref(), 12);
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [read::ARGUMENT, "12"]
        );
    }
}
