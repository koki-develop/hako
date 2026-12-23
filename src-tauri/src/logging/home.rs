//! Leaving the name of the user out of the record. The home folder is named after
//! the user, and most of the paths recorded are in it. Pure, no Tauri types.

use log::{Log, Metadata, Record};

/// A record that is kept by another, with the home folder written as `~`.
pub struct WithoutHome {
    pub home: String,
    pub kept_by: Box<dyn Log>,
}

impl Log for WithoutHome {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.kept_by.enabled(metadata)
    }

    fn log(&self, record: &Record) {
        let message = without_home(&record.args().to_string(), &self.home);
        self.kept_by
            .log(&record.to_builder().args(format_args!("{message}")).build());
    }

    fn flush(&self) {
        self.kept_by.flush();
    }
}

/// `text` with the folder `home` written as `~`, wherever it is a folder of its
/// own and not the start of a longer name: `/Users/a` is not in `/Users/ab`.
pub fn without_home(text: &str, home: &str) -> String {
    if home.is_empty() || home == "/" {
        return text.to_owned();
    }
    let mut parts = text.split(home);
    let mut written = parts.next().unwrap_or_default().to_owned();
    for after in parts {
        written.push_str(if goes_on(after) { home } else { "~" });
        written.push_str(after);
    }
    written
}

/// Whether a name goes on in `after`. A full stop may end a sentence instead.
fn goes_on(after: &str) -> bool {
    let after = after.strip_prefix('.').unwrap_or(after);
    after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use log::Level;

    use super::*;

    const HOME: &str = "/Users/someone";

    #[test]
    fn writes_the_home_folder_as_a_tilde() {
        for (text, written) in [
            (
                "opened /Users/someone/Applications/A.app",
                "opened ~/Applications/A.app",
            ),
            ("/Users/someone", "~"),
            ("could not read /Users/someone: no", "could not read ~: no"),
            ("in /Users/someone.", "in ~."),
            ("in \"/Users/someone\"", "in \"~\""),
            (
                "from /Users/someone/a to /Users/someone/b",
                "from ~/a to ~/b",
            ),
            ("file:///Users/someone/a", "file://~/a"),
        ] {
            assert_eq!(without_home(text, HOME), written, "{text}");
        }
    }

    #[test]
    fn leaves_what_is_not_the_home_folder() {
        for text in [
            "opened /Applications/A.app",
            "/Users/someone2/a",
            "/Users/someone-else/a",
            "/Users/someone_else/a",
            "/Users/someone.else/a",
            "someone",
            "",
        ] {
            assert_eq!(without_home(text, HOME), text, "{text}");
        }
    }

    #[test]
    fn leaves_everything_without_a_home_folder_to_look_for() {
        for home in ["", "/"] {
            assert_eq!(without_home("/Users/someone/a", home), "/Users/someone/a");
        }
    }

    #[test]
    fn hands_on_a_record_as_it_was_but_for_the_home_folder() {
        #[derive(Clone, Default)]
        struct Kept(Arc<Mutex<Vec<(Level, String, String)>>>);
        impl Log for Kept {
            fn enabled(&self, metadata: &Metadata) -> bool {
                metadata.level() <= Level::Info
            }
            fn log(&self, record: &Record) {
                self.0.lock().unwrap().push((
                    record.level(),
                    record.target().to_owned(),
                    record.args().to_string(),
                ));
            }
            fn flush(&self) {}
        }
        let kept = Kept::default();
        let record = WithoutHome {
            home: HOME.to_owned(),
            kept_by: Box::new(kept.clone()),
        };

        record.log(
            &Record::builder()
                .level(Level::Error)
                .target("page")
                .args(format_args!("no /Users/someone/a"))
                .build(),
        );

        let recorded = kept.0.lock().unwrap().clone();
        assert_eq!(
            recorded,
            [(Level::Error, "page".to_owned(), "no ~/a".to_owned())]
        );
        assert!(record.enabled(&Metadata::builder().level(Level::Info).build()));
        assert!(!record.enabled(&Metadata::builder().level(Level::Debug).build()));
    }
}
