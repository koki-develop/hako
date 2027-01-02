//! Writes each copy in the history, on a thread of its own: opening the history
//! reads all of it, and what is copied until then waits in line. No Tauri types.

use std::borrow::Cow;
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{self, SendError};
use std::thread;

use super::convert;
use super::files;
use super::history::{Clip, Digest, History, Kind};
use super::on_the_way::{Counted, OnTheWay};
use super::recorder::{Copied, What, record_not_kept};
use crate::support::clipboard::message::Content;
use crate::support::clipboard::{FILE, TEXT};
use crate::support::store::Failure;
use crate::support::usage;

/// What became of the history.
pub enum News {
    Opened(Arc<History>),
    /// A copy was written in it.
    Kept,
    /// The clip with the number has a new smaller image.
    Converted(i64),
    /// Nothing can be written until Hako starts again.
    Broke,
}

/// Gives what takes each copy, to be written in the history that `open` opens.
/// `convert` starts the process that converts an image of it. A copy is counted
/// in `on_the_way` until it is written and `tell` was told.
pub fn keep_in(
    open: impl FnOnce() -> Result<Arc<History>, String> + Send + 'static,
    convert: impl Fn() -> Command + Send + 'static,
    on_the_way: OnTheWay,
    tell: impl Fn(News) + Send + Sync + 'static,
) -> impl FnMut(Copied) + Send + 'static {
    let (sender, copies) = mpsc::channel();
    thread::spawn(move || {
        let tell = Arc::new(tell);
        if let Err(error) = write_all(open, convert, &tell, copies) {
            log::error!("nothing more is kept in the clipboard history: {error}");
            tell(News::Broke);
        }
    });
    move |copied| {
        if let Err(SendError((copied, _counted))) = sender.send((copied, on_the_way.count())) {
            record_not_kept(copied.count, "nothing can be written any more");
        }
    }
}

/// Writes each copy as it comes. A copy that cannot be written is lost, and the
/// next one is tried: the disk may have room again.
fn write_all(
    open: impl FnOnce() -> Result<Arc<History>, String>,
    convert: impl Fn() -> Command + Send + 'static,
    tell: &Arc<impl Fn(News) + Send + Sync + 'static>,
    copies: impl IntoIterator<Item = (Copied, Counted)>,
) -> Result<(), String> {
    let history = open()?;
    tell(News::Opened(Arc::clone(&history)));
    let convert_new = {
        let tell = Arc::clone(tell);
        convert::convert_all(Arc::clone(&history), convert, move |id| {
            tell(News::Converted(id));
        })
    };
    for (copied, _counted) in copies {
        let is_images = matches!(copied.what, What::Images(_));
        let (count, name, found_at) = (copied.count, copied.what.name(), copied.at);
        match write(&history, copied) {
            Ok(_) => {
                let after = usage::now() - found_at;
                log::info!("kept copy {count} as {name}, {after} ms after it was found");
                tell(News::Kept);
                if is_images {
                    convert_new();
                }
            }
            Err(failure) => {
                record_not_kept(count, "it could not be written");
                match failure {
                    Failure::Broken(error) => return Err(error),
                    Failure::Other(error) => {
                        log::error!("could not keep what was copied: {error}");
                    }
                }
            }
        }
    }
    Ok(())
}

fn write(history: &History, copied: Copied) -> Result<i64, Failure> {
    let clip = |kind, text| Clip {
        kind,
        copied_at: copied.at,
        source_app: copied.source.clone(),
        text,
    };
    match copied.what {
        What::Text {
            mut contents,
            whole,
        } => {
            // One that was late was read after the ones behind it.
            contents.sort_by_key(|content| content.item);
            let clip = clip(Kind::Text, texts_of(&contents, TEXT).join("\n"));
            let digest = Digest::of(Kind::Text, &contents);
            history.keep(&clip, &contents, digest, whole)
        }
        // Nothing in an image can be searched for.
        What::Images(images) => history.keep_images(&clip(Kind::Image, String::new()), images),
        What::Files(contents) => {
            let places = texts_of(&contents, FILE);
            let names: Vec<_> = places.iter().map(|place| files::name(place)).collect();
            let clip = clip(Kind::Files, names.join("\n"));
            let digest = Digest::of_files(&files::identity(places.iter().map(AsRef::as_ref)));
            history.keep_files(&clip, &contents, digest)
        }
    }
}

/// What each of the `contents` in the form says.
fn texts_of<'a>(contents: &'a [Content], form: &str) -> Vec<Cow<'a, str>> {
    contents
        .iter()
        .filter(|content| content.form == form)
        .map(|content| String::from_utf8_lossy(&content.data))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};

    use log::Level;

    use super::*;
    use crate::features::clipboard::files::testing::{FOLDER, PHOTO, REPORT};
    use crate::features::clipboard::files::{BOOKMARK, name};
    use crate::features::clipboard::history::key::testing::Memory;
    use crate::features::clipboard::recorder::Recorder;
    use crate::features::clipboard::recorder::testing::{READS, plays};
    use crate::features::clipboard::watch::Watch;
    use crate::support::clipboard::OF_WEB_APPS;
    use crate::support::clipboard::image::TIFF;
    use crate::support::clipboard::image::testing::image;
    use crate::support::clipboard::message::testing::content;
    use crate::testing::{Folder, PATIENCE, keep_the_record, recorded_with, wait};

    /// Nothing is too old for the history.
    const SINCE: i64 = 0;

    fn open(folder: &Folder) -> Arc<History> {
        Arc::new(History::open(folder.path(), &Memory::default(), SINCE).unwrap())
    }

    fn copied(contents: Vec<Content>) -> Copied {
        Copied {
            count: 0,
            what: What::Text {
                contents,
                whole: true,
            },
            source: Some("com.apple.Safari".to_owned()),
            at: usage::now(),
        }
    }

    fn text(text: &str) -> Copied {
        copied(vec![Content::text(text)])
    }

    fn an_image(shows: &str) -> Copied {
        Copied {
            what: What::Images(vec![image(TIFF, 3, 2, shows)]),
            ..text("")
        }
    }

    fn texts(history: &History) -> Vec<String> {
        let list = history.list(SINCE).unwrap();
        list.into_iter().map(|(_, clip)| clip.text).collect()
    }

    /// For a history without images.
    fn nothing() -> Command {
        Command::new("/there/is/no/such/file")
    }

    /// What tells when keeping stopped.
    fn stopped() -> (impl Fn(News) + Send + Sync, Receiver<()>) {
        let (stop, stopped) = channel();
        let tell = move |news| {
            if matches!(news, News::Broke) {
                stop.send(()).unwrap();
            }
        };
        (tell, stopped)
    }

    #[test]
    fn what_is_found_on_the_clipboard_gets_into_the_history() {
        let folder = Folder::new();
        let history = open(&folder);
        let opened = Arc::clone(&history);
        let recorder = Recorder::new(
            plays,
            OnTheWay::default(),
            keep_in(move || Ok(opened), nothing, OnTheWay::default(), |_| {}),
        );
        let mut watch = Watch::new(READS - 1, Some("com.apple.Safari".to_owned()));

        let found = watch.look(READS, || true).unwrap();
        recorder.read(found);

        wait("it is in the history", || !texts(&history).is_empty());
        let (id, clip) = history.list(SINCE).unwrap().remove(0);
        assert_eq!((clip.kind, clip.text.as_str()), (Kind::Text, "text"));
        assert_eq!(clip.source_app.as_deref(), Some("com.apple.Safari"));
        assert_eq!(history.contents(id).unwrap(), [Content::text("text")]);
    }

    /// Nothing of what was copied is in the line, which has only these words and
    /// numbers.
    #[test]
    fn records_which_copy_was_kept_and_after_how_long() {
        keep_the_record();
        let folder = Folder::new();
        let history = open(&folder);
        // Counts that no other test has.
        let copies = [
            (9101, "text", text("secret")),
            (9102, "images", an_image("secret")),
            (9103, "files", files(&[REPORT], usage::now())),
        ];
        for (count, name, copied) in copies {
            let found = Copied { count, ..copied };
            let copies = [(found, OnTheWay::default().count())];
            write_all(
                || Ok(Arc::clone(&history)),
                nothing,
                &Arc::new(|_| {}),
                copies,
            )
            .unwrap();

            let recorded = recorded_with(&format!("copy {count}"));
            assert_eq!(recorded.len(), 1, "{recorded:?}");
            let (level, line) = &recorded[0];
            assert_eq!(*level, Level::Info);
            let after = line
                .strip_prefix(&format!("kept copy {count} as {name}, "))
                .and_then(|rest| rest.strip_suffix(" ms after it was found"));
            assert!(
                after.is_some_and(|after| after.parse::<u32>().is_ok()),
                "{line}"
            );
        }
    }

    #[test]
    fn everything_is_kept_at_once_however_long_an_image_takes_to_convert() {
        let folder = Folder::new();
        let history = open(&folder);
        let opened = Arc::clone(&history);
        // It converts nothing until the test ends it.
        let hangs = || {
            let mut command = Command::new("sleep");
            command.arg(PATIENCE.as_secs().to_string());
            command
        };
        let mut keep = keep_in(move || Ok(opened), hangs, OnTheWay::default(), |_| {});
        for copied in [
            an_image("slow"),
            text("one"),
            text("two"),
            an_image("1"),
            an_image("2"),
            an_image("3"),
        ] {
            keep(copied);
        }

        let kinds = || -> Vec<Kind> {
            let list = history.list(SINCE).unwrap();
            list.into_iter().map(|(_, clip)| clip.kind).collect()
        };
        wait("all are kept", || kinds().len() == 6);
        let (image, text) = (Kind::Image, Kind::Text);
        assert_eq!(kinds(), [image, image, image, text, text, image]);
        assert_eq!(history.unconverted().unwrap().len(), 4);
    }

    #[test]
    fn what_is_copied_before_the_history_is_open_is_kept_once_it_is() {
        let folder = Folder::new();
        let history = open(&folder);
        let opened = Arc::clone(&history);
        let (go_on, wait_for_it) = channel();
        let mut keep = keep_in(
            move || {
                wait_for_it.recv().unwrap();
                Ok(opened)
            },
            nothing,
            OnTheWay::default(),
            |_| {},
        );
        keep(text("first"));
        keep(text("second"));
        assert!(texts(&history).is_empty());

        go_on.send(()).unwrap();

        wait("both are kept", || texts(&history).len() == 2);
        assert_eq!(texts(&history), ["second", "first"]);
    }

    #[test]
    fn a_copy_is_on_the_way_until_it_is_written_or_nothing_can_be() {
        let folder = Folder::new();
        let opened = open(&folder);
        for history in [Ok(Arc::clone(&opened)), Err("no key".to_owned())] {
            let on_the_way = OnTheWay::default();
            let (go_on, wait_for_it) = channel();
            let mut keep = keep_in(
                move || {
                    wait_for_it.recv().unwrap();
                    history
                },
                nothing,
                on_the_way.clone(),
                |_| {},
            );
            assert!(!on_the_way.is_any());
            keep(text("first"));
            keep(text("second"));
            assert!(on_the_way.is_any());

            go_on.send(()).unwrap();

            wait("none is on the way", || !on_the_way.is_any());
        }
        assert_eq!(texts(&opened).len(), 2);
    }

    #[test]
    fn two_copies_that_differ_only_in_what_is_not_seen_are_one() {
        let folder = Folder::new();
        let history = open(&folder);
        for own in OF_WEB_APPS {
            for data in ["1", "2"] {
                let contents = vec![Content::text("page"), content(0, own, data)];
                write(&history, copied(contents)).unwrap();
            }
        }
        assert_eq!(texts(&history), ["page"]);

        let styled = vec![Content::text("page"), content(0, "public.html", "<b>")];
        write(&history, copied(styled)).unwrap();
        assert_eq!(texts(&history), ["page", "page"]);
    }

    #[test]
    fn a_text_of_several_items_shows_them_all() {
        let folder = Folder::new();
        let history = open(&folder);
        let second = content(1, TEXT, "two");
        write(&history, copied(vec![Content::text("one"), second])).unwrap();
        assert_eq!(texts(&history), ["one\ntwo"]);
    }

    /// A text that is late is read after the ones behind it.
    #[test]
    fn a_text_of_several_items_is_in_their_order_whichever_was_read_first() {
        let folder = Folder::new();
        let history = open(&folder);
        let second = content(1, TEXT, "two");

        write(&history, copied(vec![second, Content::text("one")])).unwrap();

        assert_eq!(texts(&history), ["one\ntwo"]);
    }

    /// Files at the places, with bookmarks that macOS made at the time.
    fn files(places: &[&str], at: i64) -> Copied {
        let places = places.iter().enumerate();
        let contents = places.flat_map(|(item, place)| {
            [
                content(item, FILE, place),
                content(item, BOOKMARK, at.to_string()),
            ]
        });
        Copied {
            count: 0,
            what: What::Files(contents.collect()),
            source: Some("com.apple.finder".to_owned()),
            at,
        }
    }

    fn contents_of(copied: Copied) -> Vec<Content> {
        let What::Files(contents) = copied.what else {
            panic!("it is files: {copied:?}");
        };
        contents
    }

    #[test]
    fn files_copied_at_once_are_one_with_the_name_of_each() {
        let folder = Folder::new();
        let history = open(&folder);
        let copied = || files(&[REPORT, PHOTO, FOLDER], usage::now());

        let id = write(&history, copied()).unwrap();

        let list = history.list(SINCE).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].1.kind, Kind::Files);
        assert_eq!(list[0].1.text, "report.pdf\nphoto.png\nbills");
        assert_eq!(list[0].1.source_app.as_deref(), Some("com.apple.finder"));
        assert_eq!(history.contents(id).unwrap().len(), 6);
    }

    #[test]
    fn the_same_files_copied_again_are_one_that_macos_finds_as_they_are_now() {
        let folder = Folder::new();
        let history = open(&folder);
        let now = usage::now();
        let first = write(&history, files(&[REPORT, FOLDER], now - 4)).unwrap();
        // Not at the time it is by now, which can be after the times below.
        let another = Copied {
            at: now,
            ..text("another")
        };
        write(&history, another).unwrap();
        for (nth, places) in [
            [REPORT, FOLDER],
            // In another order, and as another app writes a folder.
            [FOLDER, REPORT],
            [REPORT, FOLDER.trim_end_matches('/')],
        ]
        .iter()
        .enumerate()
        {
            let at = now + 10 + i64::try_from(nth).unwrap();
            assert_eq!(write(&history, files(places, at)).unwrap(), first);
            assert_eq!(
                history.contents(first).unwrap(),
                contents_of(files(places, at))
            );
            let names: Vec<_> = places.iter().map(|place| name(place)).collect();
            assert_eq!(texts(&history), [names.join("\n"), "another".to_owned()]);
        }
    }

    #[test]
    fn some_of_the_files_or_a_text_with_their_names_are_another() {
        let folder = Folder::new();
        let history = open(&folder);
        for copied in [
            files(&[REPORT, PHOTO], usage::now()),
            files(&[REPORT], usage::now()),
            text(REPORT),
        ] {
            write(&history, copied).unwrap();
        }
        assert_eq!(texts(&history).len(), 3);
    }

    #[test]
    fn goes_on_with_the_next_copy_when_one_cannot_be_written() {
        keep_the_record();
        let folder = Folder::new();
        let history = open(&folder);
        let pages = |most: i64| {
            let connection = history.connection();
            connection
                .pragma_update(None, "max_page_count", most)
                .unwrap();
        };
        // The disk is as good as full for the first, as the count is not made less
        // than there are, and has room again for the next.
        let copies = [("x", 1), ("y", 1_000_000)]
            .into_iter()
            .map(|(letter, most)| {
                pages(most);
                let copied = Copied {
                    // Counts that no other test has.
                    count: 9110 + most.min(2),
                    ..text(&letter.repeat(100_000))
                };
                (copied, OnTheWay::default().count())
            });
        write_all(
            || Ok(Arc::clone(&history)),
            nothing,
            &Arc::new(|_| {}),
            copies,
        )
        .unwrap();

        assert_eq!(texts(&history), ["y".repeat(100_000)]);
        assert_eq!(
            recorded_with("copy 9111"),
            [(
                Level::Info,
                "did not keep copy 9111: it could not be written".to_owned()
            )]
        );
        // What SQLite says is wrong has nothing of the text.
        let recorded = recorded_with("could not keep what was copied");
        assert_eq!(
            recorded,
            [(
                Level::Error,
                "could not keep what was copied: database or disk is full".to_owned()
            )]
        );
    }

    #[test]
    fn stops_when_the_history_is_damaged_whoever_meets_it_first() {
        for (listed_first, copied) in [
            (false, text("after")),
            (true, text("after")),
            (false, an_image("after")),
            (true, an_image("after")),
        ] {
            let folder = Folder::new();
            let history = open(&folder);
            write(&history, text("before")).unwrap();
            let path = folder.join("history.db");
            let size = std::fs::metadata(&path).unwrap().len();
            std::fs::write(&path, vec![b'x'; usize::try_from(size).unwrap()]).unwrap();
            if listed_first {
                assert!(matches!(history.list(SINCE), Err(Failure::Broken(_))));
            }
            let (stop, stopped) = stopped();
            let mut keep = keep_in(move || Ok(history), nothing, OnTheWay::default(), stop);

            keep(copied);

            stopped.recv_timeout(PATIENCE).unwrap();
            // It goes nowhere, and does no harm.
            keep(text("later"));
        }
    }

    #[test]
    fn stops_when_the_history_cannot_be_opened() {
        keep_the_record();
        let (stop, stopped) = stopped();
        let mut keep = keep_in(
            || Err("no key".to_owned()),
            nothing,
            OnTheWay::default(),
            stop,
        );
        stopped.recv_timeout(PATIENCE).unwrap();
        keep(Copied {
            // A count that no other test has.
            count: 9120,
            ..text("lost")
        });
        assert_eq!(
            recorded_with("copy 9120"),
            [(
                Level::Info,
                "did not keep copy 9120: nothing can be written any more".to_owned()
            )]
        );
    }
}
