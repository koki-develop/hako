//! What the user puts into what they say to a Bot: where a file is, and an image in a
//! form that Claude takes. No Tauri types.
//!
//! A disk that does not answer holds up whoever asks it anything, macOS can ask the user
//! before a file is opened, and an image can be from anywhere. So all of that is done in
//! a process of its own: the executable of Hako, started with [`ARGUMENT`].

pub mod platform;

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use percent_encoding::percent_decode_str;

use super::picture::About;
use crate::features::clipboard::image::{Images, Mac, is_named_as_one};
use crate::features::clipboard::message::{self, End, Sender};
use crate::support::system::end_this_process_after;

/// What Hako is started with for this. It is told what to look at through standard
/// input, as every app can see the arguments of a process.
const ARGUMENT: &str = "--read-attached";

/// How long it can take, also when macOS asks the user whether Hako may open the file.
const LIMIT: Duration = Duration::from_secs(60);

/// The longer side that an image has at most, in pixels, when another one is made of it.
/// Claude Code makes those that are larger as large as this.
const SIDE: u32 = 2000;

/// The names of what the two processes tell each other.
const URL: &str = "url";
const PATH: &str = "path";
const DATA: &str = "data";

/// What there is to look at.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// The URL of a file or folder, as macOS has it.
    Url(String),
    /// What is in a file that is nowhere.
    Data(Vec<u8>),
}

#[derive(Debug, Default, PartialEq)]
pub struct Found {
    /// Where the file is. The one of a folder ends with a slash.
    pub path: Option<String>,
    /// What Claude Code is given when it is an image.
    pub image: Option<Vec<u8>>,
}

/// Has a process look at it, and waits for that.
pub fn look(source: Source) -> io::Result<Found> {
    let mut command = Command::new(std::env::current_exe()?);
    command.arg(ARGUMENT);
    // What the process told until its own end is worth something.
    look_with(command, source, LIMIT + Duration::from_secs(1))
}

fn look_with(mut command: Command, source: Source, limit: Duration) -> io::Result<Found> {
    let mut process = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let pipes = process.stdin.take().zip(process.stdout.take());
    let written = match &source {
        Source::Url(url) => written_in(url),
        Source::Data(_) => None,
    };
    let (sender, answer) = mpsc::channel();
    // A disk can hold the process up so that not even the system can end it. Only this
    // thread waits for it then.
    thread::spawn(move || {
        let received = pipes.map(|(to, from)| {
            // It fails when the process ended already, which its answer tells.
            let _ = ask(to, &source);
            message::receive(from)
        });
        let _ = process.wait();
        // It fails when the answer came too late.
        let _ = sender.send(received.unwrap_or_default());
    });
    let received = answer.recv_timeout(limit).unwrap_or_default();
    if received.end.is_none() {
        log::error!("did not get to look at something that was attached");
    }
    let mut found = Found::default();
    for content in received.contents {
        match content.form.as_str() {
            PATH => found.path = String::from_utf8(content.data).ok(),
            _ => found.image = Some(content.data),
        }
    }
    // Claude Code is told where the file is in any case.
    found.path = found.path.or(written);
    Ok(found)
}

fn ask(to: impl Write, source: &Source) -> io::Result<()> {
    let mut sender = Sender::new(to);
    match source {
        Source::Url(url) => sender.content(0, URL, url.as_bytes())?,
        Source::Data(data) => sender.content(0, DATA, data)?,
    }
    sender.ended(End::Whole)
}

/// The path that is written in the URL. The Finder can give one that has a number in
/// its place, which only the disk can tell more of.
fn written_in(url: &str) -> Option<String> {
    let path = percent_decode_str(url.strip_prefix("file://")?);
    let path = path.decode_utf8().ok()?;
    (path.starts_with('/') && !path.starts_with("/.file/")).then(|| path.into_owned())
}

/// Looks at what standard input tells of, if this process was started for that, and says
/// whether it was.
pub fn look_if_asked(mut arguments: impl Iterator<Item = String>) -> bool {
    if !arguments.any(|argument| argument == ARGUMENT) {
        return false;
    }
    end_this_process_after(LIMIT);
    // It fails when Hako is gone, and then nobody waits for it.
    let _ = answer(
        &Mac,
        platform::path,
        io::stdin().lock(),
        io::stdout().lock(),
    );
    true
}

fn answer(
    images: &impl Images,
    path: impl Fn(&str) -> Option<PathBuf>,
    from: impl Read,
    to: impl Write,
) -> io::Result<()> {
    let mut sender = Sender::new(to);
    for asked in message::receive(from).contents {
        let data = if asked.form == URL {
            let url = String::from_utf8_lossy(&asked.data);
            let Some(path) = path(&url) else {
                continue;
            };
            let (shown, is_folder) = (path.to_string_lossy(), path.is_dir());
            let end = if is_folder && !shown.ends_with('/') {
                "/"
            } else {
                ""
            };
            // First, as opening it can take long.
            sender.content(0, PATH, format!("{shown}{end}").as_bytes())?;
            if is_folder || !is_of_image(&path) {
                continue;
            }
            fs::read(path).unwrap_or_default()
        } else {
            asked.data
        };
        if let Some(image) = for_claude(images, data) {
            sender.content(0, DATA, &image)?;
        }
    }
    sender.ended(End::Whole)
}

/// Whether a file is named as an image. No other is opened, as macOS can ask the user
/// before, and a photo in the form of a camera or a drawing in layers is more than what an
/// image shows of it. The page has the same names.
pub fn is_of_image(path: &Path) -> bool {
    is_named_as_one(path)
        || path.extension().is_some_and(|extension| {
            let mut others = ["webp", "heif", "bmp"].iter();
            others.any(|known| extension.eq_ignore_ascii_case(known))
        })
}

/// The image as it is, or one that is made of what macOS shows of it: when Claude would
/// not take it or would see it turned, and when it broke off. None when macOS shows
/// nothing of it.
fn for_claude(images: &impl Images, data: Vec<u8>) -> Option<Vec<u8>> {
    images.about(&data)?;
    if About::of(&data).is_some() && images.is_whole_and_upright(&data) {
        return Some(data);
    }
    images.small(&data, SIDE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::bots::picture::testing::png;
    use crate::features::clipboard::image;
    use crate::testing::Folder;

    /// Knows images that Claude takes, and "heic". Those that end in one of the words
    /// are not to be given as they are.
    struct Fake;

    const SMALL: &[u8] = b"small";
    const TURNED: &[u8] = b"turned";
    /// So early that nothing of it can be shown.
    const BROKEN: &[u8] = b"broken";

    impl Images for Fake {
        fn about(&self, data: &[u8]) -> Option<image::About> {
            let is_one = About::of(data).is_some() || data == b"heic";
            is_one.then(|| image::About {
                form: String::new(),
                width: 1,
                height: 1,
            })
        }

        fn small(&self, data: &[u8], side: u32) -> Option<Vec<u8>> {
            (side == SIDE && !data.ends_with(BROKEN)).then(|| SMALL.to_owned())
        }

        fn png(&self, _: &[u8]) -> Option<Vec<u8>> {
            None
        }

        fn is_whole_and_upright(&self, data: &[u8]) -> bool {
            !data.ends_with(TURNED) && !data.ends_with(BROKEN)
        }
    }

    fn ending_in(word: &[u8]) -> Vec<u8> {
        [&png(3, 2)[..], word].concat()
    }

    fn found(source: &Source) -> Found {
        let mut asked = Vec::new();
        ask(&mut asked, source).unwrap();
        let mut told = Vec::new();
        let path = |url: &str| written_in(url).map(PathBuf::from);
        answer(&Fake, path, &asked[..], &mut told).unwrap();
        let received = message::receive(&told[..]);
        assert_eq!(received.end, Some(End::Whole));
        let mut found = Found::default();
        for content in received.contents {
            match content.form.as_str() {
                PATH => found.path = Some(String::from_utf8(content.data).unwrap()),
                _ => found.image = Some(content.data),
            }
        }
        found
    }

    #[test]
    fn an_image_is_given_as_it_is_or_as_one_that_claude_takes() {
        for (data, image) in [
            (png(3, 2), Some(png(3, 2))),
            (ending_in(TURNED), Some(SMALL.to_owned())),
            (ending_in(BROKEN), None),
            (b"heic".to_vec(), Some(SMALL.to_owned())),
            (b"text".to_vec(), None),
        ] {
            let found = found(&Source::Data(data));
            assert_eq!(found, Found { path: None, image });
        }
    }

    #[test]
    fn only_a_file_that_is_named_as_an_image_is_opened() {
        let folder = Folder::new();
        for (name, data, image) in [
            ("a b.png", png(3, 2), Some(png(3, 2))),
            ("a.WEBP", ending_in(TURNED), Some(SMALL.to_owned())),
            ("b.webp", ending_in(BROKEN), None),
            // It is none after all.
            ("b.png", b"text".to_vec(), None),
            ("a.txt", png(3, 2), None),
        ] {
            let path = folder.join(name);
            fs::write(&path, data).unwrap();
            let path = path.to_str().unwrap();
            let url = format!("file://{}", path.replace(' ', "%20"));
            let path = Some(path.to_owned());
            assert_eq!(found(&Source::Url(url)), Found { path, image }, "{name}");
        }
        // The name says nothing of a folder.
        fs::create_dir(folder.join("c.png")).unwrap();
        let path = folder.join("c.png/").to_str().unwrap().to_owned();
        for url in [path.trim_end_matches('/'), &path] {
            let found = found(&Source::Url(format!("file://{url}")));
            assert_eq!(found.path.as_ref(), Some(&path));
            assert_eq!(found.image, None);
        }
        let gone = folder.join("gone.png").to_str().unwrap().to_owned();
        let found = found(&Source::Url(format!("file://{gone}")));
        assert_eq!((found.path, found.image), (Some(gone), None));
    }

    #[test]
    fn a_disk_that_does_not_answer_leaves_where_the_file_is() {
        let look = |url: &str| {
            let mut command = Command::new("sleep");
            command.arg("20");
            let source = Source::Url(url.into());
            look_with(command, source, Duration::from_millis(50)).unwrap()
        };
        assert_eq!(look("file:///a%20b.png").path, Some("/a b.png".into()));
        assert_eq!(look("file:///.file/id=1.2"), Found::default());
    }

    #[test]
    fn what_was_told_before_the_process_ended_counts() {
        let folder = Folder::new();
        let told = folder.join("told");
        let mut sender = Sender::new(fs::File::create(&told).unwrap());
        sender.content(0, PATH, b"/a.png").unwrap();
        drop(sender);
        // Not the end, which follows at once.
        let mut command = Command::new("cat");
        command.arg(&told);
        let source = Source::Url("file:///.file/id=1.2".into());
        let found = look_with(command, source, LIMIT).unwrap();
        assert_eq!((found.path, found.image), (Some("/a.png".into()), None));
    }
}
