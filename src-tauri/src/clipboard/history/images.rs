//! The images of the clipboard history. A row of `clip_images` says in which
//! file (`files.rs`) the image is, and has the only key to it.
//!
//! The file is there before its row is, and the row is gone before its file is:
//! when Hako stops in between, a file is left that nothing can read, and
//! [`History::clean`] deletes it. Both that and writing a file up to its row are
//! done while no other Hako can write to the history, or one could take the
//! file of the other for such a file.

use std::collections::{HashMap, HashSet};

use rusqlite::{OptionalExtension, Row, Transaction, params};

use super::files::{Key, Sealed, unseal};
use super::{Clip, Digest, History, add_clip, begin, same_as, was_copied_again};
use crate::clipboard::convert::Converted;
use crate::clipboard::image::{About, Image, PNG};
use crate::store::Failure;

/// An image in the history, which is read on its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    pub id: i64,
    pub about: About,
    /// Whether the smaller one is made.
    pub has_small: bool,
}

impl History {
    /// Keeps the images that were copied at once, as they are, and gives the
    /// number of the clip. Images that are there already are not kept twice.
    pub fn keep_images(&self, clip: &Clip, images: Vec<Image>) -> Result<i64, Failure> {
        let digest = Digest::of_images(&images);
        let images = images
            .into_iter()
            .map(|image| Ok((image.about, Sealed::new(image.data)?)))
            .collect::<Result<Vec<_>, String>>()
            .map_err(Failure::Other)?;
        self.change_with_files(|transaction| {
            // Images are only kept whole.
            if let Some((id, _)) = same_as(transaction, digest)? {
                was_copied_again(transaction, id, clip.copied_at)?;
                return Ok(id);
            }
            let id = add_clip(transaction, clip, digest, true)?;
            for (about, sealed) in &images {
                self.write(sealed)?;
                transaction.execute(
                    "INSERT INTO clip_images (clip, type, width, height, file, key)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        id,
                        about.form,
                        about.width,
                        about.height,
                        sealed.name,
                        sealed.key
                    ],
                )?;
            }
            Ok(id)
        })
    }

    /// The images of what was copied, in the order they were given in.
    pub fn images(&self, clip: i64) -> Result<Vec<Stored>, Failure> {
        Ok(self
            .store
            .connection()
            .prepare(
                "SELECT id, type, width, height, small_file IS NOT NULL FROM clip_images
                WHERE clip = ?1 ORDER BY id",
            )?
            .query_map([clip], stored)?
            .collect::<Result<_, _>>()?)
    }

    /// The images of all that [`list`](History::list) gives, by the number of the
    /// clip.
    pub fn list_images(&self, since: i64) -> Result<HashMap<i64, Vec<Stored>>, Failure> {
        let mut images: HashMap<i64, Vec<Stored>> = HashMap::new();
        for image in self
            .store
            .connection()
            .prepare(
                "SELECT clip_images.id, type, width, height, small_file IS NOT NULL, clip
                FROM clip_images JOIN clips ON clips.id = clip
                WHERE copied_at >= ?1 ORDER BY clip_images.id",
            )?
            .query_map([since], |row| Ok((row.get(5)?, stored(row)?)))?
        {
            let (clip, image) = image?;
            images.entry(clip).or_default().push(image);
        }
        Ok(images)
    }

    /// An image as it was copied, or the PNG that took the place of a TIFF.
    /// None when it was deleted.
    pub fn image(&self, id: i64) -> Result<Option<Image>, Failure> {
        self.read(id, |transaction| {
            transaction
                .query_row(
                    "SELECT file, key, type, width, height FROM clip_images WHERE id = ?1",
                    [id],
                    |row| {
                        let about = About {
                            form: row.get(2)?,
                            width: row.get(3)?,
                            height: row.get(4)?,
                        };
                        Ok(((row.get(0)?, row.get(1)?), about))
                    },
                )
                .optional()
        })
        .map(|read| read.map(|(data, about)| Image { about, data }))
    }

    /// The smaller PNG of an image. None when it was deleted, or is not made
    /// yet.
    pub fn small_image(&self, id: i64) -> Result<Option<Vec<u8>>, Failure> {
        self.read(id, |transaction| {
            transaction
                .query_row(
                    "SELECT small_file, small_key FROM clip_images
                    WHERE id = ?1 AND small_file IS NOT NULL",
                    [id],
                    |row| Ok(((row.get(0)?, row.get(1)?), ())),
                )
                .optional()
        })
        .map(|read| read.map(|(data, ())| data))
    }

    /// Reads the file that a row found by `find` is about. The row cannot change
    /// until the file is open, and an open file can be read once it is deleted.
    fn read<T>(
        &self,
        id: i64,
        find: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<Option<((String, Key), T)>>,
    ) -> Result<Option<(Vec<u8>, T)>, Failure> {
        let (file, key, rest) = {
            let mut connection = self.store.connection();
            let transaction = connection.transaction()?;
            let Some(((name, key), rest)) = find(&transaction)? else {
                return Ok(None);
            };
            let file = self.files.open(&name).map_err(|error| {
                Failure::Other(format!("could not open the file of image {id}: {error}"))
            })?;
            (file, key, rest)
        };
        let data = unseal(file, &key)
            .map_err(|error| Failure::Other(error).during(&format!("reading image {id}")))?;
        Ok(Some((data, rest)))
    }

    /// The images that are not converted yet, the latest first.
    pub fn unconverted(&self) -> Result<Vec<i64>, Failure> {
        Ok(self
            .store
            .connection()
            .prepare(
                "SELECT clip_images.id FROM clip_images JOIN clips ON clips.id = clip
                WHERE small_file IS NULL ORDER BY copied_at DESC, clip DESC, clip_images.id",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?)
    }

    /// Keeps what was made of an image, and gives the number of its clip. None
    /// when it was deleted meanwhile, or another Hako converted it.
    pub fn converted(&self, id: i64, converted: Converted) -> Result<Option<i64>, Failure> {
        let small = Sealed::new(converted.small).map_err(Failure::Other)?;
        let png = converted
            .png
            .map(Sealed::new)
            .transpose()
            .map_err(Failure::Other)?;
        let clip = self.change_with_files(|transaction| {
            let clip = transaction
                .query_row(
                    "SELECT clip FROM clip_images WHERE id = ?1 AND small_file IS NULL",
                    [id],
                    |row| row.get(0),
                )
                .optional()?;
            if clip.is_none() {
                return Ok(None);
            }
            self.write(&small)?;
            transaction.execute(
                "UPDATE clip_images SET small_file = ?2, small_key = ?3 WHERE id = ?1",
                params![id, small.name, small.key],
            )?;
            if let Some(png) = &png {
                self.write(png)?;
                transaction.execute(
                    "UPDATE clip_images SET type = ?2, file = ?3, key = ?4 WHERE id = ?1",
                    params![id, PNG, png.name, png.key],
                )?;
            }
            Ok(clip)
        })?;
        if clip.is_some() && png.is_some() {
            // The key of the TIFF is still in the file of the database.
            self.mark_left_over();
            self.clean();
        }
        Ok(clip)
    }

    /// Deletes the files that no row is about. A failure is only recorded: what
    /// is left cannot be read, and is deleted the next time.
    pub(super) fn clean(&self) {
        if let Err(error) = self.try_to_clean() {
            log::error!(
                "could not delete the files of images that are gone from the history: {}",
                error.into_message()
            );
        }
    }

    fn try_to_clean(&self) -> Result<(), Failure> {
        let mut connection = self.store.connection();
        let transaction = begin(&mut connection)?;
        let names: HashSet<String> = transaction
            .prepare(
                "SELECT file FROM clip_images
                UNION ALL SELECT small_file FROM clip_images WHERE small_file IS NOT NULL",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        self.files
            .keep_only(&names)
            .map_err(|error| Failure::Other(error.to_string()))
    }

    /// Makes a change that writes files too, all of it or nothing.
    fn change_with_files<T>(
        &self,
        change: impl FnOnce(&Transaction<'_>) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let changed = {
            let mut connection = self.store.connection();
            begin(&mut connection).and_then(|transaction| {
                let result = change(&transaction)?;
                transaction.commit()?;
                Ok(result)
            })
        };
        if changed.is_err() {
            self.clean();
        }
        changed
    }

    fn write(&self, sealed: &Sealed) -> Result<(), Failure> {
        self.files
            .write(sealed)
            .map_err(|error| Failure::Other(format!("could not write an image: {error}")))
    }
}

/// An image of a row that starts with its id, type, width and height, and whether the
/// smaller one is made.
fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    Ok(Stored {
        id: row.get(0)?,
        about: About {
            form: row.get(1)?,
            width: row.get(2)?,
            height: row.get(3)?,
        },
        has_small: row.get(4)?,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use super::super::key::testing::Memory;
    use super::super::{FILE_NAME, IMAGES, Kind};
    use super::*;
    use crate::clipboard::image::TIFF;
    use crate::clipboard::image::testing::image;
    use crate::testing::Folder;

    /// Some time in December 2026.
    const NOW: i64 = 1_797_000_000_000;

    /// What was copied before is too old.
    const SINCE: i64 = NOW - 2_592_000_000;

    fn open(folder: &Folder) -> History {
        History::open(folder.path(), &Memory::default(), SINCE).unwrap()
    }

    /// Not encrypted, so that what is left in the file can be found.
    fn open_in_the_clear(folder: &Folder) -> History {
        History::try_open(&folder.join(FILE_NAME), None, SINCE).unwrap()
    }

    fn clip(copied_at: i64) -> Clip {
        Clip {
            kind: Kind::Image,
            copied_at,
            source_app: Some("com.apple.Preview".to_owned()),
            text: String::new(),
        }
    }

    fn keep(history: &History, copied_at: i64, images: &[&Image]) -> i64 {
        let images = images.iter().copied().cloned().collect();
        history.keep_images(&clip(copied_at), images).unwrap()
    }

    fn png(shows: &str) -> Image {
        image(PNG, 300, 200, shows)
    }

    fn read(history: &History, clip: i64) -> Vec<Image> {
        let images = history.images(clip).unwrap();
        images
            .into_iter()
            .map(|stored| history.image(stored.id).unwrap().unwrap())
            .collect()
    }

    fn only(history: &History, clip: i64) -> i64 {
        let images = history.images(clip).unwrap();
        assert_eq!(images.len(), 1, "{images:?}");
        images[0].id
    }

    fn files(folder: &Folder) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder.join(IMAGES))
            .map(|entries| {
                entries
                    .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    fn holds(path: &Path, what: &[u8]) -> bool {
        fs::read(path)
            .unwrap()
            .windows(what.len())
            .any(|bytes| bytes == what)
    }

    fn converted(small: &str, png: Option<&str>) -> Converted {
        Converted {
            small: small.as_bytes().to_owned(),
            png: png.map(|png| png.as_bytes().to_owned()),
        }
    }

    /// The keys of an image and of the smaller one.
    fn keys(history: &History, id: i64) -> (Key, Option<Key>) {
        history
            .connection()
            .query_row(
                "SELECT key, small_key FROM clip_images WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    }

    #[test]
    fn keeps_the_images_copied_at_once_as_they_are_for_the_next_run() {
        let folder = Folder::new();
        let keychain = Memory::default();
        let open = || History::open(folder.path(), &keychain, SINCE).unwrap();
        let images = [
            png("one"),
            image(TIFF, 5, 6, "two"),
            // The same twice is two.
            image("public.heic", 7, 8, "three"),
            png("one"),
        ];
        let history = open();
        let id = keep(&history, NOW, &images.each_ref());
        drop(history);

        let history = open();

        assert_eq!(history.list(SINCE).unwrap(), [(id, clip(NOW))]);
        assert_eq!(read(&history, id), images);
        let about: Vec<_> = history
            .images(id)
            .unwrap()
            .into_iter()
            .map(|stored| stored.about)
            .collect();
        assert_eq!(about, images.map(|image| image.about));
    }

    #[test]
    fn lists_the_images_of_each_clip_with_their_size() {
        let folder = Folder::new();
        let history = open(&folder);
        keep(&history, SINCE - 1, &[&png("too old")]);
        let two = keep(&history, NOW, &[&png("one"), &image(TIFF, 5, 6, "two")]);
        let one = keep(&history, NOW, &[&png("three")]);

        let listed = history.list_images(SINCE).unwrap();

        let expected = [two, one].map(|clip| (clip, history.images(clip).unwrap()));
        assert_eq!(listed, HashMap::from(expected));
        assert_eq!((listed[&two][1].about.width, listed[&two].len()), (5, 2));
        assert!(!listed[&one][0].has_small);

        history
            .converted(listed[&one][0].id, converted("small", None))
            .unwrap();
        assert!(history.list_images(SINCE).unwrap()[&one][0].has_small);
        assert!(history.images(one).unwrap()[0].has_small);
    }

    #[test]
    fn nothing_on_the_disk_shows_what_an_image_shows() {
        let folder = Folder::new();
        let history = open(&folder);
        let id = keep(&history, NOW, &[&png("a secret")]);
        history
            .converted(only(&history, id), converted("a smaller secret", None))
            .unwrap();

        let names = files(&folder);
        assert_eq!(names.len(), 2);
        for name in names {
            assert!(!holds(&folder.join(IMAGES).join(&name), b"secret"));
            assert!(!name.contains("png"), "{name}");
        }
        assert!(!holds(&folder.join(FILE_NAME), b"secret"));
    }

    #[test]
    fn leaves_no_key_and_no_file_of_an_image_that_was_deleted() {
        let folder = Folder::new();
        let history = open_in_the_clear(&folder);
        let deleted = keep(&history, NOW, &[&png("deleted")]);
        let image = only(&history, deleted);
        history
            .converted(image, converted("small", Some("png")))
            .unwrap();
        let (key, small_key) = keys(&history, image);
        let path = folder.join(FILE_NAME);
        assert!(holds(&path, &key) && holds(&path, &small_key.unwrap()));

        history.delete(deleted).unwrap();
        history.tidy(SINCE).unwrap();

        assert!(!holds(&path, &key) && !holds(&path, &small_key.unwrap()));
        assert_eq!(files(&folder), [""; 0]);
    }

    #[test]
    fn leaves_no_key_and_no_file_of_a_tiff_that_gave_way_to_a_png() {
        let folder = Folder::new();
        let history = open_in_the_clear(&folder);
        let ids: Vec<i64> = (0..100)
            .map(|number| {
                let tiff = image(TIFF, 300, 200, &number.to_string());
                let clip = keep(&history, NOW, &[&tiff]);
                only(&history, clip)
            })
            .collect();
        let old: Vec<Key> = ids.iter().map(|id| keys(&history, *id).0).collect();
        let tiffs = files(&folder);
        let left = || {
            old.iter()
                .filter(|key| holds(&folder.join(FILE_NAME), *key))
                .count()
        };

        for id in &ids {
            history
                .converted(*id, converted("small", Some("png")))
                .unwrap();
        }
        // Replacing alone leaves some: were it not so, this would show nothing.
        assert!(left() > 0);
        history.tidy(SINCE).unwrap();

        assert_eq!(left(), 0);
        let now = files(&folder);
        assert_eq!(now.len(), 200);
        assert!(tiffs.iter().all(|tiff| !now.contains(tiff)));
        let png = history.image(ids[0]).unwrap().unwrap();
        assert_eq!((png.about.form.as_str(), &*png.data), (PNG, &b"png"[..]));
        assert_eq!((png.about.width, png.about.height), (300, 200));
        assert_eq!(history.small_image(ids[0]).unwrap().unwrap(), b"small");
    }

    #[test]
    fn an_image_copied_again_moves_to_the_top_even_once_it_is_converted() {
        let folder = Folder::new();
        let history = open(&folder);
        let cat = image(TIFF, 300, 200, "a cat");
        let id = keep(&history, NOW - 2, &[&cat]);
        history
            .converted(only(&history, id), converted("small", Some("png")))
            .unwrap();
        let other = keep(&history, NOW - 1, &[&png("a cat")]);
        let before = files(&folder);

        assert_eq!(keep(&history, NOW, &[&cat]), id);

        assert_eq!(
            history.list(SINCE).unwrap(),
            [(id, clip(NOW)), (other, clip(NOW - 1))]
        );
        assert_eq!(files(&folder), before);
        // Together with another, it is another clip.
        let both = keep(&history, NOW, &[&cat, &png("a dog")]);
        assert_ne!(both, id);
    }

    #[test]
    fn deletes_the_files_of_what_is_gone_and_no_other() {
        let folder = Folder::new();
        let history = open(&folder);
        let old = keep(&history, SINCE, &[&png("old")]);
        let deleted = keep(&history, NOW - 1, &[&png("deleted"), &png("too")]);
        let kept = keep(&history, NOW, &[&png("kept")]);
        assert_eq!(files(&folder).len(), 4);

        history.delete(deleted).unwrap();
        assert_eq!(files(&folder).len(), 2);
        assert_eq!(read(&history, old), [png("old")]);

        history.tidy(SINCE + 1).unwrap();
        assert_eq!(files(&folder).len(), 1);
        assert_eq!(read(&history, kept), [png("kept")]);
    }

    #[test]
    fn deletes_what_was_left_when_hako_stopped_once_it_starts_again() {
        let folder = Folder::new();
        let history = open_in_the_clear(&folder);
        let kept = keep(&history, NOW, &[&png("kept")]);
        let before = files(&folder);
        // As it is after the file is written and before its row is, and after
        // the row is deleted and before the file is.
        for data in [b"half".to_vec(), b"whole".to_vec()] {
            history.files.write(&Sealed::new(data).unwrap()).unwrap();
        }
        assert_eq!(files(&folder).len(), 3);
        drop(history);

        let history = open_in_the_clear(&folder);

        assert_eq!(files(&folder), before);
        assert_eq!(read(&history, kept), [png("kept")]);
    }

    #[test]
    fn leaves_the_file_that_another_hako_is_writing() {
        let folder = Folder::new();
        let history = open_in_the_clear(&folder);
        let path = folder.join(FILE_NAME);
        let running = open_in_the_clear(&folder);
        let clip = keep(&history, NOW, &[&png("kept")]);
        let id = only(&history, clip);
        let deletes: [Box<dyn FnOnce() + Send>; 2] = [
            Box::new(move || running.clean()),
            Box::new(move || drop(History::try_open(&path, None, SINCE).unwrap())),
        ];
        for deletes in deletes {
            let (written, wait_for_it) = channel();
            let deleting = thread::spawn(move || {
                wait_for_it.recv().unwrap();
                deletes();
            });

            let sealed = Sealed::new(b"small".to_vec()).unwrap();
            history
                .change_with_files(|transaction| {
                    history.write(&sealed)?;
                    written.send(()).unwrap();
                    // It would have deleted the file by now.
                    thread::sleep(Duration::from_millis(300));
                    transaction.execute(
                        "UPDATE clip_images SET small_file = ?2, small_key = ?3 WHERE id = ?1",
                        params![id, sealed.name, sealed.key],
                    )?;
                    Ok(())
                })
                .unwrap();
            deleting.join().unwrap();

            assert_eq!(history.small_image(id).unwrap().unwrap(), b"small");
        }
    }

    #[test]
    fn a_text_waits_for_the_image_that_another_hako_is_writing() {
        let folder = Folder::new();
        let history = open_in_the_clear(&folder);
        let other = open_in_the_clear(&folder);
        let (written, wait_for_it) = channel();
        let keeping = thread::spawn(move || {
            wait_for_it.recv().unwrap();
            let clip = Clip {
                kind: Kind::Text,
                ..clip(NOW)
            };
            other.keep(&clip, &[], Digest::of(Kind::Text, &[]), true)
        });

        history
            .change_with_files(|_| {
                written.send(()).unwrap();
                // It would have been refused by now.
                thread::sleep(Duration::from_millis(300));
                Ok(())
            })
            .unwrap();

        assert!(keeping.join().unwrap().is_ok());
    }

    #[test]
    fn a_large_image_and_a_small_one_are_as_they_were_once_hako_starts_again() {
        let folder = Folder::new();
        let keys = Memory::default();
        let large = Image {
            data: vec![7; 60_000_000],
            ..image(PNG, 6000, 4000, "")
        };
        let small = image(PNG, 1, 1, "a dot");
        let history = History::open(folder.path(), &keys, SINCE).unwrap();
        let clip = keep(&history, NOW, &[&large, &small]);
        drop(history);

        let history = History::open(folder.path(), &keys, SINCE).unwrap();

        assert!(read(&history, clip) == [large, small]);
    }

    #[test]
    fn deletes_nothing_when_the_history_cannot_be_opened() {
        let folder = Folder::new();
        let history = open_in_the_clear(&folder);
        keep(&history, NOW, &[&png("kept")]);
        let before = files(&folder);
        history
            .connection()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        drop(history);

        assert!(History::try_open(&folder.join(FILE_NAME), None, SINCE).is_err());
        assert_eq!(files(&folder), before);
        let refuses = Memory {
            refuses_to_read: true,
            ..Memory::default()
        };
        assert!(History::open(folder.path(), &refuses, SINCE).is_err());
        assert_eq!(files(&folder), before);
    }

    #[test]
    fn leaves_nothing_of_images_that_could_not_all_be_kept_and_keeps_the_next() {
        let folder = Folder::new();
        let history = open(&folder);
        history
            .connection()
            .execute_batch(
                "CREATE TRIGGER fails BEFORE INSERT ON clip_images WHEN new.width = 1
                BEGIN SELECT RAISE(ABORT, 'stopped'); END",
            )
            .unwrap();
        let images = vec![png("one"), image(PNG, 1, 1, "two")];

        assert!(history.keep_images(&clip(NOW), images).is_err());

        assert_eq!(files(&folder), [""; 0]);
        assert!(history.list(SINCE).unwrap().is_empty());
        let next = keep(&history, NOW, &[&png("next")]);
        assert_eq!(read(&history, next), [png("next")]);
    }

    #[test]
    fn an_image_whose_file_is_not_the_one_it_was_cannot_be_read_and_the_others_can() {
        let folder = Folder::new();
        let history = open(&folder);
        let path = |id| {
            let name: String = history
                .connection()
                .query_row("SELECT file FROM clip_images WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .unwrap();
            folder.join(IMAGES).join(name)
        };
        let clip = keep(
            &history,
            NOW,
            &["one", "two", "three", "four", "five"].map(png).each_ref(),
        );
        let ids: Vec<i64> = history
            .images(clip)
            .unwrap()
            .iter()
            .map(|image| image.id)
            .collect();
        // Two change places, one is changed, and one is deleted.
        let swapped = folder.join("swapped");
        fs::rename(path(ids[0]), &swapped).unwrap();
        fs::rename(path(ids[1]), path(ids[0])).unwrap();
        fs::rename(&swapped, path(ids[1])).unwrap();
        let mut changed = fs::read(path(ids[2])).unwrap();
        changed[3] ^= 1;
        fs::write(path(ids[2]), changed).unwrap();
        fs::remove_file(path(ids[3])).unwrap();

        for id in &ids[..4] {
            assert!(history.image(*id).is_err(), "image {id}");
        }
        assert_eq!(history.image(ids[4]).unwrap().unwrap(), png("five"));
        // It is said of the image and not of the history, which goes on.
        assert!(matches!(history.image(ids[3]), Err(Failure::Other(_))));
    }

    #[test]
    fn what_is_made_of_an_image_that_was_deleted_meanwhile_is_not_kept() {
        let folder = Folder::new();
        let history = open(&folder);
        let clip = keep(&history, NOW, &[&image(TIFF, 3, 2, "a cat")]);
        let id = only(&history, clip);
        history.delete(clip).unwrap();

        history
            .converted(id, converted("small", Some("png")))
            .unwrap();

        assert_eq!(files(&folder), [""; 0]);
        assert_eq!(history.image(id).unwrap(), None);
        assert_eq!(history.small_image(id).unwrap(), None);
        // The next image is not taken for it.
        let next = keep(&history, NOW, &[&png("next")]);
        assert_ne!(only(&history, next), id);
    }

    #[test]
    fn what_two_hakos_make_of_an_image_is_kept_once() {
        let folder = Folder::new();
        let history = open_in_the_clear(&folder);
        let other = open_in_the_clear(&folder);
        let clip = keep(&history, NOW, &[&image(TIFF, 3, 2, "a cat")]);
        let id = only(&history, clip);

        history
            .converted(id, converted("small", Some("png")))
            .unwrap();
        other
            .converted(id, converted("other small", Some("other png")))
            .unwrap();

        assert_eq!(files(&folder).len(), 2);
        assert_eq!(history.image(id).unwrap().unwrap().data, b"png");
        assert_eq!(history.small_image(id).unwrap().unwrap(), b"small");
    }

    #[test]
    fn an_image_can_be_read_whenever_it_is_replaced() {
        let folder = Folder::new();
        let history = Arc::new(open_in_the_clear(&folder));
        let other = open_in_the_clear(&folder);
        let ids: Vec<i64> = (0..30)
            .map(|number| {
                let tiff = image(TIFF, 3, 2, &number.to_string());
                let clip = keep(&history, NOW, &[&tiff]);
                only(&history, clip)
            })
            .collect();
        let replacing = {
            let ids = ids.clone();
            thread::spawn(move || {
                for id in ids {
                    let new = Some("a png");
                    other.converted(id, converted("small", new)).unwrap();
                }
            })
        };
        let mut both = (false, false);
        while !replacing.is_finished() {
            for id in &ids {
                let image = history.image(*id).unwrap().unwrap();
                let is_new = image.data == b"a png";
                assert_eq!(image.about.form == PNG, is_new, "{image:?}");
                both = (both.0 || is_new, both.1 || !is_new);
            }
        }
        replacing.join().unwrap();
        assert_eq!(both, (true, true), "it was read before and after");
    }
}
