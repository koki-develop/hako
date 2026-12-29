//! Keeping what was copied: what is there already is not kept twice, and what
//! did not come whole gives way to what did.

use rusqlite::{Connection, OptionalExtension, params};

use super::digest::is_seen;
use super::{Clip, Digest, History, begin, contents_of};
use crate::features::clipboard::message::Content;
use crate::support::store::Failure;

impl History {
    /// Keeps what was copied, with every format it was copied in, and gives
    /// its number. `whole` says whether these are all the formats there were.
    ///
    /// What is there already is not kept twice: it only moves to the time it
    /// was copied again, and stays with the app it was first copied from. A
    /// clip that did not come whole gives way to one that did and has all that
    /// is in it.
    pub fn keep(
        &self,
        clip: &Clip,
        contents: &[Content],
        digest: Digest,
        whole: bool,
    ) -> Result<i64, Failure> {
        let mut connection = self.store.connection();
        let transaction = begin(&mut connection)?;
        let same = same_as(&transaction, digest)?;
        let parts = if whole {
            parts_of(&transaction, clip, contents)?
        } else {
            Vec::new()
        };
        let id = match same.or_else(|| parts.first().map(|part| (*part, false))) {
            // Even with the same digest: what does not count in it can be missing.
            Some((id, false)) if whole => {
                self.replace(&transaction, id, clip, contents, digest)?;
                id
            }
            Some((id, _)) => {
                move_to(&transaction, id, clip.copied_at)?;
                id
            }
            None => {
                let id = add_clip(&transaction, clip, digest, whole)?;
                add_contents(&transaction, id, contents)?;
                id
            }
        };
        for part in parts.into_iter().filter(|part| *part != id) {
            transaction.execute("DELETE FROM clips WHERE id = ?1", [part])?;
            self.mark_left_over();
        }
        transaction.commit()?;
        Ok(id)
    }

    /// Keeps the places and the bookmarks of files that were copied at once, and
    /// gives the number of the clip. For files that are there already, these take
    /// the place of the ones from before: macOS finds a file best by its newest
    /// bookmark.
    pub fn keep_files(
        &self,
        clip: &Clip,
        contents: &[Content],
        digest: Digest,
    ) -> Result<i64, Failure> {
        let mut connection = self.store.connection();
        let transaction = begin(&mut connection)?;
        let id = if let Some((id, _)) = same_as(&transaction, digest)? {
            self.replace(&transaction, id, clip, contents, digest)?;
            id
        } else {
            let id = add_clip(&transaction, clip, digest, true)?;
            add_contents(&transaction, id, contents)?;
            id
        };
        transaction.commit()?;
        Ok(id)
    }

    /// Has a clip hold all that was copied now, and no more what it held.
    fn replace(
        &self,
        connection: &Connection,
        id: i64,
        clip: &Clip,
        contents: &[Content],
        digest: Digest,
    ) -> rusqlite::Result<()> {
        connection.execute(
            "UPDATE clips SET copied_at = ?2, whole = 1, digest = ?3, text = ?4
            WHERE id = ?1",
            params![id, clip.copied_at, digest.0, clip.text],
        )?;
        connection.execute("DELETE FROM clip_contents WHERE clip = ?1", [id])?;
        self.mark_left_over();
        add_contents(connection, id, contents)
    }

    /// Moves a clip to `now`, as Hako pasted it. One that was deleted meanwhile
    /// does not come back.
    pub fn used(&self, id: i64, now: i64) -> Result<(), Failure> {
        Ok(move_to(&self.store.connection(), id, now)?)
    }
}

/// The clip with the digest, and whether it came whole.
///
/// A change asks this first: once a damaged file was read anywhere, SQLite tells
/// whoever begins with writing to it that it is read-only, and not that it is
/// damaged.
pub(super) fn same_as(
    connection: &Connection,
    digest: Digest,
) -> rusqlite::Result<Option<(i64, bool)>> {
    connection
        .query_row(
            "SELECT id, whole FROM clips WHERE digest = ?1",
            [digest.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
}

/// Moves a clip to the time it was copied or used again.
pub(super) fn move_to(connection: &Connection, id: i64, time: i64) -> rusqlite::Result<()> {
    connection.execute("UPDATE clips SET copied_at = ?2 WHERE id = ?1", [id, time])?;
    Ok(())
}

pub(super) fn add_clip(
    connection: &Connection,
    clip: &Clip,
    digest: Digest,
    whole: bool,
) -> rusqlite::Result<i64> {
    connection.execute(
        "INSERT INTO clips (kind, copied_at, source_app, whole, digest, text)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            clip.kind.name(),
            clip.copied_at,
            clip.source_app,
            whole,
            digest.0,
            clip.text
        ],
    )?;
    Ok(connection.last_insert_rowid())
}

fn add_contents(connection: &Connection, id: i64, contents: &[Content]) -> rusqlite::Result<()> {
    let mut insert = connection
        .prepare("INSERT INTO clip_contents (clip, item, type, data) VALUES (?1, ?2, ?3, ?4)")?;
    for content in contents {
        insert.execute(params![id, content.item, content.form, content.data])?;
    }
    Ok(())
}

/// The clips that did not come whole, and have nothing to see that is not in
/// `contents`, oldest first.
fn parts_of(
    connection: &Connection,
    clip: &Clip,
    contents: &[Content],
) -> rusqlite::Result<Vec<i64>> {
    // Their text rules most out before all they were copied in is read.
    let ids: Vec<i64> = connection
        .prepare(
            "SELECT id FROM clips WHERE whole = 0 AND kind = ?1 AND instr(?2, text) > 0
            ORDER BY id",
        )?
        .query_map(params![clip.kind.name(), clip.text], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut parts = Vec::new();
    for id in ids {
        if contents_of(connection, id)?
            .iter()
            .filter(is_seen)
            .all(|content| contents.contains(content))
        {
            parts.push(id);
        }
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::super::key::testing::Memory;
    use super::super::testing::{
        NOW, SINCE, add, holds, html, keep, plain, text, texts, try_to_keep,
    };
    use super::super::{FILE_NAME, Kind};
    use super::*;
    use crate::features::clipboard::message::testing::content;
    use crate::features::clipboard::read;
    use crate::testing::Folder;

    #[test]
    fn keeps_every_format_of_a_text_and_every_file_copied_at_once() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let styled = vec![
            content(0, "public.rtf", b"{\\rtf1 \\b Hako}"),
            content(0, "public.html", b"<b>Hako</b>"),
            content(0, "public.utf8-plain-text", b"Hako"),
        ];
        let files = vec![
            content(0, "public.file-url", b"file:///a"),
            content(1, "public.file-url", b"file:///b"),
            content(2, "public.file-url", b"file:///c"),
        ];

        let styled_id = keep(&history, &text(NOW, "Hako").0, &styled);
        let files_clip = Clip {
            kind: Kind::Files,
            source_app: None,
            ..text(NOW, "a b c").0
        };
        let files_id = keep(&history, &files_clip, &files);

        assert_eq!(history.contents(styled_id).unwrap(), styled);
        assert_eq!(history.contents(files_id).unwrap(), files);
        assert_eq!(history.list(SINCE).unwrap()[0].1, files_clip);
    }

    fn copied(contents: Vec<Content>, copied_at: i64) -> (Clip, Vec<Content>) {
        (text(copied_at, "Hako").0, contents)
    }

    #[test]
    fn what_is_copied_again_moves_to_the_top_and_keeps_where_it_is_from() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let (first, contents) = copied(vec![plain(), html("<b>Hako</b>")], NOW - 2);
        let id = keep(&history, &first, &contents);
        add(&history, NOW - 1, "another");

        let again = Clip {
            source_app: Some("com.apple.Safari".to_owned()),
            copied_at: NOW,
            ..first.clone()
        };
        assert_eq!(keep(&history, &again, &contents), id);

        assert_eq!(texts(&history, SINCE), ["Hako", "another"]);
        let moved = Clip {
            copied_at: NOW,
            ..first
        };
        assert_eq!(history.list(SINCE).unwrap()[0], (id, moved));
        assert_eq!(history.contents(id).unwrap(), contents);
    }

    #[test]
    fn the_same_text_with_other_styles_is_another_clip() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        for contents in [
            vec![plain()],
            vec![plain(), html("<a href='/a'>Hako</a>")],
            vec![plain(), html("<a href='/b'>Hako</a>")],
        ] {
            keep(&history, &text(NOW, "Hako").0, &contents);
        }

        assert_eq!(texts(&history, SINCE), ["Hako", "Hako", "Hako"]);
    }

    #[test]
    fn a_whole_clip_takes_the_place_of_the_part_of_it_that_came_before() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let keep = |contents: &[Content], copied_at, whole| {
            let digest = Digest::of(Kind::Text, contents);
            let clip = text(copied_at, "Hako").0;
            history.keep(&clip, contents, digest, whole).unwrap()
        };
        let whole = [plain(), html("<b>Hako</b>")];
        // It has styles the whole one does not.
        let other = keep(&[plain(), html("<i>Hako</i>")], NOW - 3, false);
        let part = keep(&[plain()], NOW - 2, false);

        assert_eq!(keep(&whole, NOW - 1, true), part);

        assert_eq!(history.contents(part).unwrap(), whole);
        let ids = |history: &History| -> Vec<i64> {
            let list = history.list(SINCE).unwrap();
            list.into_iter().map(|(id, _)| id).collect()
        };
        assert_eq!(ids(&history), [part, other]);
        // A whole one gives way to nothing.
        let more = keep(
            &[
                plain(),
                html("<b>Hako</b>"),
                content(0, "public.rtf", b"{}"),
            ],
            NOW,
            true,
        );
        assert_eq!(ids(&history), [more, part, other]);
    }

    #[test]
    fn a_whole_clip_takes_the_place_of_every_part_of_it() {
        let whole = [plain(), html("<b>Hako</b>")];
        let rtf = content(0, "public.rtf", b"{}");
        let more = [plain(), rtf.clone(), html("<b>Hako</b>")];
        // Each time what was copied, and whether it came whole. Nothing but the
        // last is left.
        for copies in [
            vec![(&whole[..1], false), (&more[..2], false), (&more[..], true)],
            // The part came twice.
            vec![
                (&whole[..1], false),
                (&whole[..1], false),
                (&whole[..], true),
            ],
            // The whole one was there before.
            vec![(&whole[..], true), (&whole[..1], false), (&whole[..], true)],
        ] {
            let folder = Folder::new();
            let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
            for (time, (contents, whole)) in (NOW - 9..).zip(&copies) {
                let clip = Clip {
                    source_app: Some(format!("app {}", time - (NOW - 9))),
                    ..text(time, "Hako").0
                };
                let digest = Digest::of(Kind::Text, *contents);
                history.keep(&clip, contents, digest, *whole).unwrap();
            }

            let list = history.list(SINCE).unwrap();
            assert_eq!(list.len(), 1, "{copies:?}");
            assert_eq!(list[0].1.source_app.as_deref(), Some("app 0"));
            assert_eq!(
                history.contents(list[0].0).unwrap(),
                copies.last().unwrap().0
            );
        }
    }

    #[test]
    fn nothing_is_left_of_a_part_that_came_after_the_whole_clip() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let history = History::try_open(&path, None, SINCE).unwrap();
        let clip = text(NOW, "Hako").0;
        let whole = [plain(), html("<b>Hako</b>")];
        keep(&history, &clip, &whole);
        history.tidy(SINCE).unwrap();
        let part = Clip {
            source_app: Some("the app of the part".to_owned()),
            ..text(NOW, "Hako").0
        };
        let digest = Digest::of(Kind::Text, &whole[..1]);
        history.keep(&part, &whole[..1], digest, false).unwrap();
        assert!(holds(&path, "the app of the part"));

        keep(&history, &clip, &whole);
        history.tidy(SINCE).unwrap();

        assert!(!holds(&path, "the app of the part"));
    }

    /// Some web apps copy something else for themselves each time.
    #[test]
    fn what_a_web_app_copies_for_itself_does_not_keep_a_part() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let own = |data: &str| content(0, read::OF_WEB_APPS[0], data.as_bytes());
        let clip = text(NOW, "Hako").0;
        let part = [plain(), own("1")];
        let digest = Digest::of(Kind::Text, &part);
        history.keep(&clip, &part, digest, false).unwrap();

        keep(&history, &clip, &[plain(), html("<b>Hako</b>"), own("2")]);

        assert_eq!(texts(&history, SINCE), ["Hako"]);
    }

    #[test]
    fn a_whole_clip_of_two_items_takes_the_place_of_the_first_alone() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let second = content(1, "public.utf8-plain-text", b"two");
        let part = [plain()];
        let digest = Digest::of(Kind::Text, &part);
        history
            .keep(&text(NOW, "Hako").0, &part, digest, false)
            .unwrap();

        keep(&history, &text(NOW, "Hako\ntwo").0, &[plain(), second]);

        assert_eq!(texts(&history, SINCE), ["Hako\ntwo"]);
    }

    #[test]
    fn the_same_clip_read_in_another_order_is_the_same() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let clip = text(NOW, "Hako").0;

        let id = keep(&history, &clip, &[plain(), html("<b>Hako</b>")]);

        let again = keep(&history, &clip, &[html("<b>Hako</b>"), plain()]);
        assert_eq!(again, id);
    }

    /// What does not count for being the same is of the whole one too.
    #[test]
    fn a_whole_clip_brings_all_of_its_own_and_leaves_nothing_of_the_part() {
        let folder = Folder::new();
        let path = folder.join(FILE_NAME);
        let history = History::try_open(&path, None, SINCE).unwrap();
        let clip = text(NOW, "Hako").0;
        let digest = Digest::of(Kind::Text, &[plain()]);
        let with = |own: &str| [plain(), content(0, "of a web app", own.as_bytes())];
        let id = history
            .keep(&clip, &with("the old blocks"), digest, false)
            .unwrap();

        history
            .keep(&clip, &with("the new blocks"), digest, true)
            .unwrap();
        history.tidy(SINCE).unwrap();

        assert_eq!(history.contents(id).unwrap(), with("the new blocks"));
        assert!(holds(&path, "the new blocks"));
        assert!(!holds(&path, "the old blocks"));
    }

    #[test]
    fn a_clip_that_comes_whole_the_second_time_is_whole() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let (clip, contents) = copied(vec![plain()], NOW);
        let digest = Digest::of(Kind::Text, &contents);
        let id = history.keep(&clip, &contents, digest, false).unwrap();
        history.keep(&clip, &contents, digest, true).unwrap();
        history.keep(&clip, &contents, digest, false).unwrap();

        let (styled, contents) = copied(vec![plain(), html("<b>Hako</b>")], NOW);

        assert_ne!(keep(&history, &styled, &contents), id);
    }

    #[test]
    fn a_clip_pasted_from_the_history_moves_to_the_top_unless_it_was_deleted() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        let pasted = add(&history, NOW - 3, "pasted");
        add(&history, NOW - 2, "another");
        let deleted = add(&history, NOW - 1, "deleted");
        history.delete(deleted).unwrap();

        history.used(pasted, NOW).unwrap();
        history.used(deleted, NOW).unwrap();

        assert_eq!(texts(&history, SINCE), ["pasted", "another"]);
    }

    #[test]
    fn keeps_a_clip_with_all_its_contents_or_not_at_all() {
        let folder = Folder::new();
        let history = History::open(folder.path(), &Memory::default(), SINCE).unwrap();
        history
            .store
            .connection()
            .execute_batch(
                "CREATE TRIGGER fails BEFORE INSERT ON clip_contents WHEN new.item = 1
                BEGIN SELECT RAISE(ABORT, 'stopped'); END",
            )
            .unwrap();
        let (clip, mut contents) = text(NOW, "two");
        contents.push(content(1, "public.utf8-plain-text", b"two"));

        assert!(try_to_keep(&history, &clip, &contents).is_err());

        assert!(history.list(SINCE).unwrap().is_empty());
        let left: i64 = history
            .store
            .connection()
            .query_row("SELECT count(*) FROM clip_contents", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }
}
