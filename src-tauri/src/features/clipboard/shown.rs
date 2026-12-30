//! What the page is shown of the history: read when its screen is turned to,
//! searched while it shows, and let go of when it is turned away from, as
//! passwords are in it. No Tauri types.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::files;
use super::history::Clip;
use super::history::images::Stored;
use super::pictures::{Icon, address_of_image};
use super::search::{Mark, Words, fold};
use crate::support::icon::Appearance;

/// How long the page waits for the history before it shows without it. Someone
/// who waits longer goes on typing in the app they are in, and the launcher
/// would take the rest of it.
const WAIT: Duration = Duration::from_millis(200);

/// What the page lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum Answer {
    /// The history is still being read.
    Reading,
    /// It could not be read.
    Failed,
    /// What was found, the latest first, and how many there are in all.
    Read { clips: Vec<Row>, total: usize },
}

impl Answer {
    /// For the record.
    pub fn in_the_record(&self) -> String {
        match self {
            Answer::Reading => "the page got no clips: the history is not read yet".to_owned(),
            Answer::Failed => "the page got no clips: the history could not be read".to_owned(),
            Answer::Read { total, .. } => format!("the page got {total} clips of the history"),
        }
    }
}

/// One thing that was copied, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: i64,
    pub copied_at: i64,
    #[serde(flatten)]
    pub shows: RowOf,
}

/// Of images or files copied at once a row shows one, and how many others there
/// are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum RowOf {
    Text {
        line: String,
    },
    Images {
        picture: Picture,
        others: usize,
    },
    Files {
        name: String,
        /// The address of its icon.
        icon: String,
        others: usize,
    },
}

/// An image that was copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Picture {
    /// Where the page gets it, once the smaller image is made.
    pub address: Option<String>,
    /// In pixels, as it was copied.
    pub width: u32,
    pub height: u32,
}

impl Picture {
    fn of(image: &Stored) -> Picture {
        Picture {
            address: image.has_small.then(|| address_of_image(image.id)),
            width: image.about.width,
            height: image.about.height,
        }
    }
}

/// The whole of what was copied, with where the words searched for are in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whole {
    pub shows: WholeOf,
    pub source_app: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum WholeOf {
    Text { text: String, marks: Vec<Mark> },
    Images { pictures: Vec<Picture> },
    Files { files: Vec<File> },
}

/// A file that was copied, as it was then.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub name: String,
    pub marks: Vec<Mark>,
    /// The address of its icon.
    pub icon: String,
    /// The one it was in.
    pub folder: String,
}

/// One thing that was copied, as it is read of the history.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    pub id: i64,
    pub clip: Clip,
    pub what: What,
}

/// What a clip has besides its text. Of images and files there is one at least.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Text,
    Images(Vec<Stored>),
    /// Where each was when it was copied.
    Files(Vec<String>),
}

#[derive(Default)]
pub struct Shown {
    now: Mutex<Now>,
    changed: Condvar,
}

#[derive(Default)]
enum Now {
    /// The page shows something else.
    #[default]
    Closed,
    Open {
        round: u64,
        /// What the icons of files are drawn in.
        appearance: Appearance,
        clips: Clips,
        /// Whether the page has asked for it and got an answer, so that it is to
        /// be told when there is another.
        answered: bool,
    },
}

enum Clips {
    Reading,
    Failed,
    Read(Vec<Arc<Entry>>),
}

struct Entry {
    read: Read,
    /// The text to search in, made the first time it is.
    folded: OnceLock<String>,
}

impl Entry {
    fn new(read: Read) -> Arc<Entry> {
        Arc::new(Entry {
            read,
            folded: OnceLock::new(),
        })
    }

    fn folded(&self) -> &str {
        self.folded.get_or_init(|| fold(&self.read.clip.text))
    }

    fn row(&self, words: &Words, appearance: Appearance) -> Row {
        let Read { id, clip, what } = &self.read;
        Row {
            id: *id,
            copied_at: clip.copied_at,
            shows: match what {
                What::Text => {
                    let folded = if words.is_empty() { "" } else { self.folded() };
                    RowOf::Text {
                        line: words.line(&clip.text, folded),
                    }
                }
                What::Images(images) => RowOf::Images {
                    picture: Picture::of(&images[0]),
                    others: images.len() - 1,
                },
                What::Files(places) => {
                    // The first of those that have the most of the words.
                    let (place, name) = places
                        .iter()
                        .map(|place| (place, files::name(place)))
                        .rev()
                        .max_by_key(|(_, name)| words.how_many_are_in(&fold(name)))
                        .expect("there is a file at least");
                    RowOf::Files {
                        icon: Icon::of(place, &name, appearance).address(),
                        name,
                        others: places.len() - 1,
                    }
                }
            },
        }
    }

    fn whole(&self, words: &Words, appearance: Appearance, home: Option<&str>) -> Whole {
        let Read { clip, what, .. } = &self.read;
        Whole {
            source_app: clip.source_app.clone(),
            shows: match what {
                What::Text => WholeOf::Text {
                    marks: words.marks(&clip.text),
                    text: clip.text.clone(),
                },
                What::Images(images) => WholeOf::Images {
                    pictures: images.iter().map(Picture::of).collect(),
                },
                What::Files(places) => {
                    let alone = places.len() == 1;
                    let file = |place: &String| {
                        let name = files::name(place);
                        let icon = Icon::of(place, &name, appearance);
                        File {
                            marks: words.marks(&name),
                            icon: if alone { icon.alone() } else { icon }.address(),
                            folder: files::folder(place, home),
                            name,
                        }
                    };
                    WholeOf::Files {
                        files: places.iter().map(file).collect(),
                    }
                }
            },
        }
    }
}

impl Shown {
    /// The page turns to the history, as the turn `round`. What it shows is to
    /// be read then, and given to [`put`](Shown::put).
    pub fn open(&self, round: u64, appearance: Appearance) {
        *self.now() = Now::Open {
            round,
            appearance,
            clips: Clips::Reading,
            answered: false,
        };
    }

    /// The page turns away: nothing of the history stays in memory.
    pub fn close(&self) {
        *self.now() = Now::Closed;
        self.changed.notify_all();
    }

    pub fn is_open(&self) -> bool {
        self.round().is_some()
    }

    /// The turn the page shows the history for, if it does.
    pub fn round(&self) -> Option<u64> {
        match *self.now() {
            Now::Open { round, .. } => Some(round),
            Now::Closed => None,
        }
    }

    /// Takes what was read of the history for the turn `round`, None when it
    /// could not be read, unless the page turned away meanwhile. Gives whether
    /// the page shows what was there before, or shows without it.
    pub fn put(&self, round: u64, read: Option<Vec<Read>>) -> bool {
        let shows_already = match &mut *self.now() {
            Now::Open {
                round: at,
                clips,
                answered,
                ..
            } if *at == round => {
                *clips = read.map_or(Clips::Failed, |read| {
                    Clips::Read(read.into_iter().map(Entry::new).collect())
                });
                *answered
            }
            _ => return false,
        };
        self.changed.notify_all();
        shows_already
    }

    /// Gets ready what the first search needs, so that it is as quick as the
    /// next. One that comes meanwhile makes what is not made yet.
    pub fn prepare(&self) {
        let entries: Vec<Weak<Entry>> = match &*self.now() {
            Now::Open {
                clips: Clips::Read(entries),
                ..
            } => entries.iter().map(Arc::downgrade).collect(),
            _ => return,
        };
        for entry in entries {
            // It is gone once it was deleted, or once the page turned away.
            if let Some(entry) = entry.upgrade() {
                entry.folded();
            }
        }
    }

    /// What the page shows first, for the turn `round`: it waits for the history
    /// to be read, but not for long.
    pub fn first(&self, round: u64) -> Answer {
        let until = Instant::now() + WAIT;
        self.first_by(until, self.now(), round)
    }

    /// Nothing changes what the page shows between when `now` was taken and the
    /// wait, which lets go of it.
    fn first_by(&self, until: Instant, mut now: MutexGuard<'_, Now>, round: u64) -> Answer {
        while let Now::Open {
            round: at,
            clips,
            answered,
            ..
        } = &mut *now
            && *at == round
        {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || !matches!(clips, Clips::Reading) {
                *answered = true;
                break;
            }
            now = self
                .changed
                .wait_timeout(now, left)
                .expect("what the page shows is never poisoned")
                .0;
        }
        drop(now);
        self.search("")
    }

    /// What was copied that has every word of the query, the latest first.
    pub fn search(&self, query: &str) -> Answer {
        // The lock is let go before the search, which takes a while when the
        // texts are yet to be folded.
        let (entries, appearance) = match &*self.now() {
            Now::Open {
                clips: Clips::Read(entries),
                appearance,
                ..
            } => (entries.clone(), *appearance),
            Now::Open {
                clips: Clips::Failed,
                ..
            } => return Answer::Failed,
            _ => return Answer::Reading,
        };
        let words = Words::new(query);
        let clips = entries
            .iter()
            .filter(|entry| words.is_empty() || words.are_in(entry.folded()))
            .map(|entry| entry.row(&words, appearance))
            .collect();
        Answer::Read {
            clips,
            total: entries.len(),
        }
    }

    /// The whole of what was copied, or None when it is not there any more. `home`
    /// is the user's own folder.
    pub fn whole(&self, id: i64, query: &str, home: Option<&str>) -> Option<Whole> {
        let (entry, appearance) = match &*self.now() {
            Now::Open {
                clips: Clips::Read(entries),
                appearance,
                ..
            } => {
                let entry = entries.iter().find(|entry| entry.read.id == id)?;
                (Arc::clone(entry), *appearance)
            }
            _ => return None,
        };
        Some(entry.whole(&Words::new(query), appearance, home))
    }

    /// The images of a clip are now as given. Gives whether the page may show
    /// them.
    pub fn put_images(&self, id: i64, images: Vec<Stored>) -> bool {
        let Now::Open {
            clips: Clips::Read(entries),
            ..
        } = &mut *self.now()
        else {
            return false;
        };
        // One that was deleted has none.
        let Some(entry) = entries
            .iter_mut()
            .find(|entry| entry.read.id == id && !images.is_empty())
        else {
            return false;
        };
        *entry = Entry::new(Read {
            what: What::Images(images),
            ..entry.read.clone()
        });
        true
    }

    /// What was copied was deleted from the history.
    pub fn deleted(&self, id: i64) {
        self.keep(|entry| entry.read.id != id);
    }

    pub fn deleted_all(&self) {
        self.keep(|_| false);
    }

    fn keep(&self, kept: impl Fn(&Entry) -> bool) {
        if let Now::Open {
            clips: Clips::Read(entries),
            ..
        } = &mut *self.now()
        {
            entries.retain(|entry| kept(entry));
        }
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now
            .lock()
            .expect("what the page shows is never poisoned")
    }
}

#[cfg(test)]
mod tests {
    use super::super::history::Kind;
    use super::*;
    use crate::support::clipboard::image::About;
    use crate::testing::PATIENCE;

    const NOW: i64 = 1_797_000_000_000;

    const HOME: Option<&str> = Some("/Users/koki");

    fn read(id: i64, kind: Kind, text: &str, what: What) -> Read {
        let clip = Clip {
            kind,
            copied_at: NOW - id,
            source_app: Some("com.apple.TextEdit".to_owned()),
            text: text.to_owned(),
        };
        Read { id, clip, what }
    }

    fn copied(texts: &[&str]) -> Option<Vec<Read>> {
        let read = |(text, id): (&&str, i64)| read(id, Kind::Text, text, What::Text);
        Some(texts.iter().zip(1..).map(read).collect())
    }

    fn image(id: i64, has_small: bool) -> Stored {
        let about = About {
            form: "public.png".to_owned(),
            width: 1512,
            height: 982,
        };
        Stored {
            id,
            about,
            has_small,
        }
    }

    fn images(id: i64, images: Vec<Stored>) -> Read {
        read(id, Kind::Image, "", What::Images(images))
    }

    /// Files on the desktop, a folder where the name ends with "/".
    fn files(id: i64, names: &[&str]) -> Read {
        let places: Vec<_> = names
            .iter()
            .map(|name| format!("file:///Users/koki/Desktop/{name}"))
            .collect();
        let names: Vec<_> = places.iter().map(|place| files::name(place)).collect();
        read(id, Kind::Files, &names.join("\n"), What::Files(places))
    }

    fn open_with(read: Vec<Read>) -> Shown {
        let shown = Shown::default();
        shown.open(1, Appearance::Light);
        assert!(!shown.put(1, Some(read)));
        shown
    }

    /// What the page shows first when `act` comes while it waits for the history:
    /// `act` cannot take the lock before the wait lets go of it.
    fn first_when(shown: &Shown, act: impl FnOnce() + Send) -> Answer {
        let until = Instant::now() + PATIENCE;
        let now = shown.now();
        let answer = std::thread::scope(|scope| {
            scope.spawn(act);
            shown.first_by(until, now, 1)
        });
        assert!(Instant::now() < until, "nothing ended the wait");
        answer
    }

    fn rows(answer: Answer) -> Vec<RowOf> {
        match answer {
            Answer::Read { clips, .. } => clips.into_iter().map(|row| row.shows).collect(),
            answer => panic!("not read: {answer:?}"),
        }
    }

    fn picture(address: Option<&str>) -> Picture {
        Picture {
            address: address.map(ToOwned::to_owned),
            width: 1512,
            height: 982,
        }
    }

    /// The name, the icon and how many others there are.
    fn file_row(answer: Answer) -> (String, String, usize) {
        match rows(answer).remove(0) {
            RowOf::Files { name, icon, others } => (name, icon, others),
            row => panic!("no files: {row:?}"),
        }
    }

    fn open(texts: &[&str]) -> Shown {
        open_with(copied(texts).unwrap())
    }

    fn lines(answer: Answer) -> Vec<String> {
        let line = |row| match row {
            RowOf::Text { line } => line,
            row => panic!("no text: {row:?}"),
        };
        rows(answer).into_iter().map(line).collect()
    }

    fn total(answer: Answer) -> usize {
        match answer {
            Answer::Read { total, .. } => total,
            answer => panic!("not read: {answer:?}"),
        }
    }

    #[test]
    fn records_how_many_clips_the_page_got_and_none_of_them() {
        let secret = Row {
            id: 1,
            copied_at: 0,
            shows: RowOf::Text {
                line: "secret".to_owned(),
            },
        };
        for (answer, recorded) in [
            (
                Answer::Reading,
                "the page got no clips: the history is not read yet",
            ),
            (
                Answer::Failed,
                "the page got no clips: the history could not be read",
            ),
            (
                Answer::Read {
                    clips: vec![secret],
                    total: 1,
                },
                "the page got 1 clips of the history",
            ),
        ] {
            assert_eq!(answer.in_the_record(), recorded);
        }
    }

    #[test]
    fn lists_what_was_copied_the_latest_first() {
        let shown = open(&["third", "\nsecond\nline", "first"]);

        assert_eq!(
            shown.first(1),
            Answer::Read {
                clips: vec![
                    Row {
                        id: 1,
                        copied_at: NOW - 1,
                        shows: RowOf::Text {
                            line: "third".to_owned()
                        }
                    },
                    Row {
                        id: 2,
                        copied_at: NOW - 2,
                        shows: RowOf::Text {
                            line: "second".to_owned()
                        }
                    },
                    Row {
                        id: 3,
                        copied_at: NOW - 3,
                        shows: RowOf::Text {
                            line: "first".to_owned()
                        }
                    },
                ],
                total: 3
            }
        );
    }

    #[test]
    fn finds_what_has_every_word_and_says_how_many_there_are_in_all() {
        let shown = open(&["会議のメモ", "買い物のメモ", "メモと会議"]);

        assert_eq!(
            lines(shown.search("めも 会議")),
            ["会議のメモ", "メモと会議"]
        );
        assert_eq!(total(shown.search("めも 会議")), 3);
        assert_eq!(lines(shown.search(" \u{3000}")).len(), 3);
        assert!(lines(shown.search("領収書")).is_empty());
    }

    #[test]
    fn gives_the_whole_of_what_was_copied_with_what_was_found_marked() {
        let shown = open(&["一つ目\nメモ"]);

        assert_eq!(
            shown.whole(1, "めも", HOME),
            Some(Whole {
                shows: WholeOf::Text {
                    text: "一つ目\nメモ".to_owned(),
                    marks: vec![Mark { start: 4, end: 6 }],
                },
                source_app: Some("com.apple.TextEdit".to_owned()),
            })
        );
        assert_eq!(shown.whole(2, "", HOME), None);
    }

    #[test]
    fn says_what_a_row_shows_as_the_page_reads_it() {
        let shown = open_with(vec![
            read(1, Kind::Text, "text", What::Text),
            images(2, vec![image(7, false)]),
            files(3, &["a.pdf"]),
        ]);

        assert_eq!(
            serde_json::to_value(shown.first(1)).unwrap(),
            serde_json::json!({
                "state": "read",
                "total": 3,
                "clips": [
                    { "id": 1, "copiedAt": NOW - 1, "kind": "text", "line": "text" },
                    {
                        "id": 2,
                        "copiedAt": NOW - 2,
                        "kind": "images",
                        "picture": { "address": null, "width": 1512, "height": 982 },
                        "others": 0,
                    },
                    {
                        "id": 3,
                        "copiedAt": NOW - 3,
                        "kind": "files",
                        "name": "a.pdf",
                        "icon": "clipboard://localhost/file/light/56/pdf",
                        "others": 0,
                    },
                ],
            })
        );
    }

    #[test]
    fn shows_one_of_the_images_copied_at_once_and_all_of_them_in_the_whole() {
        let shown = open_with(vec![images(1, vec![image(7, true), image(8, false)])]);

        let first = picture(Some("clipboard://localhost/image/7"));
        assert_eq!(
            rows(shown.first(1)),
            [RowOf::Images {
                picture: first.clone(),
                others: 1
            }]
        );
        assert_eq!(
            shown.whole(1, "", HOME).unwrap().shows,
            WholeOf::Images {
                pictures: vec![first, picture(None)]
            }
        );
        // Nothing in an image is searched.
        assert!(rows(shown.search("1512")).is_empty());
    }

    #[test]
    fn has_the_picture_of_an_image_once_it_is_made() {
        let shown = open_with(vec![images(1, vec![image(7, false)]), files(2, &["a"])]);

        assert!(shown.put_images(1, vec![image(7, true)]));

        let RowOf::Images { picture, .. } = rows(shown.search("")).remove(0) else {
            panic!("no images");
        };
        assert!(picture.address.is_some());

        // One that was deleted meanwhile, and one the page does not have.
        assert!(!shown.put_images(1, Vec::new()));
        assert!(!shown.put_images(3, vec![image(9, true)]));
        shown.close();
        assert!(!shown.put_images(1, vec![image(7, true)]));
    }

    #[test]
    fn shows_the_file_that_was_found_with_the_icon_of_its_kind() {
        let shown = open_with(vec![files(
            1,
            &["bills/", "%E8%A6%8B%E7%A9%8D.pdf", "a.PNG"],
        )]);

        for (query, name, icon) in [
            ("", "bills", "folder/light/56/"),
            ("bill", "bills", "folder/light/56/"),
            ("見積", "見積.pdf", "file/light/56/pdf"),
            ("png", "a.PNG", "file/light/56/png"),
        ] {
            assert_eq!(
                file_row(shown.search(query)),
                (name.to_owned(), format!("clipboard://localhost/{icon}"), 2),
                "{query}"
            );
        }
    }

    #[test]
    fn shows_the_file_that_has_the_most_of_the_words() {
        let shown = open_with(vec![files(1, &["a.pdf", "b.pdf", "b2.pdf"])]);

        for (query, name) in [("pdf", "a.pdf"), ("b pdf", "b.pdf"), ("a b", "a.pdf")] {
            assert_eq!(file_row(shown.search(query)).0, name, "{query}");
        }
    }

    #[test]
    fn gives_each_file_with_the_folder_it_was_in() {
        let shown = open_with(vec![files(1, &["bills/", "a.pdf"]), files(2, &["a.pdf"])]);
        let file = |name: &str, marks: Vec<Mark>, icon: &str| File {
            name: name.to_owned(),
            marks,
            icon: format!("clipboard://localhost/{icon}"),
            folder: "~/Desktop".to_owned(),
        };

        assert_eq!(
            shown.whole(1, "pdf", HOME).unwrap().shows,
            WholeOf::Files {
                files: vec![
                    file("bills", Vec::new(), "folder/light/56/"),
                    file(
                        "a.pdf",
                        vec![Mark { start: 2, end: 5 }],
                        "file/light/56/pdf"
                    ),
                ]
            }
        );
        // One alone is drawn larger.
        assert_eq!(
            shown.whole(2, "", HOME).unwrap().shows,
            WholeOf::Files {
                files: vec![file("a.pdf", Vec::new(), "file/light/128/pdf")]
            }
        );
    }

    #[test]
    fn no_longer_finds_what_was_deleted() {
        let shown = open(&["one", "two", "three"]);

        shown.deleted(2);
        assert_eq!(lines(shown.search("")), ["one", "three"]);
        assert!(lines(shown.search("two")).is_empty());
        assert_eq!(shown.whole(2, "", HOME), None);
        assert_eq!(total(shown.search("one")), 2);

        shown.deleted_all();
        assert_eq!(total(shown.search("")), 0);
    }

    #[test]
    fn has_nothing_once_the_page_turned_away() {
        let shown = open(&["one"]);
        assert!(shown.is_open());

        shown.close();

        assert!(!shown.is_open());
        assert_eq!(shown.search(""), Answer::Reading);
        assert_eq!(shown.whole(1, "", HOME), None);
    }

    #[test]
    fn drops_what_is_read_after_the_page_turned_away_or_turned_again() {
        let shown = Shown::default();
        shown.open(1, Appearance::Light);
        shown.close();
        assert!(!shown.put(1, copied(&["old"])));
        assert_eq!(shown.search(""), Answer::Reading);

        shown.open(3, Appearance::Light);
        assert!(!shown.put(1, copied(&["old"])));
        assert_eq!(shown.search(""), Answer::Reading);
        assert!(!shown.put(3, copied(&["new"])));
        assert_eq!(lines(shown.first(3)), ["new"]);
    }

    #[test]
    fn waits_for_the_history_to_be_read() {
        let shown = Shown::default();
        shown.open(1, Appearance::Light);

        let answer = first_when(&shown, || assert!(!shown.put(1, copied(&["one"]))));
        assert_eq!(lines(answer), ["one"]);

        // From then on the page is to be told of what is read anew.
        assert!(shown.put(1, copied(&["two", "one"])));
        assert_eq!(lines(shown.search("")), ["two", "one"]);
    }

    #[test]
    fn does_not_wait_long_for_the_history() {
        let shown = Shown::default();
        shown.open(1, Appearance::Light);

        let started = Instant::now();
        assert_eq!(shown.first(1), Answer::Reading);
        assert!(started.elapsed() >= WAIT);

        // The page is to be told once it is read.
        assert!(shown.put(1, copied(&["one"])));
        assert_eq!(lines(shown.search("")), ["one"]);
    }

    #[test]
    fn says_when_the_history_could_not_be_read() {
        let shown = Shown::default();
        shown.open(1, Appearance::Light);
        assert!(!shown.put(1, None));
        assert_eq!(shown.first(1), Answer::Failed);
        assert_eq!(shown.search("one"), Answer::Failed);
    }

    #[test]
    fn finds_the_same_before_and_after_it_got_ready() {
        let shown = open(&["メモ", "地図"]);
        assert_eq!(lines(shown.search("めも")), ["メモ"]);
        shown.prepare();
        assert_eq!(lines(shown.search("めも")), ["メモ"]);

        shown.close();
        shown.prepare();
        assert_eq!(shown.search(""), Answer::Reading);
    }

    #[test]
    fn stops_waiting_when_the_page_turns_away() {
        let shown = Shown::default();
        shown.open(1, Appearance::Light);

        assert_eq!(first_when(&shown, || shown.close()), Answer::Reading);
    }
}
