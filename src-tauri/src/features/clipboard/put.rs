//! What goes on the clipboard when something is taken out of the history. No
//! Tauri types.

use std::io;

use super::files::BOOKMARK;
use super::history::History;
use super::message::Content;
use super::read::TEXT;
use crate::support::store::Failure;

/// How much of a text is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    All,
    /// Without its styles.
    TextAlone,
}

#[derive(Debug, PartialEq)]
pub enum Put {
    /// The forms of each item, the items in their order and the forms of one with
    /// the best first.
    Contents(Vec<Content>),
    /// Files, by their URLs.
    Files(Vec<String>),
}

impl Put {
    /// Whether it is a text, which an input takes when it is pasted there. An image
    /// leaves the input as it is, and of a file its place would be typed.
    pub fn is_text(&self) -> bool {
        match self {
            Put::Contents(contents) => contents.iter().any(|content| content.form == TEXT),
            Put::Files(_) => false,
        }
    }
}

/// Why nothing is put on the clipboard.
#[derive(Debug, PartialEq)]
pub enum Nothing {
    /// It was deleted meanwhile.
    Gone,
    /// A file of it is gone, or on a disk that does not answer. The others are
    /// not put there without it.
    FileGone,
    /// It has no styles to leave out.
    HasNoStyles,
    Failed(String),
}

impl From<Failure> for Nothing {
    fn from(failure: Failure) -> Nothing {
        Nothing::Failed(failure.into_message())
    }
}

/// Reads what goes on the clipboard for a clip of the history. `find` says where
/// the file of each bookmark is now, which can take a few seconds.
pub fn read(
    history: &History,
    clip: i64,
    wanted: Wanted,
    find: impl FnOnce(Vec<Vec<u8>>) -> io::Result<Vec<Option<String>>>,
) -> Result<Put, Nothing> {
    let contents = history.contents(clip)?;
    if contents.iter().any(|content| content.form == TEXT) {
        return text(contents, wanted).map(Put::Contents);
    }
    if wanted == Wanted::TextAlone {
        return Err(Nothing::HasNoStyles);
    }
    let bookmarks = bookmarks_of(contents);
    if bookmarks.is_empty() {
        return images(history, clip).map(Put::Contents);
    }
    let places = find(bookmarks).map_err(|error| Nothing::Failed(error.to_string()))?;
    let places: Option<Vec<_>> = places.into_iter().collect();
    places.map(Put::Files).ok_or(Nothing::FileGone)
}

/// The bookmark of each file, the files in their order.
pub fn bookmarks_of(mut contents: Vec<Content>) -> Vec<Vec<u8>> {
    contents.retain(|content| content.form == BOOKMARK);
    contents.sort_by_key(|content| content.item);
    contents.into_iter().map(|content| content.data).collect()
}

/// The text goes last: an app that takes the first form it knows would leave the
/// styles out.
fn text(mut contents: Vec<Content>, wanted: Wanted) -> Result<Vec<Content>, Nothing> {
    contents.sort_by_key(|content| (content.item, content.form == TEXT));
    if wanted == Wanted::All {
        return Ok(contents);
    }
    if contents.iter().all(|content| content.form == TEXT) {
        return Err(Nothing::HasNoStyles);
    }
    let texts: Vec<_> = contents
        .into_iter()
        .filter(|content| content.form == TEXT)
        .map(|content| content.data)
        .collect();
    Ok(vec![Content {
        item: 0,
        form: TEXT.to_owned(),
        data: texts.join(&b'\n'),
    }])
}

fn images(history: &History, clip: i64) -> Result<Vec<Content>, Nothing> {
    let stored = history.images(clip)?;
    if stored.is_empty() {
        return Err(Nothing::Gone);
    }
    stored
        .into_iter()
        .enumerate()
        .map(|(item, stored)| {
            let image = history.image(stored.id)?.ok_or(Nothing::Gone)?;
            Ok(Content {
                item,
                form: image.about.form,
                data: image.data,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::clipboard::files::testing::{DELETED, MOVED, MOVED_TO, PHOTO};
    use crate::features::clipboard::history::key::testing::Memory;
    use crate::features::clipboard::history::{Clip, Digest, Kind};
    use crate::features::clipboard::image::TIFF;
    use crate::features::clipboard::image::testing::image;
    use crate::features::clipboard::message::testing::content;
    use crate::features::clipboard::read::{FILE, OF_WEB_APPS};
    use crate::testing::Folder;

    const RTF: &str = "public.rtf";
    const HTML: &str = "public.html";
    const NOW: i64 = 1_797_000_000_000;

    /// Nothing is too old for the history.
    const SINCE: i64 = 0;

    fn open(folder: &Folder) -> History {
        History::open(folder.path(), &Memory::default(), SINCE).unwrap()
    }

    fn clip(kind: Kind) -> Clip {
        Clip {
            kind,
            copied_at: NOW,
            source_app: None,
            text: String::new(),
        }
    }

    fn keep_text(history: &History, contents: &[Content]) -> i64 {
        let digest = Digest::of(Kind::Text, contents);
        history
            .keep(&clip(Kind::Text), contents, digest, true)
            .unwrap()
    }

    /// The bookmark of each tells its place to [`find`], and the place it is kept with
    /// is another.
    fn keep_files(history: &History, places: &[&str]) -> i64 {
        let contents: Vec<_> = places
            .iter()
            .enumerate()
            .flat_map(|(item, place)| {
                [
                    content(item, FILE, "file:///where/it/was"),
                    content(item, BOOKMARK, place),
                ]
            })
            .collect();
        let digest = Digest::of(Kind::Files, &contents);
        history
            .keep_files(&clip(Kind::Files), &contents, digest)
            .unwrap()
    }

    fn no_files(_: Vec<Vec<u8>>) -> io::Result<Vec<Option<String>>> {
        panic!("it looks for files")
    }

    #[test]
    fn only_a_text_is_one_an_input_takes() {
        let styled = vec![content(0, RTF, "{}"), content(0, TEXT, "plain")];
        assert!(Put::Contents(styled).is_text());
        assert!(!Put::Contents(vec![content(0, TIFF, "II*")]).is_text());
        assert!(!Put::Files(vec![PHOTO.to_owned()]).is_text());
    }

    fn find(bookmarks: Vec<Vec<u8>>) -> io::Result<Vec<Option<String>>> {
        let find = |bookmark: Vec<u8>| match std::str::from_utf8(&bookmark).unwrap() {
            DELETED => None,
            MOVED => Some(MOVED_TO.to_owned()),
            place => Some(place.to_owned()),
        };
        Ok(bookmarks.into_iter().map(find).collect())
    }

    #[test]
    fn a_text_goes_with_its_styles_before_it() {
        let folder = Folder::new();
        let history = open(&folder);
        let own = OF_WEB_APPS[0];
        // As it is read: the text of every item first.
        let id = keep_text(
            &history,
            &[
                content(0, TEXT, "one"),
                content(1, TEXT, "two"),
                content(0, RTF, "{one}"),
                content(0, HTML, "<b>one</b>"),
                content(1, own, "own"),
            ],
        );
        assert_eq!(
            read(&history, id, Wanted::All, no_files),
            Ok(Put::Contents(vec![
                content(0, RTF, "{one}"),
                content(0, HTML, "<b>one</b>"),
                content(0, TEXT, "one"),
                content(1, own, "own"),
                content(1, TEXT, "two"),
            ]))
        );
        assert_eq!(
            read(&history, id, Wanted::TextAlone, no_files),
            Ok(Put::Contents(vec![content(0, TEXT, "one\ntwo")]))
        );
    }

    #[test]
    fn only_a_text_with_styles_can_go_without_them() {
        let folder = Folder::new();
        let history = open(&folder);
        let plain = keep_text(&history, &[content(0, TEXT, "plain")]);
        assert_eq!(
            read(&history, plain, Wanted::All, no_files),
            Ok(Put::Contents(vec![content(0, TEXT, "plain")]))
        );
        let image = history
            .keep_images(&clip(Kind::Image), vec![image(TIFF, 3, 2, "a")])
            .unwrap();
        for id in [plain, image, keep_files(&history, &[PHOTO])] {
            assert_eq!(
                read(&history, id, Wanted::TextAlone, no_files),
                Err(Nothing::HasNoStyles)
            );
        }
    }

    #[test]
    fn each_image_goes_as_an_item_in_the_form_it_is_kept_in() {
        let folder = Folder::new();
        let history = open(&folder);
        let images = vec![image(TIFF, 3, 2, "a"), image("public.jpeg", 3, 2, "b")];
        let data: Vec<_> = images.iter().map(|image| image.data.clone()).collect();
        let id = history.keep_images(&clip(Kind::Image), images).unwrap();
        let Ok(Put::Contents(contents)) = read(&history, id, Wanted::All, no_files) else {
            panic!("no contents");
        };
        let forms: Vec<_> = contents
            .iter()
            .map(|content| (content.item, content.form.as_str()))
            .collect();
        assert_eq!(forms, [(0, TIFF), (1, "public.jpeg")]);
        assert!(contents.iter().map(|content| &content.data).eq(&data));
    }

    #[test]
    fn files_go_from_where_they_are_now_and_all_or_none() {
        let folder = Folder::new();
        let history = open(&folder);
        let id = keep_files(&history, &[PHOTO, MOVED]);
        assert_eq!(
            read(&history, id, Wanted::All, find),
            Ok(Put::Files(vec![PHOTO.to_owned(), MOVED_TO.to_owned()]))
        );
        let id = keep_files(&history, &[PHOTO, DELETED, MOVED]);
        assert_eq!(
            read(&history, id, Wanted::All, find),
            Err(Nothing::FileGone)
        );
    }

    #[test]
    fn nothing_goes_of_what_was_deleted() {
        let folder = Folder::new();
        let history = open(&folder);
        let id = keep_text(&history, &[content(0, TEXT, "text")]);
        history.delete(id).unwrap();
        assert_eq!(
            read(&history, id, Wanted::All, no_files),
            Err(Nothing::Gone)
        );
    }
}
