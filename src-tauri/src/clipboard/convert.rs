//! Makes what each image in the history lacks: a smaller image for the list and
//! the preview, and a PNG in the place of a TIFF. The image is there as it was
//! copied before, so nothing waits for this.
//!
//! One is converted at a time, the latest first, each by a process of its own:
//! the executable of Hako, started with [`ARGUMENT`]. An image can be from
//! anywhere, and one that has macOS crash ends only that process, which gives
//! back all the memory it took as well.

use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::history::History;
use super::image::{self, Image, Images, PNG, TIFF};
use super::message::{self, End, Sender};
use crate::store::Failure;
use crate::system::end_this_process_after;

/// What Hako is started with to convert an image, which it is given through
/// standard input.
const ARGUMENT: &str = "--convert-image";

/// The process ends by itself this long after it started, done or not. The
/// largest photo of an iPhone takes about 5 seconds as a TIFF.
const LIMIT: Duration = Duration::from_secs(30);

/// Which item of its answer is the smaller image, and which the PNG.
const SMALL_ITEM: usize = 0;
const PNG_ITEM: usize = 1;

/// What was made of an image.
#[derive(Debug, PartialEq)]
pub struct Converted {
    /// The smaller image, a PNG too.
    pub small: Vec<u8>,
    /// What takes the place of a TIFF, unless a PNG cannot show the same.
    pub png: Option<Vec<u8>>,
}

/// Converts the images of the history that wait for it, and those that come
/// after each call of what this gives. `command` starts the process that
/// converts one, and `converted` is told the number of each clip that has a new
/// smaller image.
///
/// An image that cannot be converted stays as it is. It is tried again when Hako
/// starts again, and does not hold up the others until then.
pub fn convert_all(
    history: Arc<History>,
    command: impl Fn() -> Command + Send + 'static,
    converted: impl Fn(i64) + Send + 'static,
) -> impl Fn() + Send + 'static {
    let (sender, more) = mpsc::channel();
    // For those that were not converted when Hako ended.
    let _ = sender.send(());
    thread::spawn(move || {
        let mut failed = HashSet::new();
        for () in more {
            if let Err(error) = convert_waiting(&history, &command, &converted, &mut failed) {
                log::error!(
                    "could not look for images to convert: {}",
                    error.into_message()
                );
            }
        }
    });
    move || {
        // It fails only once the thread panicked, which is in the record.
        let _ = sender.send(());
    }
}

fn convert_waiting(
    history: &History,
    command: &impl Fn() -> Command,
    converted: &impl Fn(i64),
    failed: &mut HashSet<i64>,
) -> Result<(), Failure> {
    // Asked again after each, as a newer one can have come.
    while let Some(id) = history
        .unconverted()?
        .into_iter()
        .find(|id| !failed.contains(id))
    {
        match convert_one(history, command(), id) {
            Ok(Some(clip)) => converted(clip),
            // It was deleted meanwhile.
            Ok(None) => {}
            Err(error) => {
                log::error!("could not convert image {id}: {error}");
                failed.insert(id);
            }
        }
    }
    Ok(())
}

/// Converts an image, and gives the number of its clip.
fn convert_one(history: &History, command: Command, id: i64) -> Result<Option<i64>, String> {
    let Some(image) = history.image(id).map_err(Failure::into_message)? else {
        return Ok(None);
    };
    let converted = convert(command, &image)?;
    history
        .converted(id, converted)
        .map_err(Failure::into_message)
}

/// The command that starts this executable to convert an image.
pub fn this_executable(path: &Path) -> Command {
    let mut command = Command::new(path);
    command.arg(ARGUMENT);
    command
}

/// Has a process convert the image, and waits until it is gone.
fn convert(mut command: Command, image: &Image) -> Result<Converted, String> {
    let mut process = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("the process could not be started: {error}"))?;
    let received = match (process.stdin.take(), process.stdout.take()) {
        (Some(to), Some(from)) => {
            // It fails when the process ended already, which its answer tells.
            let _ = ask(to, image);
            message::receive(from)
        }
        _ => message::Received::default(),
    };
    let status = process.wait().map_err(|error| error.to_string())?;
    match received.end {
        Some(End::Whole) => {}
        Some(_) => return Err("it cannot be drawn".to_owned()),
        None => return Err(format!("the process ended with {status}")),
    }
    let mut converted = Converted {
        small: Vec::new(),
        png: None,
    };
    for content in received.contents {
        match content.item {
            PNG_ITEM => converted.png = Some(content.data),
            _ => converted.small = content.data,
        }
    }
    Ok(converted)
}

fn ask(to: impl Write, image: &Image) -> io::Result<()> {
    let mut sender = Sender::new(to);
    sender.image(image)?;
    sender.ended(End::Whole)
}

/// Converts the image that comes through standard input, if this process was
/// started for that, and says whether it was.
pub fn convert_if_asked(mut arguments: impl Iterator<Item = String>) -> bool {
    if !arguments.any(|argument| argument == ARGUMENT) {
        return false;
    }
    end_this_process_after(LIMIT);
    // It fails when Hako is gone, and then nobody waits for it.
    let _ = answer(&image::Mac, io::stdin().lock(), io::stdout().lock());
    true
}

fn answer(images: &impl Images, from: impl Read, to: impl Write) -> io::Result<()> {
    let asked = message::receive(from);
    let (Some(image), Some(_)) = (asked.images.into_iter().next(), asked.end) else {
        // Hako ended while it asked.
        return Ok(());
    };
    let mut sender = Sender::new(to);
    let Some(small) = images.small(&image.data, image.about.small()) else {
        return sender.ended(End::NoImage);
    };
    sender.content(SMALL_ITEM, PNG, &small)?;
    if image.about.form == TIFF
        && let Some(png) = images.png(&image.data)
    {
        sender.content(PNG_ITEM, PNG, &png)?;
    }
    sender.ended(End::Whole)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::path::PathBuf;
    use std::time::Instant;

    use super::*;
    use crate::clipboard::history::key::testing::Memory;
    use crate::clipboard::history::{Clip, Kind};
    use crate::clipboard::image::testing::{CMYK, Fake, image};
    use crate::testing::Folder;

    /// Longer than any of these takes, unless it hangs.
    const PATIENCE: Duration = Duration::from_secs(20);

    /// Some time in December 2026.
    const NOW: i64 = 1_797_000_000_000;

    /// Nothing is too old for the history.
    const SINCE: i64 = 0;

    /// The folder in which a process that plays the one that converts says what
    /// it does.
    const PLAYS: &str = "HAKO_TEST_PLAYS_CONVERTING";

    /// What an image shows that has the process crash, hang, or wait until the
    /// test lets it go on.
    const CRASHES: &str = "crashes";
    const HANGS: &str = "hangs";
    const WAITS: &str = "waits";

    /// As the tests of `recorder.rs` do it: this test starts itself again, and
    /// the pipe it answers through is handed on as another file.
    fn plays(folder: &Folder) -> impl Fn() -> Command + Send + use<> {
        let folder = folder.path().to_owned();
        move || {
            let mut command = Command::new("sh");
            command
                .args(["-c", r#"exec "$0" --exact "$1" 3>&1 1>/dev/null"#])
                .arg(std::env::current_exe().unwrap())
                .arg("clipboard::convert::tests::plays_the_process_that_converts")
                .env(PLAYS, &folder);
            command
        }
    }

    #[test]
    fn plays_the_process_that_converts() {
        let Some(folder) = std::env::var_os(PLAYS).map(PathBuf::from) else {
            return;
        };
        let pipe = OpenOptions::new().write(true).open("/dev/fd/3").unwrap();
        let mut asked = Vec::new();
        io::stdin().read_to_end(&mut asked).unwrap();
        let image = message::receive(&*asked).images.remove(0);
        let shows = String::from_utf8(image.data).unwrap();
        let shows = shows.rsplit(' ').next().unwrap();
        let say = |what: &str| {
            let mut log = OpenOptions::new()
                .create(true)
                .append(true)
                .open(folder.join("log"))
                .unwrap();
            writeln!(log, "{what} {shows}").unwrap();
        };
        say("begins");
        match shows {
            CRASHES => std::process::abort(),
            HANGS => {
                end_this_process_after(Duration::from_secs(1));
                thread::sleep(PATIENCE);
            }
            WAITS => wait("it goes on", || folder.join("go on").exists()),
            _ => {}
        }
        say("ends");
        answer(&Fake, &*asked, pipe).unwrap();
    }

    fn wait(what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < PATIENCE, "{what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn log(folder: &Folder) -> Vec<String> {
        fs::read_to_string(folder.join("log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn open(folder: &Folder) -> Arc<History> {
        let history = History::open(&folder.join("clipboard"), &Memory::default(), SINCE);
        Arc::new(history.unwrap())
    }

    /// Keeps an image, and gives its number.
    fn keep(history: &History, copied_at: i64, image: &Image) -> i64 {
        let clip = Clip {
            kind: Kind::Image,
            copied_at,
            source_app: None,
            text: String::new(),
        };
        let clip = history.keep_images(&clip, vec![image.clone()]).unwrap();
        history.images(clip).unwrap()[0].id
    }

    fn small(history: &History, id: i64) -> Option<String> {
        let small = history.small_image(id).unwrap()?;
        Some(String::from_utf8(small).unwrap())
    }

    fn wait_for_small(history: &History, id: i64) -> String {
        wait("the smaller image is made", || small(history, id).is_some());
        small(history, id).unwrap()
    }

    #[test]
    fn makes_an_image_smaller_and_leaves_it_as_it_is() {
        let folder = Folder::new();
        let history = open(&folder);
        let photo = image("public.jpeg", 6000, 4000, "a cat");
        let icon = image(PNG, 80, 80, "an icon");
        let (photo_id, icon_id) = (keep(&history, NOW, &photo), keep(&history, NOW, &icon));

        let (sender, told) = mpsc::channel();
        let _more = convert_all(Arc::clone(&history), plays(&folder), move |clip| {
            sender.send(clip).unwrap();
        });

        // Of each, once it is there.
        for (clip, _) in history.list(SINCE).unwrap() {
            assert_eq!(told.recv_timeout(PATIENCE), Ok(clip));
            assert!(small(&history, history.images(clip).unwrap()[0].id).is_some());
        }
        assert_eq!(
            wait_for_small(&history, photo_id),
            "public.png 900x600 a cat"
        );
        assert_eq!(
            wait_for_small(&history, icon_id),
            "public.png 80x80 an icon"
        );
        assert_eq!(history.image(photo_id).unwrap().unwrap(), photo);
        assert_eq!(history.image(icon_id).unwrap().unwrap(), icon);
    }

    #[test]
    fn a_long_image_is_not_made_as_small() {
        let folder = Folder::new();
        let history = open(&folder);
        let id = keep(&history, NOW, &image(PNG, 1200, 9000, "a page"));

        let _more = convert_all(Arc::clone(&history), plays(&folder), |_| {});

        assert_eq!(wait_for_small(&history, id), "public.png 760x5700 a page");
    }

    #[test]
    fn a_png_takes_the_place_of_a_tiff_unless_it_cannot_show_the_same() {
        let folder = Folder::new();
        let history = open(&folder);
        let print = image(TIFF, 3000, 2000, CMYK);
        let print_id = keep(&history, NOW - 1, &print);
        let id = keep(&history, NOW, &image(TIFF, 3000, 2000, "a cat"));

        let _more = convert_all(Arc::clone(&history), plays(&folder), |_| {});

        wait_for_small(&history, id);
        assert_eq!(
            history.image(id).unwrap().unwrap(),
            image(PNG, 3000, 2000, "a cat")
        );
        assert_eq!(
            wait_for_small(&history, print_id),
            "public.png 900x600 cmyk"
        );
        assert_eq!(history.image(print_id).unwrap().unwrap(), print);
    }

    #[test]
    fn converts_one_at_a_time_the_latest_first() {
        let folder = Folder::new();
        let history = open(&folder);
        let first = keep(&history, NOW - 3, &image(PNG, 3, 2, WAITS));
        let more = convert_all(Arc::clone(&history), plays(&folder), |_| {});
        wait("it begins", || !log(&folder).is_empty());
        let mut ids = vec![first];
        for (copied_at, shows) in [(NOW - 2, "2"), (NOW, "4"), (NOW - 1, "3")] {
            ids.push(keep(&history, copied_at, &image(PNG, 3, 2, shows)));
            more();
        }
        // Not before the first is done.
        thread::sleep(Duration::from_millis(100));
        assert_eq!(log(&folder), ["begins waits"]);

        fs::write(folder.join("go on"), "").unwrap();

        for id in ids {
            wait_for_small(&history, id);
        }
        let expected = ["waits", "4", "3", "2"]
            .map(|shows| [format!("begins {shows}"), format!("ends {shows}")])
            .concat();
        assert_eq!(log(&folder), expected);
    }

    #[test]
    fn what_cannot_be_converted_stays_and_holds_up_no_other_until_hako_starts_again() {
        for (shows, begins) in [(CRASHES, "begins crashes"), (HANGS, "begins hangs")] {
            let folder = Folder::new();
            let history = open(&folder);
            let next = keep(&history, NOW - 1, &image(PNG, 3, 2, "next"));
            let bad = image(TIFF, 3, 2, shows);
            let bad_id = keep(&history, NOW, &bad);
            let tried = || log(&folder).iter().filter(|line| *line == begins).count();

            let more = convert_all(Arc::clone(&history), plays(&folder), |_| {});
            wait_for_small(&history, next);
            let later = keep(&history, NOW, &image(PNG, 3, 2, "later"));
            more();
            wait_for_small(&history, later);

            assert_eq!(tried(), 1, "{shows}");
            assert_eq!(small(&history, bad_id), None);
            assert_eq!(history.image(bad_id).unwrap().unwrap(), bad);

            let _more = convert_all(Arc::clone(&history), plays(&folder), |_| {});
            wait("it is tried again", || tried() == 2);
        }
    }

    #[test]
    fn goes_on_with_what_was_left_when_hako_ended() {
        let folder = Folder::new();
        let keychain = Memory::default();
        let open = || Arc::new(History::open(&folder.join("clipboard"), &keychain, SINCE).unwrap());
        let id = keep(&open(), NOW, &image(TIFF, 3, 2, "a cat"));

        let history = open();
        let _more = convert_all(Arc::clone(&history), plays(&folder), |_| {});

        assert_eq!(wait_for_small(&history, id), "public.png 3x2 a cat");
    }

    #[test]
    fn an_image_deleted_while_it_is_converted_does_not_come_back() {
        let folder = Folder::new();
        let history = open(&folder);
        let next = keep(&history, NOW - 1, &image(PNG, 3, 2, "next"));
        let id = keep(&history, NOW, &image(TIFF, 3, 2, WAITS));
        let _more = convert_all(Arc::clone(&history), plays(&folder), |_| {});
        wait("it begins", || !log(&folder).is_empty());

        let (clip, _) = history.list(SINCE).unwrap()[0];
        history.delete(clip).unwrap();
        fs::write(folder.join("go on"), "").unwrap();
        wait_for_small(&history, next);

        assert_eq!(history.image(id).unwrap(), None);
        assert_eq!(history.list(SINCE).unwrap().len(), 1);
        let files = fs::read_dir(folder.join("clipboard/images")).unwrap();
        assert_eq!(files.count(), 2, "only those of the next one");
    }

    #[test]
    fn converts_nothing_when_hako_ends_while_it_asks() {
        let mut asked = Vec::new();
        ask(&mut asked, &image(PNG, 3, 2, "a cat")).unwrap();
        for length in 0..asked.len() {
            let mut answered = Vec::new();
            answer(&Fake, &asked[..length], &mut answered).unwrap();
            assert_eq!(answered, b"", "after {length} bytes");
        }
    }

    #[test]
    fn a_process_that_cannot_be_started_is_an_error() {
        let command = Command::new("/there/is/no/such/file");
        assert!(convert(command, &image(PNG, 3, 2, "a cat")).is_err());
    }

    #[test]
    fn starts_hako_itself_to_convert() {
        let command = this_executable("/Applications/Hako.app/Contents/MacOS/hako".as_ref());
        assert_eq!(command.get_args().collect::<Vec<_>>(), [ARGUMENT]);
        assert!(!convert_if_asked(["hako".to_owned()].into_iter()));
    }
}
