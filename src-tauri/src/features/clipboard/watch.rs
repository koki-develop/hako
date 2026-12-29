//! Which copies are read, and which app each was made in. Pure, no Tauri types.
//!
//! macOS tells nobody that something was copied, so Hako looks at the count of
//! the clipboard every now and then. The app a copy was made in is the one in
//! front, and it may be behind another by then: Hako looks when an app comes to
//! the front as well, and takes the one that was there before.

/// What macOS lets Hako do with what other apps copied.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Access {
    AlwaysAllowed,
    /// The first time Hako reads, macOS asks the user, and only from then on
    /// System Settings lists it.
    NotAskedYet,
    /// Reading asks the user each time.
    Asks,
    Denied,
    /// macOS before 15.4 lets every app read, and has nothing to ask it.
    NoSetting,
}

impl Access {
    /// The process that reads would not make macOS ask, even where Hako itself
    /// would, so what macOS says of Hako decides.
    pub fn lets_read(self) -> bool {
        matches!(self, Access::AlwaysAllowed | Access::NoSetting)
    }
}

/// A copy to read.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The count the clipboard has since it was made.
    pub count: i64,
    /// The identifier of the app it was made in.
    pub source: Option<String>,
}

pub struct Watch {
    /// The count at the last look, or after Hako put something there itself.
    seen: i64,
    in_front: Option<String>,
}

impl Watch {
    /// What is on the clipboard already is not read: it may be something the
    /// user removed from the history before Hako started again.
    pub fn new(count: i64, in_front: Option<String>) -> Watch {
        Watch {
            seen: count,
            in_front,
        }
    }

    /// The copy made since the last look, if there is one and `is_kept` says that
    /// what is copied now is kept. It is asked only when there is one.
    pub fn look(&mut self, count: i64, is_kept: impl FnOnce() -> bool) -> Option<Found> {
        if count == self.seen {
            return None;
        }
        self.seen = count;
        is_kept().then(|| Found {
            count,
            source: self.in_front.clone(),
        })
    }

    /// The same once another app came to the front: a copy not seen until then
    /// was made in the one before.
    pub fn came_to_front(
        &mut self,
        app: Option<String>,
        count: i64,
        is_kept: impl FnOnce() -> bool,
    ) -> Option<Found> {
        let found = self.look(count, is_kept);
        self.in_front = app;
        found
    }

    /// Hako put something on the clipboard itself, which left it at `count`.
    pub fn put(&mut self, count: i64) {
        self.seen = count;
    }

    /// The count at the last look, or after Hako put something there itself.
    pub fn seen(&self) -> i64 {
        self.seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALLOWED: fn() -> bool = || true;

    fn watch() -> Watch {
        Watch::new(1, Some("Safari".to_owned()))
    }

    fn slack() -> Option<String> {
        Some("Slack".to_owned())
    }

    fn found(count: i64, source: &str) -> Option<Found> {
        Some(Found {
            count,
            source: Some(source.to_owned()),
        })
    }

    #[test]
    fn a_copy_is_read_once_however_often_it_is_seen() {
        let mut watch = watch();
        assert_eq!(watch.look(2, ALLOWED), found(2, "Safari"));
        assert_eq!(watch.look(2, ALLOWED), None);
        assert_eq!(watch.came_to_front(slack(), 2, ALLOWED), None);
        assert_eq!(watch.look(2, ALLOWED), None);
    }

    #[test]
    fn what_was_there_at_the_start_is_not_read() {
        assert_eq!(watch().look(1, ALLOWED), None);
    }

    #[test]
    fn a_copy_belongs_to_the_app_in_front_before_the_one_that_comes() {
        let mut watch = watch();
        assert_eq!(watch.came_to_front(slack(), 2, ALLOWED), found(2, "Safari"));
        assert_eq!(watch.look(3, ALLOWED), found(3, "Slack"));
    }

    #[test]
    fn what_hako_put_there_is_not_read_and_the_next_copy_is() {
        let mut watch = watch();
        watch.put(2);
        assert_eq!(watch.look(2, ALLOWED), None);
        watch.put(3);
        // Another app copied right after, before Hako looked.
        assert_eq!(watch.look(4, ALLOWED), found(4, "Safari"));
    }

    #[test]
    fn hako_reads_only_what_macos_always_allows_it() {
        for (access, read) in [
            (Access::AlwaysAllowed, true),
            (Access::NoSetting, true),
            (Access::NotAskedYet, false),
            (Access::Asks, false),
            (Access::Denied, false),
        ] {
            assert_eq!(access.lets_read(), read, "{access:?}");
        }
    }

    #[test]
    fn a_copy_that_was_not_allowed_is_not_read_once_it_is() {
        let mut watch = watch();
        assert_eq!(watch.look(2, || false), None);
        assert_eq!(watch.look(2, ALLOWED), None);
        assert_eq!(watch.look(3, ALLOWED), found(3, "Safari"));
    }
}
