//! What the page is shown of the history: read when its screen is turned to,
//! searched while it shows, and let go of when it is turned away from, as
//! passwords are in it. No Tauri types.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::history::Clip;
use super::search::{Mark, Words, fold};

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

/// One thing that was copied, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: i64,
    pub line: String,
    pub copied_at: i64,
}

/// The whole of what was copied, with where the words searched for are in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whole {
    pub text: String,
    pub marks: Vec<Mark>,
    pub source_app: Option<String>,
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
        clips: Clips,
        /// Whether the page shows without the history, as it took long to read.
        late: bool,
    },
}

enum Clips {
    Reading,
    Failed,
    Read(Vec<Arc<Entry>>),
}

struct Entry {
    id: i64,
    clip: Clip,
    /// The text to search in, made the first time it is.
    folded: OnceLock<String>,
}

impl Entry {
    fn folded(&self) -> &str {
        self.folded.get_or_init(|| fold(&self.clip.text))
    }
}

impl Shown {
    /// The page turns to the history, as the turn `round`. What it shows is to
    /// be read then, and given to [`put`](Shown::put).
    pub fn open(&self, round: u64) {
        *self.now() = Now::Open {
            round,
            clips: Clips::Reading,
            late: false,
        };
    }

    /// The page turns away: nothing of the history stays in memory.
    pub fn close(&self) {
        *self.now() = Now::Closed;
        self.changed.notify_all();
    }

    pub fn is_open(&self) -> bool {
        matches!(*self.now(), Now::Open { .. })
    }

    /// Takes what was read of the history for the turn `round`, None when it
    /// could not be read, unless the page turned away meanwhile. Gives whether
    /// the page shows without it already.
    pub fn put(&self, round: u64, read: Option<Vec<(i64, Clip)>>) -> bool {
        let shows_already = match &mut *self.now() {
            Now::Open {
                round: at,
                clips,
                late,
            } if *at == round => {
                *clips = read.map_or(Clips::Failed, |read| {
                    let entry = |(id, clip)| {
                        Arc::new(Entry {
                            id,
                            clip,
                            folded: OnceLock::new(),
                        })
                    };
                    Clips::Read(read.into_iter().map(entry).collect())
                });
                *late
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
        let mut now = self.now();
        while let Now::Open {
            round: at,
            clips: Clips::Reading,
            late,
        } = &mut *now
            && *at == round
        {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                *late = true;
                return Answer::Reading;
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
        let entries = match &*self.now() {
            Now::Open {
                clips: Clips::Read(entries),
                ..
            } => entries.clone(),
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
            .map(|entry| {
                let folded = if words.is_empty() { "" } else { entry.folded() };
                Row {
                    id: entry.id,
                    line: words.line(&entry.clip.text, folded),
                    copied_at: entry.clip.copied_at,
                }
            })
            .collect();
        Answer::Read {
            clips,
            total: entries.len(),
        }
    }

    /// The whole of what was copied, or None when it is not there any more.
    pub fn whole(&self, id: i64, query: &str) -> Option<Whole> {
        let entry = match &*self.now() {
            Now::Open {
                clips: Clips::Read(entries),
                ..
            } => entries.iter().find(|entry| entry.id == id).cloned()?,
            _ => return None,
        };
        Some(Whole {
            marks: Words::new(query).marks(&entry.clip.text),
            text: entry.clip.text.clone(),
            source_app: entry.clip.source_app.clone(),
        })
    }

    /// What was copied was deleted from the history.
    pub fn deleted(&self, id: i64) {
        self.keep(|entry| entry.id != id);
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

    const NOW: i64 = 1_797_000_000_000;

    fn copied(texts: &[&str]) -> Option<Vec<(i64, Clip)>> {
        let clip = |(text, id): (&&str, i64)| {
            let clip = Clip {
                kind: Kind::Text,
                copied_at: NOW - id,
                source_app: Some("com.apple.TextEdit".to_owned()),
                text: (*text).to_owned(),
            };
            (id, clip)
        };
        Some(texts.iter().zip(1..).map(clip).collect())
    }

    fn open(texts: &[&str]) -> Shown {
        let shown = Shown::default();
        shown.open(1);
        assert!(!shown.put(1, copied(texts)));
        shown
    }

    fn lines(answer: Answer) -> Vec<String> {
        match answer {
            Answer::Read { clips, .. } => clips.into_iter().map(|row| row.line).collect(),
            answer => panic!("not read: {answer:?}"),
        }
    }

    fn total(answer: Answer) -> usize {
        match answer {
            Answer::Read { total, .. } => total,
            answer => panic!("not read: {answer:?}"),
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
                        line: "third".to_owned(),
                        copied_at: NOW - 1
                    },
                    Row {
                        id: 2,
                        line: "second".to_owned(),
                        copied_at: NOW - 2
                    },
                    Row {
                        id: 3,
                        line: "first".to_owned(),
                        copied_at: NOW - 3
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
            shown.whole(1, "めも"),
            Some(Whole {
                text: "一つ目\nメモ".to_owned(),
                marks: vec![Mark { start: 4, end: 6 }],
                source_app: Some("com.apple.TextEdit".to_owned()),
            })
        );
        assert_eq!(shown.whole(2, ""), None);
    }

    #[test]
    fn no_longer_finds_what_was_deleted() {
        let shown = open(&["one", "two", "three"]);

        shown.deleted(2);
        assert_eq!(lines(shown.search("")), ["one", "three"]);
        assert!(lines(shown.search("two")).is_empty());
        assert_eq!(shown.whole(2, ""), None);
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
        assert_eq!(shown.whole(1, ""), None);
    }

    #[test]
    fn drops_what_is_read_after_the_page_turned_away_or_turned_again() {
        let shown = Shown::default();
        shown.open(1);
        shown.close();
        assert!(!shown.put(1, copied(&["old"])));
        assert_eq!(shown.search(""), Answer::Reading);

        shown.open(3);
        assert!(!shown.put(1, copied(&["old"])));
        assert_eq!(shown.search(""), Answer::Reading);
        assert!(!shown.put(3, copied(&["new"])));
        assert_eq!(lines(shown.first(3)), ["new"]);
    }

    #[test]
    fn waits_for_the_history_to_be_read() {
        let shown = Shown::default();
        shown.open(1);

        std::thread::scope(|scope| {
            let first = scope.spawn(|| shown.first(1));
            std::thread::sleep(Duration::from_millis(20));
            assert!(!shown.put(1, copied(&["one"])));
            assert_eq!(lines(first.join().unwrap()), ["one"]);
        });
    }

    #[test]
    fn does_not_wait_long_for_the_history() {
        let shown = Shown::default();
        shown.open(1);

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
        shown.open(1);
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
        shown.open(1);

        std::thread::scope(|scope| {
            let started = Instant::now();
            let first = scope.spawn(|| shown.first(1));
            std::thread::sleep(Duration::from_millis(20));
            shown.close();
            first.join().unwrap();
            assert!(started.elapsed() < WAIT);
        });
    }
}
