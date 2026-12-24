//! The history as the page sees it while it is opened, changes and breaks. No
//! Tauri types.
//!
//! The page has a copy of the history (`shown.rs`), which is made anew when
//! something is kept: what was copied can take the place of what is there, or
//! only move it. Each change here says whether the page is to search again.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::history::{History, Kind};
use super::on_the_way::OnTheWay;
use super::shown::{Read, Shown, What};
use crate::store::Failure;

#[derive(Default)]
pub struct View {
    history: Mutex<Opened>,
    pub shown: Shown,
    /// Held from reading the history until the page has what was read, and while
    /// something is deleted from both. What was read before a change would undo
    /// it otherwise.
    one_at_a_time: Mutex<()>,
    /// What is deleted, and the file being made again without it.
    on_the_way: OnTheWay,
}

#[derive(Clone, Default)]
enum Opened {
    /// Opening it reads all of it.
    #[default]
    NotYet,
    Open(Arc<History>),
    /// It could not be opened, or was damaged since.
    Broken,
}

impl View {
    /// The history, while there is one to use.
    pub fn history(&self) -> Option<Arc<History>> {
        match &*lock(&self.history) {
            Opened::Open(history) => Some(Arc::clone(history)),
            Opened::NotYet | Opened::Broken => None,
        }
    }

    pub fn opened(&self, history: Arc<History>, since: i64) -> bool {
        *lock(&self.history) = Opened::Open(history);
        self.read(since)
    }

    /// Nothing can be read or kept until Hako starts again.
    pub fn broke(&self, since: i64) -> bool {
        *lock(&self.history) = Opened::Broken;
        self.read(since)
    }

    /// Reads the history, if the page shows it. One that is not open yet is read
    /// once it is.
    pub fn read(&self, since: i64) -> bool {
        let shows_already = {
            let _alone = lock(&self.one_at_a_time);
            let Some(round) = self.shown.round() else {
                return false;
            };
            // It is let go before the history is read.
            let opened = lock(&self.history).clone();
            let read = match opened {
                Opened::NotYet => return false,
                Opened::Broken => None,
                Opened::Open(history) => match read_all(&history, since) {
                    Ok(read) => Some(read),
                    Err(error) => {
                        let error = error.into_message();
                        log::error!("failed to read the clipboard history: {error}");
                        None
                    }
                },
            };
            self.shown.put(round, read)
        };
        self.shown.prepare();
        shows_already
    }

    /// A clip has a new smaller image.
    pub fn converted(&self, id: i64) -> bool {
        let _alone = lock(&self.one_at_a_time);
        let Some(history) = self.history() else {
            return false;
        };
        match history.images(id) {
            Ok(images) => self.shown.put_images(id, images),
            Err(error) => {
                let error = error.into_message();
                log::error!("failed to read the images of a clip: {error}");
                false
            }
        }
    }

    pub fn delete(&self, id: i64) -> Result<(), String> {
        self.delete_with(|history| history.delete(id), |shown| shown.deleted(id))
    }

    pub fn delete_all(&self) -> Result<(), String> {
        self.delete_with(History::delete_all, Shown::deleted_all)
    }

    /// Has the history keep what was copied since `to`, and no longer since `from`,
    /// and `write` the choice that says so. What the user can see goes only if it
    /// `may`: otherwise nothing is changed when there is any, and this gives how
    /// many clips there are.
    pub fn change_since(
        &self,
        from: i64,
        to: i64,
        may: bool,
        write: impl FnOnce() -> Result<(), String>,
    ) -> Result<usize, String> {
        let _counted = self.on_the_way.count();
        let _alone = lock(&self.one_at_a_time);
        let history = self.history().ok_or("the history is not open")?;
        if !may {
            let going = history.count(from, to).map_err(Failure::into_message)?;
            if going > 0 {
                return Ok(going);
            }
        }
        // What was too old already would be seen again after a longer time.
        history
            .delete_before(from.max(to))
            .map_err(Failure::into_message)?;
        write()?;
        Ok(0)
    }

    fn delete_with(
        &self,
        delete: impl FnOnce(&History) -> Result<(), Failure>,
        deleted: impl FnOnce(&Shown),
    ) -> Result<(), String> {
        let _counted = self.on_the_way.count();
        let _alone = lock(&self.one_at_a_time);
        let history = self.history().ok_or("the history is not open")?;
        delete(&history).map_err(Failure::into_message)?;
        deleted(&self.shown);
        Ok(())
    }

    /// Takes what is too old and what was deleted out of the file of `history`.
    pub fn tidy(&self, history: &History, since: i64) -> Result<(), Failure> {
        let _counted = self.on_the_way.count();
        history.tidy(since)
    }

    /// Whether something that was deleted may still be in the history.
    pub fn is_deleting(&self) -> bool {
        self.on_the_way.is_any()
    }
}

fn read_all(history: &History, since: i64) -> Result<Vec<Read>, Failure> {
    let clips = history.list(since)?;
    let mut images = history.list_images(since)?;
    let mut places = history.list_places(since)?;
    let read = clips.into_iter().filter_map(|(id, clip)| {
        let what = match clip.kind {
            Kind::Text => What::Text,
            // It has none when it was deleted meanwhile.
            Kind::Image => What::Images(images.remove(&id)?),
            Kind::Files => What::Files(places.remove(&id)?),
        };
        Some(Read { id, clip, what })
    });
    Ok(read.collect())
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::super::convert::Converted;
    use super::super::history::key::testing::Memory;
    use super::super::history::{Clip, Digest};
    use super::super::image::testing::image;
    use super::super::message::Content;
    use super::super::read;
    use super::super::shown::{Answer, RowOf};
    use super::*;
    use crate::icon::Appearance;
    use crate::testing::Folder;

    const NOW: i64 = 1_797_000_000_000;

    /// Nothing is too old for the history.
    const SINCE: i64 = 0;

    const ROUND: u64 = 1;

    fn history(folder: &Folder) -> Arc<History> {
        Arc::new(History::open(folder.path(), &Memory::default(), SINCE).unwrap())
    }

    fn clip(kind: Kind, text: &str, at: i64) -> Clip {
        Clip {
            kind,
            copied_at: at,
            source_app: None,
            text: text.to_owned(),
        }
    }

    fn copy(history: &History, text: &str, at: i64) -> i64 {
        let contents = [Content {
            item: 0,
            form: read::TEXT.to_owned(),
            data: text.as_bytes().to_owned(),
        }];
        let digest = Digest::of(Kind::Text, &contents);
        history
            .keep(&clip(Kind::Text, text, at), &contents, digest, true)
            .unwrap()
    }

    /// The page shows the history, and has got its first answer.
    fn shows(view: &View) -> Answer {
        view.shown.open(ROUND, Appearance::Light);
        view.read(SINCE);
        view.shown.first(ROUND)
    }

    fn lines(answer: Answer) -> Vec<String> {
        let Answer::Read { clips, .. } = answer else {
            panic!("it was read: {answer:?}");
        };
        let line = |shows| match shows {
            RowOf::Text { line } => line,
            other => panic!("it is a text: {other:?}"),
        };
        clips.into_iter().map(|row| line(row.shows)).collect()
    }

    #[test]
    fn a_page_that_came_before_the_history_was_open_gets_it_once_it_is() {
        let folder = Folder::new();
        let history = history(&folder);
        copy(&history, "one", NOW);
        let view = View::default();
        assert_eq!(shows(&view), Answer::Reading);

        assert!(view.opened(history, SINCE));

        assert_eq!(lines(view.shown.search("")), ["one"]);
    }

    #[test]
    fn a_history_that_cannot_be_opened_is_said_to_the_page() {
        let view = View::default();
        assert_eq!(shows(&view), Answer::Reading);

        assert!(view.broke(SINCE));

        assert_eq!(view.shown.search(""), Answer::Failed);
        assert_eq!(shows(&view), Answer::Failed);
        assert!(view.delete(1).is_err());
    }

    #[test]
    fn a_history_that_is_damaged_while_it_is_shown_is_said_to_the_page() {
        let folder = Folder::new();
        let history = history(&folder);
        copy(&history, "one", NOW);
        let view = View::default();
        view.opened(history, SINCE);
        assert_eq!(lines(shows(&view)), ["one"]);

        let path = folder.join("history.db");
        let size = std::fs::metadata(&path).unwrap().len();
        std::fs::write(&path, vec![b'x'; usize::try_from(size).unwrap()]).unwrap();

        assert!(view.read(SINCE));
        assert_eq!(view.shown.search(""), Answer::Failed);
    }

    #[test]
    fn what_is_copied_while_the_page_searches_is_found_if_it_has_the_words() {
        let folder = Folder::new();
        let history = history(&folder);
        copy(&history, "red apple", NOW);
        let view = View::default();
        view.opened(Arc::clone(&history), SINCE);
        shows(&view);

        copy(&history, "green apple", NOW + 1);
        assert!(view.read(SINCE));
        copy(&history, "banana", NOW + 2);
        assert!(view.read(SINCE));

        assert_eq!(
            lines(view.shown.search("apple")),
            ["green apple", "red apple"]
        );
    }

    #[test]
    fn what_is_copied_again_moves_to_the_top() {
        let folder = Folder::new();
        let history = history(&folder);
        let view = View::default();
        view.opened(Arc::clone(&history), SINCE);
        copy(&history, "one", NOW);
        copy(&history, "two", NOW + 1);
        shows(&view);

        copy(&history, "one", NOW + 2);
        assert!(view.read(SINCE));

        assert_eq!(lines(view.shown.search("")), ["one", "two"]);
    }

    #[test]
    fn nothing_is_read_while_the_page_shows_something_else() {
        let folder = Folder::new();
        let history = history(&folder);
        copy(&history, "one", NOW);
        let view = View::default();

        assert!(!view.opened(history, SINCE));
        shows(&view);
        view.shown.close();

        assert!(!view.read(SINCE));
        assert_eq!(view.shown.search(""), Answer::Reading);
    }

    #[test]
    fn an_image_has_its_picture_once_it_is_made() {
        let folder = Folder::new();
        let history = history(&folder);
        let view = View::default();
        view.opened(Arc::clone(&history), SINCE);
        shows(&view);
        let images = vec![image("public.png", 3, 2, "a cat")];
        let id = history
            .keep_images(&clip(Kind::Image, "", NOW), images)
            .unwrap();
        assert!(view.read(SINCE));

        let small = Converted {
            small: b"small".to_vec(),
            png: None,
        };
        let waiting = history.unconverted().unwrap()[0];
        assert_eq!(history.converted(waiting, small).unwrap(), Some(id));
        assert!(view.converted(id));

        let Answer::Read { clips, .. } = view.shown.search("") else {
            panic!("it was read");
        };
        let RowOf::Images { picture, .. } = &clips[0].shows else {
            panic!("it is an image");
        };
        assert!(picture.address.is_some());
    }

    #[test]
    fn says_that_it_deletes_until_it_is_done_also_when_that_fails() {
        let folder = Folder::new();
        let history = history(&folder);
        let id = copy(&history, "one", NOW);
        let view = View::default();
        for opened in [true, false] {
            assert!(!view.is_deleting());
            std::thread::scope(|scope| {
                let reading = lock(&view.one_at_a_time);
                let deleting = scope.spawn(|| view.delete(id));
                while !view.is_deleting() {
                    std::thread::yield_now();
                }
                drop(reading);
                assert_eq!(deleting.join().unwrap().is_ok(), !opened);
            });
            assert!(!view.is_deleting());
            view.opened(Arc::clone(&history), SINCE);
        }
        assert!(history.list(SINCE).unwrap().is_empty());
    }

    /// What was read before a deletion would bring it back.
    #[test]
    fn what_is_deleted_while_the_history_is_read_does_not_come_back() {
        let folder = Folder::new();
        let history = history(&folder);
        // So many that reading them takes longer than deleting one.
        let ids: Vec<i64> = (0..500)
            .map(|nth| copy(&history, &format!("{nth}"), NOW))
            .collect();
        let view = View::default();
        view.opened(Arc::clone(&history), SINCE);
        shows(&view);

        for id in ids.into_iter().take(20) {
            std::thread::scope(|scope| {
                scope.spawn(|| view.read(SINCE));
                scope.spawn(|| view.delete(id).unwrap());
            });
            assert!(view.shown.whole(id, "", None).is_none());
        }
    }

    const DAY: i64 = 24 * 60 * 60 * 1000;

    /// One clip of today, two of the days before, and one that the history kept
    /// for 30 days does not show any more.
    fn with_old_ones(folder: &Folder) -> (View, Arc<History>) {
        let history = history(folder);
        copy(&history, "today", NOW);
        copy(&history, "two days ago", NOW - 2 * DAY);
        history
            .keep_images(
                &clip(Kind::Image, "", NOW - 3 * DAY),
                vec![image("public.png", 3, 2, "a cat")],
            )
            .unwrap();
        copy(&history, "too old", NOW - 40 * DAY);
        let view = View::default();
        view.opened(Arc::clone(&history), SINCE);
        (view, history)
    }

    fn how_many(history: &History) -> usize {
        history.list(SINCE).unwrap().len()
    }

    #[test]
    fn says_how_many_clips_a_shorter_period_would_delete_and_changes_nothing() {
        let folder = Folder::new();
        let (view, history) = with_old_ones(&folder);

        let going = view.change_since(NOW - 30 * DAY, NOW - DAY, false, || {
            panic!("nothing is chosen yet")
        });

        assert_eq!(going, Ok(2));
        assert_eq!(how_many(&history), 4);
    }

    #[test]
    fn a_shorter_period_deletes_what_is_too_old_for_it_once_it_may() {
        let folder = Folder::new();
        let (view, history) = with_old_ones(&folder);
        let images = || std::fs::read_dir(folder.join("images")).unwrap().count();
        assert_eq!(images(), 1);
        shows(&view);
        // While the user was asked.
        copy(&history, "two days ago", NOW);
        let mut is_written = false;

        let going = view.change_since(NOW - 30 * DAY, NOW - DAY, true, || {
            is_written = true;
            Ok(())
        });

        assert_eq!(going, Ok(0));
        assert!(is_written);
        assert_eq!(images(), 0);
        assert!(view.read(NOW - DAY));
        assert_eq!(lines(view.shown.search("")), ["two days ago", "today"]);
    }

    #[test]
    fn a_period_that_deletes_nothing_the_user_can_see_is_changed_at_once() {
        // To 7 days, and to 90.
        for days in [7, 90] {
            let folder = Folder::new();
            let (view, history) = with_old_ones(&folder);
            let mut is_written = false;

            let going = view.change_since(NOW - 30 * DAY, NOW - days * DAY, false, || {
                is_written = true;
                Ok(())
            });

            assert_eq!(going, Ok(0));
            assert!(is_written);
            // The one that was hidden already does not come back.
            assert_eq!(how_many(&history), 3, "{days}");
        }
    }

    #[test]
    fn the_period_stays_when_what_is_too_old_cannot_be_deleted() {
        let folder = Folder::new();
        let (view, history) = with_old_ones(&folder);
        history
            .connection()
            .execute_batch("PRAGMA query_only = ON")
            .unwrap();
        let change = |view: &View| {
            view.change_since(NOW - 30 * DAY, NOW - DAY, true, || {
                panic!("it stays as it was")
            })
        };

        assert!(change(&view).is_err());
        assert!(change(&View::default()).is_err());
        assert!(!view.is_deleting());
    }

    #[test]
    fn tidying_deletes_what_is_too_old() {
        let folder = Folder::new();
        let (view, history) = with_old_ones(&folder);

        view.tidy(&history, NOW - DAY).unwrap();

        assert_eq!(how_many(&history), 1);
        assert!(!view.is_deleting());
    }

    #[test]
    fn nothing_is_left_once_everything_is_deleted() {
        let folder = Folder::new();
        let history = history(&folder);
        copy(&history, "one", NOW);
        let view = View::default();
        view.opened(Arc::clone(&history), SINCE);
        shows(&view);

        view.delete_all().unwrap();

        assert!(lines(view.shown.search("")).is_empty());
        assert!(history.list(SINCE).unwrap().is_empty());
    }
}
