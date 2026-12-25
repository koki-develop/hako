//! What the process that reads the clipboard (`read.rs`) tells Hako, and what
//! Hako and the one that looks for files (`files.rs`) tell each other, through a
//! pipe: each message is a line of JSON, and what was copied follows its line as
//! it is. The process can be stopped at any byte, so a message that did not
//! come whole counts as not sent.

use std::fmt;
use std::io::{self, BufRead, BufReader, Read, Write};

use serde::{Deserialize, Serialize};

use super::image::{About, Image};
use super::read::TEXT;

/// One form of what was copied, such as its text or its HTML. An app can copy
/// several items at once, each with forms of its own.
#[derive(Clone, PartialEq)]
pub struct Content {
    pub item: usize,
    /// The name macOS has for the form, such as "public.html".
    pub form: String,
    pub data: Vec<u8>,
}

impl Content {
    /// Text without styles, as the only thing copied.
    pub fn text(text: &str) -> Content {
        Content {
            item: 0,
            form: TEXT.to_owned(),
            data: text.as_bytes().to_owned(),
        }
    }
}

/// Without the data, so that what was copied never gets into the record.
impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} of item {} ({} bytes)",
            self.form,
            self.item,
            self.data.len()
        )
    }
}

/// How reading ended.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// All there was to read was read.
    Whole,
    /// Some forms could not be read.
    Partial,
    /// Something else was copied meanwhile.
    Replaced,
    /// An app put it there for a moment, for itself.
    ForAMoment,
    /// It is nothing Hako keeps, or Hako may not keep anything.
    NotKept,
    /// What an app gave as an image is none macOS can read.
    NoImage,
    /// macOS cannot tell where a file that was copied is.
    NoFile,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Line {
    Began {
        from_another_device: bool,
    },
    Content {
        item: usize,
        form: String,
        length: u64,
    },
    Image {
        about: About,
        length: u64,
    },
    Ended(End),
    Note(String),
}

/// The end that writes.
pub struct Sender<W>(W);

impl<W: Write> Sender<W> {
    pub fn new(to: W) -> Sender<W> {
        Sender(to)
    }

    /// There is something to read, and reading it begins.
    pub fn began(&mut self, from_another_device: bool) -> io::Result<()> {
        self.send(
            &Line::Began {
                from_another_device,
            },
            &[],
        )
    }

    pub fn content(&mut self, item: usize, form: &str, data: &[u8]) -> io::Result<()> {
        let line = Line::Content {
            item,
            form: form.to_owned(),
            length: data.len() as u64,
        };
        self.send(&line, data)
    }

    pub fn image(&mut self, image: &Image) -> io::Result<()> {
        let line = Line::Image {
            about: image.about.clone(),
            length: image.data.len() as u64,
        };
        self.send(&line, &image.data)
    }

    pub fn ended(&mut self, end: End) -> io::Result<()> {
        self.send(&Line::Ended(end), &[])
    }

    pub fn note(&mut self, note: String) -> io::Result<()> {
        self.send(&Line::Note(note), &[])
    }

    fn send(&mut self, line: &Line, data: &[u8]) -> io::Result<()> {
        let mut bytes = serde_json::to_vec(line)?;
        bytes.push(b'\n');
        self.0.write_all(&bytes)?;
        self.0.write_all(data)?;
        self.0.flush()
    }
}

/// What came through the pipe until it was closed.
#[derive(Debug, Default, PartialEq)]
pub struct Received {
    /// Whether there was something to read.
    pub began: bool,
    pub from_another_device: bool,
    pub contents: Vec<Content>,
    /// The image of each item, in their order.
    pub images: Vec<Image>,
    /// None when the process ended before it was done.
    pub end: Option<End>,
    pub notes: Vec<String>,
}

/// Takes what comes until the pipe is closed, or what comes is not a message.
pub fn receive(from: impl Read) -> Received {
    let mut from = BufReader::new(from);
    let mut received = Received::default();
    while received.end.is_none() && receive_one(&mut from, &mut received).is_some() {}
    received
}

fn receive_one(from: &mut impl BufRead, received: &mut Received) -> Option<()> {
    let mut line = Vec::new();
    from.read_until(b'\n', &mut line).ok()?;
    let line = line.strip_suffix(b"\n")?;
    match serde_json::from_slice(line).ok()? {
        Line::Began {
            from_another_device,
        } => {
            received.began = true;
            received.from_another_device = from_another_device;
        }
        Line::Content { item, form, length } => {
            let data = receive_data(from, length)?;
            received.contents.push(Content { item, form, data });
        }
        Line::Image { about, length } => {
            let data = receive_data(from, length)?;
            received.images.push(Image { about, data });
        }
        Line::Ended(end) => received.end = Some(end),
        Line::Note(note) => received.notes.push(note),
    }
    Some(())
}

fn receive_data(from: &mut impl BufRead, length: u64) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let read = from.take(length).read_to_end(&mut data).ok()?;
    (read as u64 == length).then_some(data)
}

#[cfg(test)]
pub mod testing {
    use super::Content;

    pub fn content(item: usize, form: &str, data: impl AsRef<[u8]>) -> Content {
        Content {
            item,
            form: form.to_owned(),
            data: data.as_ref().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::content;
    use super::*;
    use crate::clipboard::image::testing::image;

    fn sent() -> Vec<u8> {
        let mut sender = Sender::new(Vec::new());
        sender.began(true).unwrap();
        sender.content(1, "text", "改行\nと \0".as_bytes()).unwrap();
        sender.content(1, "html", b"<b>").unwrap();
        sender.image(&image("public.png", 3, 2, "a\ncat")).unwrap();
        sender.ended(End::Whole).unwrap();
        sender.0
    }

    #[test]
    fn everything_sent_is_received() {
        assert_eq!(
            receive(&*sent()),
            Received {
                began: true,
                from_another_device: true,
                contents: vec![content(1, "text", "改行\nと \0"), content(1, "html", "<b>"),],
                images: vec![image("public.png", 3, 2, "a\ncat")],
                end: Some(End::Whole),
                notes: Vec::new(),
            }
        );
    }

    #[test]
    fn a_form_cut_off_anywhere_is_not_received() {
        let sent = sent();
        let whole = receive(&*sent);
        for length in 0..sent.len() {
            let received = receive(&sent[..length]);
            assert_eq!(received.end, None, "after {length} bytes");
            assert!(
                whole.contents.starts_with(&received.contents)
                    && whole.images.starts_with(&received.images),
                "after {length} bytes: {received:?}"
            );
        }
    }

    #[test]
    fn says_nothing_of_what_was_copied_when_it_is_recorded() {
        let content = content(1, "public.html", "secret");
        assert_eq!(format!("{content:?}"), "public.html of item 1 (6 bytes)");
    }
}
